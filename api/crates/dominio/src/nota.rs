//! O modelo da NF-e de compra, do jeito que o resto do domínio precisa.
//!
//! O crate `nfe` lê o XML e entrega um [`NotaFiscal`]. Os campos seguem os nomes
//! do leiaute (entre parênteses), para quem quiser conferir no XML de verdade.
//! O grupo de CBS/IBS segue a ideia da NT 2025.002 de forma **simplificada**:
//! base, alíquota, redução e valor de cada tributo.

use chrono::{DateTime, FixedOffset, NaiveDate};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::dinheiro::{Dinheiro, Percentual};

/// Código de Regime Tributário do emitente (CRT).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Regime {
    /// CRT 1
    SimplesNacional,
    /// CRT 2: Simples, mas passou do sublimite.
    SimplesExcessoSublimite,
    /// CRT 3: Lucro Presumido ou Real.
    Normal,
    /// CRT 4
    Mei,
}

impl Regime {
    pub fn do_crt(crt: &str) -> Option<Regime> {
        match crt.trim() {
            "1" => Some(Regime::SimplesNacional),
            "2" => Some(Regime::SimplesExcessoSublimite),
            "3" => Some(Regime::Normal),
            "4" => Some(Regime::Mei),
            _ => None,
        }
    }

    pub fn crt(self) -> &'static str {
        match self {
            Regime::SimplesNacional => "1",
            Regime::SimplesExcessoSublimite => "2",
            Regime::Normal => "3",
            Regime::Mei => "4",
        }
    }

    /// Simples e MEI destacam na nota só o que recolhem dentro do DAS, por isso
    /// a alíquota deles não é a da tabela.
    pub fn recolhe_no_das(self) -> bool {
        matches!(
            self,
            Regime::SimplesNacional | Regime::SimplesExcessoSublimite | Regime::Mei
        )
    }

    pub fn nome(self) -> &'static str {
        match self {
            Regime::SimplesNacional => "Simples Nacional",
            Regime::SimplesExcessoSublimite => "Simples (acima do sublimite)",
            Regime::Normal => "Regime normal",
            Regime::Mei => "MEI",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Participante {
    /// CNPJ como veio no XML (sem pontuação). Pode ser inválido: a verificação aponta.
    pub cnpj: String,
    pub nome: String,
    pub uf: String,
}

/// Protocolo de autorização da SEFAZ (protNFe/infProt).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Protocolo {
    /// 100 = autorizado o uso da NF-e.
    pub status: u16,
    pub motivo: String,
    pub numero: String,
}

impl Protocolo {
    pub fn autorizada(&self) -> bool {
        self.status == 100
    }
}

/// Uma parcela de tributo (gCBS, gIBSUF ou gIBSMun).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parcela {
    /// Alíquota cheia informada (pCBS, pIBSUF, pIBSMun).
    pub aliquota: Percentual,
    /// Redução de alíquota (gRed/pRedAliq), se houver.
    pub reducao: Option<Percentual>,
    /// Valor destacado (vCBS, vIBSUF, vIBSMun).
    pub valor: Dinheiro,
}

impl Parcela {
    pub fn aliquota_efetiva(&self) -> Percentual {
        match self.reducao {
            Some(r) => self.aliquota.reduzida(r),
            None => self.aliquota,
        }
    }
}

/// O grupo IBSCBS de um item.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IbsCbs {
    /// Código de Situação Tributária (CST): 000 integral, 200 reduzida, 410 sem tributo...
    pub cst: String,
    /// Classificação tributária (cClassTrib).
    pub class_trib: String,
    /// Base de cálculo (vBC).
    pub base: Dinheiro,
    pub cbs: Option<Parcela>,
    pub ibs_uf: Option<Parcela>,
    pub ibs_mun: Option<Parcela>,
}

impl IbsCbs {
    pub fn valor_cbs(&self) -> Dinheiro {
        self.cbs.map(|p| p.valor).unwrap_or_default()
    }

    pub fn valor_ibs(&self) -> Dinheiro {
        self.ibs_uf.map(|p| p.valor).unwrap_or_default()
            + self.ibs_mun.map(|p| p.valor).unwrap_or_default()
    }

    pub fn parcelas(&self) -> [(&'static str, Option<Parcela>); 3] {
        [
            ("CBS", self.cbs),
            ("IBS (UF)", self.ibs_uf),
            ("IBS (município)", self.ibs_mun),
        ]
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    /// Número do item na nota (det/@nItem), começa em 1.
    pub numero: u32,
    pub codigo: String,
    pub descricao: String,
    pub ncm: String,
    pub cfop: String,
    /// Unidade comercial (uCom).
    pub unidade: String,
    pub quantidade: Decimal,
    pub valor_unitario: Decimal,
    /// vProd
    pub valor_produto: Dinheiro,
    pub desconto: Dinheiro,
    pub frete: Dinheiro,
    pub outros: Dinheiro,
    pub tributos: Option<IbsCbs>,
}

impl Item {
    /// Valor da operação: produto − desconto + frete + outras despesas.
    pub fn valor_operacao(&self) -> Dinheiro {
        self.valor_produto - self.desconto + self.frete + self.outros
    }
}

/// Totais da nota (total/ICMSTot e total/IBSCBSTot).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Totais {
    pub valor_produtos: Dinheiro,
    pub valor_nota: Dinheiro,
    pub ibs_cbs: Option<TotaisIbsCbs>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TotaisIbsCbs {
    pub base: Dinheiro,
    pub ibs: Dinheiro,
    pub cbs: Dinheiro,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotaFiscal {
    /// Chave de acesso como veio (infNFe/@Id sem o prefixo "NFe").
    pub chave: String,
    pub modelo: String,
    pub serie: u32,
    pub numero: u64,
    pub emitida_em: DateTime<FixedOffset>,
    pub emitente: Participante,
    pub regime: Regime,
    pub destinatario: Participante,
    pub itens: Vec<Item>,
    pub totais: Totais,
    /// Chaves de notas que esta referencia (NFref/refNFe): é assim que a nota
    /// corrigida aponta para a que veio errada.
    pub referencias: Vec<String>,
    /// `None` quando o XML não traz o protocolo (o arquivo não é o nfeProc).
    pub protocolo: Option<Protocolo>,
}

impl NotaFiscal {
    pub fn data_emissao(&self) -> NaiveDate {
        self.emitida_em.date_naive()
    }

    /// Competência no formato `AAAA-MM`.
    pub fn competencia(&self) -> String {
        self.emitida_em.format("%Y-%m").to_string()
    }

    pub fn valor_cbs_destacado(&self) -> Dinheiro {
        self.itens
            .iter()
            .filter_map(|i| i.tributos.as_ref())
            .map(IbsCbs::valor_cbs)
            .sum()
    }

    pub fn valor_ibs_destacado(&self) -> Dinheiro {
        self.itens
            .iter()
            .filter_map(|i| i.tributos.as_ref())
            .map(IbsCbs::valor_ibs)
            .sum()
    }
}
