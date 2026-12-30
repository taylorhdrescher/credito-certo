//! O caso de pendência: a conversa com o fornecedor até o crédito destravar.
//!
//! Máquina de estados (as setas são as únicas mudanças aceitas):
//!
//! ```text
//!            cobrar            nota corrigida importada
//!  Aberta ───────────▶ Cobrada ─────────────────────────▶ Resolvida
//!    │  ▲ └─────────────────────────────────────────────▶    (final)
//!    │  └── cobrar de novo (mínimo 24 h entre cobranças)
//!    └──────── descartar (com motivo) ──▶ Descartada (final)
//! ```
//!
//! "Resolvida" só acontece com uma **nota nova do mesmo fornecedor que aponta
//! para a original** (NFref) e não tem trava. Ninguém "marca como resolvido"
//! no grito: ou chegou a correção, ou a empresa assume a perda, por escrito.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::nota::NotaFiscal;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Estado {
    Aberta,
    Cobrada,
    Resolvida,
    Descartada,
}

impl Estado {
    pub fn como_str(self) -> &'static str {
        match self {
            Estado::Aberta => "aberta",
            Estado::Cobrada => "cobrada",
            Estado::Resolvida => "resolvida",
            Estado::Descartada => "descartada",
        }
    }

    pub fn parse(texto: &str) -> Option<Estado> {
        match texto {
            "aberta" => Some(Estado::Aberta),
            "cobrada" => Some(Estado::Cobrada),
            "resolvida" => Some(Estado::Resolvida),
            "descartada" => Some(Estado::Descartada),
            _ => None,
        }
    }

    pub fn final_(self) -> bool {
        matches!(self, Estado::Resolvida | Estado::Descartada)
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ErroCaso {
    #[error("este caso já foi encerrado ({0})")]
    Encerrado(&'static str),
    #[error("o fornecedor já foi cobrado há pouco; espere {0} h para cobrar de novo")]
    CobrancaRecente(i64),
    #[error("para descartar, escreva o motivo (pelo menos 10 letras)")]
    MotivoCurto,
    #[error("a nota nova é de outro fornecedor")]
    OutroFornecedor,
    #[error("a nota nova não aponta para a original (falta a referência NFref)")]
    SemReferencia,
    #[error("a nota nova também tem problema que trava o crédito")]
    SubstitutaComTrava,
}

/// Intervalo mínimo entre duas cobranças (evita bombardear o fornecedor).
pub const INTERVALO_COBRANCA_HORAS: i64 = 24;
/// Depois de cobrar, quanto esperar antes de chamar o caso de "atrasado".
pub const PRAZO_RESPOSTA_DIAS: i64 = 7;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Caso {
    pub estado: Estado,
    pub aberto_em: DateTime<Utc>,
    pub cobrancas: u32,
    pub ultima_cobranca: Option<DateTime<Utc>>,
    pub encerrado_em: Option<DateTime<Utc>>,
    pub motivo_descarte: Option<String>,
    /// Chave da nota que corrigiu esta.
    pub substituta: Option<String>,
}

impl Caso {
    pub fn abrir(agora: DateTime<Utc>) -> Caso {
        Caso {
            estado: Estado::Aberta,
            aberto_em: agora,
            cobrancas: 0,
            ultima_cobranca: None,
            encerrado_em: None,
            motivo_descarte: None,
            substituta: None,
        }
    }

    fn exigir_aberto(&self) -> Result<(), ErroCaso> {
        if self.estado.final_() {
            return Err(ErroCaso::Encerrado(self.estado.como_str()));
        }
        Ok(())
    }

    /// Registra que o fornecedor foi avisado.
    pub fn cobrar(&mut self, agora: DateTime<Utc>) -> Result<(), ErroCaso> {
        self.exigir_aberto()?;
        if let Some(ultima) = self.ultima_cobranca {
            let liberado_em = ultima + Duration::hours(INTERVALO_COBRANCA_HORAS);
            if agora < liberado_em {
                let faltam = ((liberado_em - agora).num_minutes() + 59) / 60;
                return Err(ErroCaso::CobrancaRecente(faltam.max(1)));
            }
        }
        self.estado = Estado::Cobrada;
        self.cobrancas += 1;
        self.ultima_cobranca = Some(agora);
        Ok(())
    }

    /// A empresa desiste do crédito, e diz por quê.
    pub fn descartar(&mut self, agora: DateTime<Utc>, motivo: &str) -> Result<(), ErroCaso> {
        self.exigir_aberto()?;
        let motivo = motivo.trim();
        if motivo.chars().filter(|c| c.is_alphanumeric()).count() < 10 {
            return Err(ErroCaso::MotivoCurto);
        }
        self.estado = Estado::Descartada;
        self.encerrado_em = Some(agora);
        self.motivo_descarte = Some(motivo.to_string());
        Ok(())
    }

    /// Fecha o caso com a nota que corrigiu a original.
    /// `travas_da_substituta` = quantos achados de trava a nota nova tem.
    pub fn resolver_com(
        &mut self,
        agora: DateTime<Utc>,
        original: &NotaFiscal,
        substituta: &NotaFiscal,
        travas_da_substituta: usize,
    ) -> Result<(), ErroCaso> {
        self.exigir_aberto()?;
        Caso::confere_substituta(original, substituta, travas_da_substituta)?;
        self.estado = Estado::Resolvida;
        self.encerrado_em = Some(agora);
        self.substituta = Some(substituta.chave.clone());
        Ok(())
    }

    /// As regras para uma nota contar como correção de outra.
    pub fn confere_substituta(
        original: &NotaFiscal,
        substituta: &NotaFiscal,
        travas: usize,
    ) -> Result<(), ErroCaso> {
        let raiz = |cnpj: &str| {
            cnpj.chars()
                .take(8)
                .collect::<String>()
                .to_ascii_uppercase()
        };
        if raiz(&original.emitente.cnpj) != raiz(&substituta.emitente.cnpj) {
            return Err(ErroCaso::OutroFornecedor);
        }
        if !substituta
            .referencias
            .iter()
            .any(|r| r.eq_ignore_ascii_case(&original.chave))
        {
            return Err(ErroCaso::SemReferencia);
        }
        if travas > 0 {
            return Err(ErroCaso::SubstitutaComTrava);
        }
        Ok(())
    }

    /// Cobrado e sem resposta há mais de [`PRAZO_RESPOSTA_DIAS`].
    pub fn atrasado(&self, agora: DateTime<Utc>) -> bool {
        self.estado == Estado::Cobrada
            && self
                .ultima_cobranca
                .is_some_and(|u| agora - u > Duration::days(PRAZO_RESPOSTA_DIAS))
    }

    /// Dias desde que o caso abriu (para a fila do painel).
    pub fn dias_aberto(&self, agora: DateTime<Utc>) -> i64 {
        (self.encerrado_em.unwrap_or(agora) - self.aberto_em)
            .num_days()
            .max(0)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::documento::{ChaveAcesso, Cnpj};
    use crate::verificacao::testes::nota_boa;

    fn t(texto: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(texto)
            .expect("data")
            .with_timezone(&Utc)
    }

    fn substituta_de(original: &NotaFiscal) -> NotaFiscal {
        let mut nova = original.clone();
        nova.numero = 4900;
        nova.chave = ChaveAcesso::montar(
            "35",
            "2702",
            &Cnpj::parse(&original.emitente.cnpj).expect("ok"),
            55,
            1,
            4900,
            2,
        );
        nova.referencias = vec![original.chave.clone()];
        nova
    }

    #[test]
    fn caminho_feliz_aberta_cobrada_resolvida() {
        let original = nota_boa();
        let mut caso = Caso::abrir(t("2027-03-01T10:00:00Z"));
        caso.cobrar(t("2027-03-01T11:00:00Z")).expect("cobra");
        assert_eq!(caso.estado, Estado::Cobrada);
        caso.resolver_com(
            t("2027-03-05T09:00:00Z"),
            &original,
            &substituta_de(&original),
            0,
        )
        .expect("resolve");
        assert_eq!(caso.estado, Estado::Resolvida);
        assert_eq!(caso.dias_aberto(t("2027-12-01T00:00:00Z")), 3);
    }

    #[test]
    fn nao_cobra_duas_vezes_no_mesmo_dia() {
        let mut caso = Caso::abrir(t("2027-03-01T10:00:00Z"));
        caso.cobrar(t("2027-03-01T10:00:00Z")).expect("1ª");
        assert_eq!(
            caso.cobrar(t("2027-03-01T20:30:00Z")),
            Err(ErroCaso::CobrancaRecente(14))
        );
        caso.cobrar(t("2027-03-02T10:00:00Z"))
            .expect("2ª, 24 h depois");
        assert_eq!(caso.cobrancas, 2);
    }

    #[test]
    fn atrasa_depois_de_sete_dias_sem_resposta() {
        let mut caso = Caso::abrir(t("2027-03-01T10:00:00Z"));
        assert!(
            !caso.atrasado(t("2027-04-01T10:00:00Z")),
            "aberta não atrasa: ninguém cobrou ainda"
        );
        caso.cobrar(t("2027-03-01T10:00:00Z")).expect("cobra");
        assert!(!caso.atrasado(t("2027-03-08T10:00:00Z")));
        assert!(caso.atrasado(t("2027-03-08T10:00:01Z")));
    }

    #[test]
    fn descartar_exige_motivo_de_verdade() {
        let mut caso = Caso::abrir(t("2027-03-01T10:00:00Z"));
        assert_eq!(
            caso.descartar(t("2027-03-02T10:00:00Z"), "   ok   "),
            Err(ErroCaso::MotivoCurto)
        );
        caso.descartar(t("2027-03-02T10:00:00Z"), "Fornecedor fechou as portas")
            .expect("descarta");
        assert_eq!(caso.estado, Estado::Descartada);
        assert_eq!(
            caso.cobrar(t("2027-03-09T10:00:00Z")),
            Err(ErroCaso::Encerrado("descartada"))
        );
    }

    #[test]
    fn substituta_precisa_ser_do_mesmo_fornecedor_e_apontar_a_original() {
        let original = nota_boa();
        let mut outra = substituta_de(&original);
        outra.emitente.cnpj = Cnpj::com_digitos("GRAOFINO0001")
            .expect("ok")
            .como_str()
            .into();
        assert_eq!(
            Caso::confere_substituta(&original, &outra, 0),
            Err(ErroCaso::OutroFornecedor)
        );

        let mut sem_ref = substituta_de(&original);
        sem_ref.referencias.clear();
        assert_eq!(
            Caso::confere_substituta(&original, &sem_ref, 0),
            Err(ErroCaso::SemReferencia)
        );

        assert_eq!(
            Caso::confere_substituta(&original, &substituta_de(&original), 1),
            Err(ErroCaso::SubstitutaComTrava)
        );
    }

    #[test]
    fn outra_filial_do_mesmo_fornecedor_vale() {
        let original = nota_boa();
        let mut filial = substituta_de(&original);
        filial.emitente.cnpj = Cnpj::com_digitos("MOINHOSA0002")
            .expect("ok")
            .como_str()
            .into();
        assert_eq!(Caso::confere_substituta(&original, &filial, 0), Ok(()));
    }
}
