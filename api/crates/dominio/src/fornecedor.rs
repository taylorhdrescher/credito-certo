//! Resumo por fornecedor: quanto se comprou, quanto virou crédito e quanto travou.
//!
//! Fornecedor = **raiz do CNPJ** (8 primeiras posições): matriz e filiais do
//! mesmo grupo contam como um só.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::credito::CreditoNota;
use crate::dinheiro::{Dinheiro, Percentual};
use crate::nota::{NotaFiscal, Regime};

/// Uma nota já analisada (nota + crédito calculado).
#[derive(Clone, Copy)]
pub struct Analisada<'a> {
    pub nota: &'a NotaFiscal,
    pub credito: &'a CreditoNota,
    pub substituida: bool,
}

impl Analisada<'_> {
    /// Entra na conta de compras? Nota substituída conta pela nova; nota sem
    /// autorização não é compra.
    pub fn conta_como_compra(&self) -> bool {
        !self.substituida && self.nota.protocolo.as_ref().is_some_and(|p| p.autorizada())
    }
}

pub fn raiz(cnpj: &str) -> String {
    cnpj.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(8)
        .collect::<String>()
        .to_ascii_uppercase()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResumoFornecedor {
    pub raiz: String,
    pub cnpj: String,
    pub nome: String,
    pub regime: Regime,
    pub notas: u32,
    pub notas_com_trava: u32,
    pub compras: Dinheiro,
    pub apropriavel: Dinheiro,
    pub travado: Dinheiro,
    /// Crédito apropriável sobre o valor comprado.
    pub taxa_credito: Percentual,
    /// Percentual de notas com trava.
    pub taxa_problema: Percentual,
    pub ultima_compra: NaiveDate,
}

pub fn resumir(analisadas: &[Analisada<'_>]) -> Vec<ResumoFornecedor> {
    let mut grupos: BTreeMap<String, ResumoFornecedor> = BTreeMap::new();
    for a in analisadas.iter().filter(|a| !a.substituida) {
        let r = raiz(&a.nota.emitente.cnpj);
        let dia = a.nota.data_emissao();
        let entrada = grupos.entry(r.clone()).or_insert_with(|| ResumoFornecedor {
            raiz: r,
            cnpj: a.nota.emitente.cnpj.clone(),
            nome: a.nota.emitente.nome.clone(),
            regime: a.nota.regime,
            notas: 0,
            notas_com_trava: 0,
            compras: Dinheiro::ZERO,
            apropriavel: Dinheiro::ZERO,
            travado: Dinheiro::ZERO,
            taxa_credito: Percentual::ZERO,
            taxa_problema: Percentual::ZERO,
            ultima_compra: dia,
        });
        entrada.notas += 1;
        if a.credito.tem_trava() {
            entrada.notas_com_trava += 1;
        }
        if a.conta_como_compra() {
            entrada.compras += a.nota.totais.valor_nota;
        }
        entrada.apropriavel += a.credito.apropriavel;
        entrada.travado += a.credito.travado;
        if dia >= entrada.ultima_compra {
            // nome e regime mais recentes (o fornecedor pode ter mudado de regime)
            entrada.ultima_compra = dia;
            entrada.nome = a.nota.emitente.nome.clone();
            entrada.regime = a.nota.regime;
            entrada.cnpj = a.nota.emitente.cnpj.clone();
        }
    }
    let mut lista: Vec<ResumoFornecedor> = grupos
        .into_values()
        .map(|mut f| {
            f.taxa_credito = f.apropriavel.percentual_de(f.compras);
            f.taxa_problema = Dinheiro::new(f.notas_com_trava.into())
                .percentual_de(Dinheiro::new(f.notas.into()));
            f
        })
        .collect();
    lista.sort_by(|a, b| b.compras.cmp(&a.compras).then_with(|| a.nome.cmp(&b.nome)));
    lista
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::credito::{Contexto, calcular};
    use crate::documento::Cnpj;
    use crate::nota::Protocolo;
    use crate::tabela::TabelaAliquotas;
    use crate::verificacao::testes::{empresa, nota_boa};
    use rust_decimal_macros::dec;
    use std::collections::HashMap;

    fn analisar(notas: &[NotaFiscal]) -> Vec<CreditoNota> {
        let (empresa, tabela, categorias) = (empresa(), TabelaAliquotas::padrao(), HashMap::new());
        notas
            .iter()
            .map(|n| {
                calcular(
                    n,
                    &Contexto {
                        empresa: &empresa,
                        tabela: &tabela,
                        categorias: &categorias,
                        substituida: false,
                    },
                )
            })
            .collect()
    }

    #[test]
    fn agrupa_matriz_e_filial_e_conta_travas() {
        let boa = nota_boa();
        let mut da_filial = nota_boa();
        da_filial.emitente.cnpj = Cnpj::com_digitos("MOINHOSA0002")
            .expect("ok")
            .como_str()
            .into();
        let mut cancelada = nota_boa();
        cancelada.protocolo = Some(Protocolo {
            status: 101,
            motivo: "Cancelada".into(),
            numero: "1".into(),
        });
        let notas = vec![boa, da_filial, cancelada];
        let creditos = analisar(&notas);
        let analisadas: Vec<Analisada> = notas
            .iter()
            .zip(&creditos)
            .map(|(nota, credito)| Analisada {
                nota,
                credito,
                substituida: false,
            })
            .collect();

        let lista = resumir(&analisadas);
        assert_eq!(lista.len(), 1);
        let f = &lista[0];
        assert_eq!(f.raiz, "MOINHOSA");
        assert_eq!(f.notas, 3);
        // a da filial tem trava de chave (a chave aponta para a matriz)
        assert_eq!(f.notas_com_trava, 2);
        // a cancelada não é compra
        assert_eq!(f.compras, Dinheiro::new(dec!(696)));
        assert_eq!(f.apropriavel, Dinheiro::new(dec!(36.55)));
    }

    #[test]
    fn nota_substituida_fica_fora() {
        let notas = vec![nota_boa()];
        let creditos = analisar(&notas);
        let analisadas = vec![Analisada {
            nota: &notas[0],
            credito: &creditos[0],
            substituida: true,
        }];
        assert!(resumir(&analisadas).is_empty());
    }
}
