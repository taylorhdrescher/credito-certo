//! Alíquotas de CBS e IBS com data de vigência.
//!
//! A lei muda e cada fonte arredonda de um jeito: por isso a regra fica numa
//! **tabela com início e fim**, e não espalhada em `if` pelo código. Corrigir
//! uma alíquota é mudar uma linha aqui (e o teste avisa se dois períodos se
//! sobrepõem).
//!
//! Fontes da tabela padrão (conferidas em 30/12/2026):
//! - 2026, ano de teste: CBS 0,9% e IBS 0,1%, sem recolhimento para quem cumpre
//!   as obrigações acessórias (LC 214/2025). Não gera crédito.
//! - 2027: alíquota de referência da CBS de 10,5% (Resolução do Senado 61/2026),
//!   reduzida em 0,1 ponto em 2027 e 2028 por causa do IBS, e por isso a nota
//!   sai com **10,4%** (Informe Técnico 2026.002 v2.00). IBS de 0,1% no total,
//!   aqui dividido em 0,05% estadual e 0,05% municipal.
//! - 2028: a alíquota será recalculada. Até sair, não há linha (a verificação
//!   avisa "sem tabela para a data").

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::dinheiro::Percentual;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vigencia {
    pub inicio: NaiveDate,
    /// Último dia em que vale (inclusive). `None` = sem fim definido.
    pub fim: Option<NaiveDate>,
    pub cbs: Percentual,
    pub ibs_uf: Percentual,
    pub ibs_mun: Percentual,
    /// Se o que foi destacado neste período vira crédito para quem compra.
    pub gera_credito: bool,
    pub descricao: String,
    pub fonte: String,
}

impl Vigencia {
    pub fn vale_em(&self, dia: NaiveDate) -> bool {
        dia >= self.inicio && self.fim.is_none_or(|f| dia <= f)
    }

    pub fn total(&self) -> Percentual {
        self.cbs + self.ibs_uf + self.ibs_mun
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ErroTabela {
    #[error("a vigência que começa em {0} termina antes de começar")]
    FimAntesDoInicio(NaiveDate),
    #[error("as vigências que começam em {0} e {1} se sobrepõem")]
    Sobreposicao(NaiveDate, NaiveDate),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabelaAliquotas {
    vigencias: Vec<Vigencia>,
}

fn dia(a: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(a, m, d).expect("data fixa válida")
}

fn pct(texto: &str) -> Percentual {
    Percentual::new(texto.parse::<Decimal>().expect("percentual fixo válido"))
}

impl TabelaAliquotas {
    /// Valida e ordena. Nenhum dia pode cair em duas vigências.
    pub fn nova(mut vigencias: Vec<Vigencia>) -> Result<TabelaAliquotas, ErroTabela> {
        vigencias.sort_by_key(|v| v.inicio);
        for v in &vigencias {
            if v.fim.is_some_and(|f| f < v.inicio) {
                return Err(ErroTabela::FimAntesDoInicio(v.inicio));
            }
        }
        for par in vigencias.windows(2) {
            let (a, b) = (&par[0], &par[1]);
            if a.fim.is_none_or(|f| f >= b.inicio) {
                return Err(ErroTabela::Sobreposicao(a.inicio, b.inicio));
            }
        }
        Ok(TabelaAliquotas { vigencias })
    }

    /// A tabela que vem com o sistema (ver fontes no topo do arquivo).
    pub fn padrao() -> TabelaAliquotas {
        TabelaAliquotas::nova(vec![
            Vigencia {
                inicio: dia(2026, 1, 1),
                fim: Some(dia(2026, 12, 31)),
                cbs: pct("0.9"),
                ibs_uf: pct("0.1"),
                ibs_mun: pct("0"),
                gera_credito: false,
                descricao: "Ano de teste: o valor aparece na nota, mas não é recolhido nem vira crédito.".into(),
                fonte: "LC 214/2025".into(),
            },
            Vigencia {
                inicio: dia(2027, 1, 1),
                fim: Some(dia(2027, 12, 31)),
                cbs: pct("10.4"),
                ibs_uf: pct("0.05"),
                ibs_mun: pct("0.05"),
                gera_credito: true,
                descricao: "CBS de verdade: referência de 10,5% menos 0,1 ponto do IBS; PIS e Cofins acabam.".into(),
                fonte: "Resolução do Senado 61/2026 e Informe Técnico 2026.002 v2.00".into(),
            },
        ])
        .expect("a tabela padrão é válida")
    }

    pub fn vigente_em(&self, dia: NaiveDate) -> Option<&Vigencia> {
        self.vigencias.iter().find(|v| v.vale_em(dia))
    }

    pub fn vigencias(&self) -> &[Vigencia] {
        &self.vigencias
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn virada_de_2026_para_2027() {
        let t = TabelaAliquotas::padrao();
        let dez = t.vigente_em(dia(2026, 12, 31)).expect("2026");
        let jan = t.vigente_em(dia(2027, 1, 1)).expect("2027");
        assert_eq!(dez.cbs, pct("0.9"));
        assert!(!dez.gera_credito);
        assert_eq!(jan.cbs, pct("10.4"));
        assert_eq!(jan.total(), pct("10.5"));
        assert!(jan.gera_credito);
    }

    #[test]
    fn fora_da_tabela_nao_inventa_aliquota() {
        let t = TabelaAliquotas::padrao();
        assert!(t.vigente_em(dia(2025, 6, 1)).is_none());
        assert!(t.vigente_em(dia(2028, 1, 1)).is_none());
    }

    #[test]
    fn recusa_periodos_sobrepostos() {
        let mut v = TabelaAliquotas::padrao().vigencias().to_vec();
        v[1].inicio = dia(2026, 12, 1);
        assert_eq!(
            TabelaAliquotas::nova(v),
            Err(ErroTabela::Sobreposicao(dia(2026, 1, 1), dia(2026, 12, 1)))
        );
    }

    #[test]
    fn recusa_fim_antes_do_inicio() {
        let mut v = TabelaAliquotas::padrao().vigencias().to_vec();
        v[0].fim = Some(dia(2025, 1, 1));
        assert_eq!(
            TabelaAliquotas::nova(v),
            Err(ErroTabela::FimAntesDoInicio(dia(2026, 1, 1)))
        );
    }

    #[test]
    fn vigencia_sem_fim_vale_para_sempre_mas_nao_aceita_outra_depois() {
        let mut v = TabelaAliquotas::padrao().vigencias().to_vec();
        v[0].fim = None;
        assert!(TabelaAliquotas::nova(v).is_err());
    }
}
