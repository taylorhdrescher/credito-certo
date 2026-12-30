//! CNPJ e chave de acesso da NF-e.
//!
//! Desde julho de 2026 a Receita emite **CNPJ alfanumérico** (IN RFB 2.229/2024):
//! as 12 primeiras posições podem ter letras, e os 2 dígitos verificadores
//! continuam números. O cálculo é o mesmo módulo 11 de sempre, só que cada
//! caractere vale o código ASCII dele menos 48: `'0'` vale 0, `'9'` vale 9,
//! `'A'` vale 17, `'Z'` vale 42. Para CNPJ só de números nada muda.
//!
//! A chave de acesso (44 posições) segue a mesma ideia: o último caractere é
//! um dígito verificador módulo 11 sobre os 43 anteriores.

use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ErroDocumento {
    #[error("o CNPJ precisa ter 14 caracteres (veio com {0})")]
    CnpjTamanho(usize),
    #[error("o CNPJ tem um caractere que não vale: {0:?}")]
    CnpjCaractere(char),
    #[error("os dígitos verificadores do CNPJ não batem")]
    CnpjDigito,
    #[error("a chave de acesso precisa ter 44 caracteres (veio com {0})")]
    ChaveTamanho(usize),
    #[error("a chave de acesso tem um caractere que não vale: {0:?}")]
    ChaveCaractere(char),
    #[error("o dígito verificador da chave de acesso não bate")]
    ChaveDigito,
}

/// Valor de um caractere no módulo 11 da Receita: ASCII menos 48.
fn valor(c: char) -> u32 {
    c as u32 - 48
}

/// Dígito verificador módulo 11 com pesos de 2 a 9, da direita para a esquerda.
/// `cnpj` = true usa a regra do CNPJ (resto < 2 vira 0); a da NF-e é parecida
/// (resto 0 ou 1 também vira 0), por isso o mesmo cálculo serve aos dois.
fn modulo11(texto: &str) -> u32 {
    let soma: u32 = texto
        .chars()
        .rev()
        .enumerate()
        .map(|(i, c)| valor(c) * (2 + (i as u32 % 8)))
        .sum();
    let resto = soma % 11;
    if resto < 2 { 0 } else { 11 - resto }
}

/// Um CNPJ já validado, guardado sem pontuação e em maiúsculas.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Cnpj(String);

impl Cnpj {
    /// Aceita com ou sem pontuação (`12.ABC.345/01DE-35` ou `12ABC34501DE35`).
    pub fn parse(texto: &str) -> Result<Cnpj, ErroDocumento> {
        let limpo: String = texto
            .chars()
            .filter(|c| !matches!(c, '.' | '/' | '-' | ' '))
            .map(|c| c.to_ascii_uppercase())
            .collect();
        let n = limpo.chars().count();
        if n != 14 {
            return Err(ErroDocumento::CnpjTamanho(n));
        }
        for (i, c) in limpo.chars().enumerate() {
            let ok = if i < 12 {
                c.is_ascii_digit() || c.is_ascii_uppercase()
            } else {
                c.is_ascii_digit()
            };
            if !ok {
                return Err(ErroDocumento::CnpjCaractere(c));
            }
        }
        // "00000000000000" e parecidos passam no módulo 11, mas não existem.
        if limpo
            .chars()
            .all(|c| c == limpo.chars().next().unwrap_or('0'))
        {
            return Err(ErroDocumento::CnpjDigito);
        }
        let d1 = modulo11(&limpo[..12]);
        let d2 = modulo11(&format!("{}{d1}", &limpo[..12]));
        if limpo[12..] != format!("{d1}{d2}") {
            return Err(ErroDocumento::CnpjDigito);
        }
        Ok(Cnpj(limpo))
    }

    /// Monta um CNPJ a partir das 12 primeiras posições, calculando os dígitos.
    /// Usado para gerar os CNPJs (fictícios) da demonstração.
    pub fn com_digitos(base12: &str) -> Result<Cnpj, ErroDocumento> {
        let base = base12.to_ascii_uppercase();
        if base.chars().count() != 12 {
            return Err(ErroDocumento::CnpjTamanho(base.chars().count() + 2));
        }
        let d1 = modulo11(&base);
        let d2 = modulo11(&format!("{base}{d1}"));
        Cnpj::parse(&format!("{base}{d1}{d2}"))
    }

    pub fn como_str(&self) -> &str {
        &self.0
    }

    /// `12.ABC.345/01DE-35`
    pub fn formatado(&self) -> String {
        let s = &self.0;
        format!(
            "{}.{}.{}/{}-{}",
            &s[0..2],
            &s[2..5],
            &s[5..8],
            &s[8..12],
            &s[12..14]
        )
    }

    /// A raiz (8 primeiras posições) identifica a empresa; o resto, o estabelecimento.
    pub fn raiz(&self) -> &str {
        &self.0[..8]
    }
}

impl fmt::Display for Cnpj {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.formatado())
    }
}

/// As partes de uma chave de acesso de NF-e.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChaveAcesso {
    pub texto: String,
    pub uf: String,
    /// Ano e mês de emissão, `AAMM`.
    pub aamm: String,
    pub cnpj_emitente: String,
    pub modelo: String,
    pub serie: u32,
    pub numero: u64,
    pub tipo_emissao: String,
    pub codigo: String,
}

impl ChaveAcesso {
    pub fn parse(texto: &str) -> Result<ChaveAcesso, ErroDocumento> {
        let limpo: String = texto
            .chars()
            .filter(|c| !c.is_whitespace())
            .map(|c| c.to_ascii_uppercase())
            .collect();
        let n = limpo.chars().count();
        if n != 44 {
            return Err(ErroDocumento::ChaveTamanho(n));
        }
        if let Some(c) = limpo
            .chars()
            .find(|c| !(c.is_ascii_digit() || c.is_ascii_uppercase()))
        {
            return Err(ErroDocumento::ChaveCaractere(c));
        }
        // Só a parte do CNPJ (posições 7 a 18) pode ter letra.
        if let Some(c) = limpo
            .chars()
            .enumerate()
            .find(|(i, c)| !(6..18).contains(i) && !c.is_ascii_digit())
            .map(|(_, c)| c)
        {
            return Err(ErroDocumento::ChaveCaractere(c));
        }
        if modulo11(&limpo[..43]) != valor(limpo.chars().nth(43).unwrap_or('0')) {
            return Err(ErroDocumento::ChaveDigito);
        }
        Ok(ChaveAcesso {
            uf: limpo[0..2].to_string(),
            aamm: limpo[2..6].to_string(),
            cnpj_emitente: limpo[6..20].to_string(),
            modelo: limpo[20..22].to_string(),
            serie: limpo[22..25].parse().unwrap_or(0),
            numero: limpo[25..34].parse().unwrap_or(0),
            tipo_emissao: limpo[34..35].to_string(),
            codigo: limpo[35..43].to_string(),
            texto: limpo,
        })
    }

    /// Monta uma chave válida com o dígito calculado (demonstração e testes).
    #[allow(clippy::too_many_arguments)]
    pub fn montar(
        uf: &str,
        aamm: &str,
        cnpj: &Cnpj,
        modelo: u8,
        serie: u32,
        numero: u64,
        codigo: u32,
    ) -> String {
        let base = format!(
            "{uf:0>2}{aamm}{}{modelo:02}{serie:03}{numero:09}1{codigo:08}",
            cnpj.como_str()
        );
        format!("{base}{}", modulo11(&base))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cnpj_numerico_classico() {
        let c = Cnpj::parse("11.222.333/0001-81").expect("válido");
        assert_eq!(c.como_str(), "11222333000181");
        assert_eq!(c.formatado(), "11.222.333/0001-81");
        assert_eq!(
            Cnpj::parse("11.222.333/0001-82"),
            Err(ErroDocumento::CnpjDigito)
        );
    }

    #[test]
    fn cnpj_alfanumerico_do_exemplo_da_receita() {
        // Exemplo publicado pela Receita para o CNPJ alfanumérico.
        let c = Cnpj::parse("12.abc.345/01de-35").expect("válido");
        assert_eq!(c.como_str(), "12ABC34501DE35");
        assert_eq!(c.raiz(), "12ABC345");
        assert_eq!(Cnpj::com_digitos("12ABC34501DE").expect("ok"), c);
    }

    #[test]
    fn cnpj_rejeita_lixo() {
        assert_eq!(Cnpj::parse("123"), Err(ErroDocumento::CnpjTamanho(3)));
        assert_eq!(
            Cnpj::parse("00000000000000"),
            Err(ErroDocumento::CnpjDigito)
        );
        assert_eq!(
            Cnpj::parse("12ABC34501DEA5"),
            Err(ErroDocumento::CnpjCaractere('A'))
        );
        assert_eq!(
            Cnpj::parse("12ABC34501D#35"),
            Err(ErroDocumento::CnpjCaractere('#'))
        );
    }

    #[test]
    fn chave_de_acesso_ida_e_volta() {
        let cnpj = Cnpj::com_digitos("MOINHOSA0001").expect("ok");
        let texto = ChaveAcesso::montar("35", "2701", &cnpj, 55, 1, 4821, 12345678);
        assert_eq!(texto.len(), 44);
        let chave = ChaveAcesso::parse(&texto).expect("válida");
        assert_eq!(chave.cnpj_emitente, cnpj.como_str());
        assert_eq!(chave.aamm, "2701");
        assert_eq!(chave.numero, 4821);
        assert_eq!(chave.serie, 1);
        assert_eq!(chave.modelo, "55");
    }

    #[test]
    fn chave_com_um_digito_trocado_nao_passa() {
        let cnpj = Cnpj::parse("11222333000181").expect("ok");
        let texto = ChaveAcesso::montar("35", "2702", &cnpj, 55, 1, 77, 1);
        let mut trocada: Vec<char> = texto.chars().collect();
        trocada[30] = if trocada[30] == '9' { '8' } else { '9' };
        let trocada: String = trocada.into_iter().collect();
        assert_eq!(
            ChaveAcesso::parse(&trocada),
            Err(ErroDocumento::ChaveDigito)
        );
    }

    #[test]
    fn chave_so_aceita_letra_na_parte_do_cnpj() {
        let cnpj = Cnpj::parse("11222333000181").expect("ok");
        let mut texto = ChaveAcesso::montar("35", "2702", &cnpj, 55, 1, 77, 1);
        texto.replace_range(0..1, "A");
        assert_eq!(
            ChaveAcesso::parse(&texto),
            Err(ErroDocumento::ChaveCaractere('A'))
        );
    }
}
