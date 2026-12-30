//! XML da NF-e -> [`NotaFiscal`].
//!
//! Só **forma** é conferida aqui (o campo existe? o número é número?). Se o
//! conteúdo faz sentido (alíquota certa, CNPJ válido, chave batendo) é com o
//! [`dominio::verificacao`]: um XML pode estar bem formado e errado.

use std::str::FromStr;

use chrono::DateTime;
use dominio::dinheiro::{Dinheiro, Percentual};
use dominio::nota::{
    IbsCbs, Item, NotaFiscal, Parcela, Participante, Protocolo, Regime, Totais, TotaisIbsCbs,
};
use rust_decimal::Decimal;
use thiserror::Error;

use crate::xml::{ErroXml, No, arvore};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ErroLeitura {
    #[error(transparent)]
    Xml(#[from] ErroXml),
    #[error("o arquivo não é uma NF-e (o elemento principal é <{0}>)")]
    NaoENfe(String),
    #[error("falta o campo {0}")]
    CampoAusente(String),
    #[error("o campo {campo} tem um valor que não vale: {valor:?}")]
    CampoInvalido { campo: String, valor: String },
    #[error("a nota não tem nenhum item")]
    SemItens,
}

struct Leitor<'a> {
    no: &'a No,
    onde: String,
}

impl<'a> Leitor<'a> {
    fn em(no: &'a No, onde: impl Into<String>) -> Leitor<'a> {
        Leitor {
            no,
            onde: onde.into(),
        }
    }

    fn nome(&self, campo: &str) -> String {
        format!("{}/{campo}", self.onde)
    }

    fn sub(&self, campo: &str) -> Result<Leitor<'a>, ErroLeitura> {
        self.no
            .filho(campo)
            .map(|n| Leitor::em(n, self.nome(campo)))
            .ok_or_else(|| ErroLeitura::CampoAusente(self.nome(campo)))
    }

    fn talvez_sub(&self, campo: &str) -> Option<Leitor<'a>> {
        self.no
            .filho(campo)
            .map(|n| Leitor::em(n, self.nome(campo)))
    }

    fn texto(&self, campo: &str) -> Result<String, ErroLeitura> {
        self.no
            .texto_em(&[campo])
            .map(str::to_string)
            .ok_or_else(|| ErroLeitura::CampoAusente(self.nome(campo)))
    }

    fn texto_ou_vazio(&self, campo: &str) -> String {
        self.no.texto_em(&[campo]).unwrap_or_default().to_string()
    }

    fn numero<T: FromStr>(&self, campo: &str) -> Result<T, ErroLeitura> {
        let texto = self.texto(campo)?;
        texto.parse().map_err(|_| ErroLeitura::CampoInvalido {
            campo: self.nome(campo),
            valor: texto,
        })
    }

    fn decimal(&self, campo: &str) -> Result<Decimal, ErroLeitura> {
        let texto = self.texto(campo)?;
        // NF-e usa ponto e nunca separador de milhar; vírgula aqui é erro.
        if texto.contains(',') {
            return Err(ErroLeitura::CampoInvalido {
                campo: self.nome(campo),
                valor: texto,
            });
        }
        Decimal::from_str(&texto).map_err(|_| ErroLeitura::CampoInvalido {
            campo: self.nome(campo),
            valor: texto,
        })
    }

    fn dinheiro(&self, campo: &str) -> Result<Dinheiro, ErroLeitura> {
        self.decimal(campo).map(Dinheiro::new)
    }

    fn dinheiro_opcional(&self, campo: &str) -> Result<Dinheiro, ErroLeitura> {
        if self.no.texto_em(&[campo]).is_none() {
            return Ok(Dinheiro::ZERO);
        }
        self.dinheiro(campo)
    }

    fn percentual(&self, campo: &str) -> Result<Percentual, ErroLeitura> {
        self.decimal(campo).map(Percentual::new)
    }

    /// CNPJ do participante; aceita CPF (pessoa física) para não recusar a nota.
    fn documento(&self) -> Result<String, ErroLeitura> {
        self.no
            .texto_em(&["CNPJ"])
            .or_else(|| self.no.texto_em(&["CPF"]))
            .map(str::to_string)
            .ok_or_else(|| ErroLeitura::CampoAusente(self.nome("CNPJ")))
    }
}

/// Lê o XML de uma NF-e (nfeProc ou NFe).
pub fn ler(xml: &str) -> Result<NotaFiscal, ErroLeitura> {
    let raiz = arvore(xml)?;
    let (nfe, protocolo) = match raiz.nome.as_str() {
        "nfeProc" => {
            let nfe = raiz
                .filho("NFe")
                .ok_or_else(|| ErroLeitura::CampoAusente("nfeProc/NFe".into()))?;
            (nfe, raiz.caminho(&["protNFe", "infProt"]))
        }
        "NFe" => (&raiz, None),
        outro => return Err(ErroLeitura::NaoENfe(outro.to_string())),
    };
    let inf = Leitor::em(nfe, "NFe").sub("infNFe")?;
    let chave = inf
        .no
        .atributo("Id")
        .map(|id| id.trim().trim_start_matches("NFe").to_string())
        .ok_or_else(|| ErroLeitura::CampoAusente("NFe/infNFe/@Id".into()))?;

    let ide = inf.sub("ide")?;
    let dh = ide.texto("dhEmi")?;
    let emitida_em = DateTime::parse_from_rfc3339(&dh).map_err(|_| ErroLeitura::CampoInvalido {
        campo: ide.nome("dhEmi"),
        valor: dh,
    })?;
    let referencias = ide
        .no
        .filhos_chamados("NFref")
        .filter_map(|r| r.texto_em(&["refNFe"]))
        .map(str::to_string)
        .collect();

    let emit = inf.sub("emit")?;
    let crt = emit.texto("CRT")?;
    let regime = Regime::do_crt(&crt).ok_or(ErroLeitura::CampoInvalido {
        campo: emit.nome("CRT"),
        valor: crt,
    })?;
    let emitente = Participante {
        cnpj: emit.documento()?,
        nome: emit.texto("xNome")?,
        uf: emit
            .talvez_sub("enderEmit")
            .map(|e| e.texto_ou_vazio("UF"))
            .unwrap_or_default(),
    };
    let dest = inf.sub("dest")?;
    let destinatario = Participante {
        cnpj: dest.documento()?,
        nome: dest.texto_ou_vazio("xNome"),
        uf: dest
            .talvez_sub("enderDest")
            .map(|e| e.texto_ou_vazio("UF"))
            .unwrap_or_default(),
    };

    let mut itens = Vec::new();
    for (i, det) in inf.no.filhos_chamados("det").enumerate() {
        itens.push(ler_item(&Leitor::em(det, format!("det[{}]", i + 1)))?);
    }
    if itens.is_empty() {
        return Err(ErroLeitura::SemItens);
    }

    let total = inf.sub("total")?;
    let icms = total.sub("ICMSTot")?;
    let ibs_cbs = match total.talvez_sub("IBSCBSTot") {
        None => None,
        Some(t) => Some(TotaisIbsCbs {
            base: t.dinheiro("vBCIBSCBS")?,
            ibs: t.sub("gIBS")?.dinheiro("vIBS")?,
            cbs: t.sub("gCBS")?.dinheiro("vCBS")?,
        }),
    };

    let protocolo = match protocolo {
        None => None,
        Some(p) => {
            let p = Leitor::em(p, "protNFe/infProt");
            Some(Protocolo {
                status: p.numero("cStat")?,
                motivo: p.texto_ou_vazio("xMotivo"),
                numero: p.texto_ou_vazio("nProt"),
            })
        }
    };

    Ok(NotaFiscal {
        chave,
        modelo: ide.texto("mod")?,
        serie: ide.numero("serie")?,
        numero: ide.numero("nNF")?,
        emitida_em,
        emitente,
        regime,
        destinatario,
        itens,
        totais: Totais {
            valor_produtos: icms.dinheiro("vProd")?,
            valor_nota: icms.dinheiro("vNF")?,
            ibs_cbs,
        },
        referencias,
        protocolo,
    })
}

fn ler_item(det: &Leitor<'_>) -> Result<Item, ErroLeitura> {
    let numero = det
        .no
        .atributo("nItem")
        .ok_or_else(|| ErroLeitura::CampoAusente(det.nome("@nItem")))?
        .parse()
        .map_err(|_| ErroLeitura::CampoInvalido {
            campo: det.nome("@nItem"),
            valor: det.no.atributo("nItem").unwrap_or_default().into(),
        })?;
    let prod = det.sub("prod")?;
    let tributos = match det
        .talvez_sub("imposto")
        .and_then(|i| i.talvez_sub("IBSCBS"))
    {
        None => None,
        Some(g) => Some(ler_ibs_cbs(&g)?),
    };
    Ok(Item {
        numero,
        codigo: prod.texto_ou_vazio("cProd"),
        descricao: prod.texto("xProd")?,
        ncm: prod.texto_ou_vazio("NCM"),
        cfop: prod.texto_ou_vazio("CFOP"),
        unidade: prod.texto("uCom")?,
        quantidade: prod.decimal("qCom")?,
        valor_unitario: prod.decimal("vUnCom")?,
        valor_produto: prod.dinheiro("vProd")?,
        desconto: prod.dinheiro_opcional("vDesc")?,
        frete: prod.dinheiro_opcional("vFrete")?,
        outros: prod.dinheiro_opcional("vOutro")?,
        tributos,
    })
}

fn ler_ibs_cbs(g: &Leitor<'_>) -> Result<IbsCbs, ErroLeitura> {
    let cst = g.texto("CST")?;
    let class_trib = g.texto_ou_vazio("cClassTrib");
    let Some(grupo) = g.talvez_sub("gIBSCBS") else {
        // CST de não incidência: não tem base nem valores.
        return Ok(IbsCbs {
            cst,
            class_trib,
            base: Dinheiro::ZERO,
            cbs: None,
            ibs_uf: None,
            ibs_mun: None,
        });
    };
    let parcela = |nome: &str,
                   aliquota: &str,
                   valor: &str|
     -> Result<Option<Parcela>, ErroLeitura> {
        let Some(p) = grupo.talvez_sub(nome) else {
            return Ok(None);
        };
        let reducao = match p.talvez_sub("gRed") {
            Some(r) if r.no.texto_em(&["pRedAliq"]).is_some() => Some(r.percentual("pRedAliq")?),
            _ => None,
        };
        Ok(Some(Parcela {
            aliquota: p.percentual(aliquota)?,
            reducao,
            valor: p.dinheiro(valor)?,
        }))
    };
    Ok(IbsCbs {
        base: grupo.dinheiro("vBC")?,
        ibs_uf: parcela("gIBSUF", "pIBSUF", "vIBSUF")?,
        ibs_mun: parcela("gIBSMun", "pIBSMun", "vIBSMun")?,
        cbs: parcela("gCBS", "pCBS", "vCBS")?,
        cst,
        class_trib,
    })
}
