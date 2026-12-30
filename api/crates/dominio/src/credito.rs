//! O crédito de CBS/IBS de uma nota, item por item.
//!
//! Cada item cai em uma de três situações:
//!
//! - **Apropriável**: pode abater do imposto da empresa.
//! - **Travado**: o crédito existe, mas um achado (ver [`crate::verificacao`])
//!   impede o uso até o fornecedor corrigir. É dinheiro em risco.
//! - **Sem direito**: a lei não dá crédito (nota de 2026, item de uso pessoal,
//!   operação sem tributo, nota já substituída por outra).
//!
//! O valor do crédito é o que foi **destacado** na nota. Quando o item nem tem
//! destaque, o valor em risco é uma estimativa: base × alíquota da tabela.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::dinheiro::Dinheiro;
use crate::documento::Cnpj;
use crate::nota::{Item, NotaFiscal};
use crate::tabela::TabelaAliquotas;
use crate::verificacao::{Achado, verificar};

/// Para que a empresa usou o item. Quem decide é ela (a nota não diz).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Categoria {
    /// Entra na produção (farinha, embalagem, gás do forno).
    #[default]
    Insumo,
    /// Comprado para revender.
    Revenda,
    /// Bem de uso e consumo pessoal (do sócio ou de terceiros): sem crédito.
    UsoPessoal,
}

impl Categoria {
    pub fn parse(texto: &str) -> Option<Categoria> {
        match texto {
            "insumo" => Some(Categoria::Insumo),
            "revenda" => Some(Categoria::Revenda),
            "uso_pessoal" => Some(Categoria::UsoPessoal),
            _ => None,
        }
    }

    pub fn como_str(self) -> &'static str {
        match self {
            Categoria::Insumo => "insumo",
            Categoria::Revenda => "revenda",
            Categoria::UsoPessoal => "uso_pessoal",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MotivoSemDireito {
    /// Emitida antes de a CBS valer de verdade (2026 era teste).
    AntesDaVigencia,
    UsoPessoal,
    /// CST 410 ou alíquota zerada: não houve tributo, não há crédito.
    SemTributo,
    /// Outra nota corrigiu esta: o crédito passa a ser o da nova.
    Substituida,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "tipo", content = "motivo")]
pub enum Situacao {
    Apropriavel,
    Travado,
    SemDireito(MotivoSemDireito),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreditoItem {
    pub item: u32,
    pub categoria: Categoria,
    pub valor_operacao: Dinheiro,
    pub cbs: Dinheiro,
    pub ibs: Dinheiro,
    /// `cbs + ibs`. Se travado e sem destaque, é a estimativa pela tabela.
    pub total: Dinheiro,
    pub estimado: bool,
    pub situacao: Situacao,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreditoNota {
    pub itens: Vec<CreditoItem>,
    pub achados: Vec<Achado>,
    pub apropriavel: Dinheiro,
    pub travado: Dinheiro,
    pub sem_direito: Dinheiro,
}

impl CreditoNota {
    pub fn tem_trava(&self) -> bool {
        self.achados.iter().any(Achado::trava)
    }
}

/// O que o cálculo precisa saber além da nota.
pub struct Contexto<'a> {
    pub empresa: &'a Cnpj,
    pub tabela: &'a TabelaAliquotas,
    /// Categoria escolhida pela empresa para cada item (padrão: insumo).
    pub categorias: &'a HashMap<u32, Categoria>,
    /// A nota já foi substituída por outra que a corrigiu?
    pub substituida: bool,
}

pub fn calcular(nota: &NotaFiscal, ctx: &Contexto<'_>) -> CreditoNota {
    let achados = verificar(nota, ctx.empresa, ctx.tabela);
    let vigencia = ctx.tabela.vigente_em(nota.data_emissao());
    let antes_da_vigencia = vigencia.is_none_or(|v| !v.gera_credito);
    let nota_travada = achados
        .iter()
        .any(|a| a.trava() && a.codigo.da_nota_inteira());

    let itens: Vec<CreditoItem> = nota
        .itens
        .iter()
        .map(|item| {
            let categoria = ctx
                .categorias
                .get(&item.numero)
                .copied()
                .unwrap_or_default();
            let item_travado = nota_travada
                || achados
                    .iter()
                    .any(|a| a.trava() && a.item == Some(item.numero));
            let (cbs, ibs, estimado) = valores(item, nota, ctx.tabela, item_travado);
            let total = cbs + ibs;

            let situacao = if ctx.substituida {
                Situacao::SemDireito(MotivoSemDireito::Substituida)
            } else if antes_da_vigencia {
                Situacao::SemDireito(MotivoSemDireito::AntesDaVigencia)
            } else if categoria == Categoria::UsoPessoal {
                Situacao::SemDireito(MotivoSemDireito::UsoPessoal)
            } else if item_travado {
                Situacao::Travado
            } else if total.eh_zero() {
                Situacao::SemDireito(MotivoSemDireito::SemTributo)
            } else {
                Situacao::Apropriavel
            };

            CreditoItem {
                item: item.numero,
                categoria,
                valor_operacao: item.valor_operacao(),
                cbs,
                ibs,
                total,
                estimado,
                situacao,
            }
        })
        .collect();

    let soma = |f: fn(&Situacao) -> bool| {
        itens
            .iter()
            .filter(|i| f(&i.situacao))
            .map(|i| i.total)
            .sum()
    };
    CreditoNota {
        apropriavel: soma(|s| matches!(s, Situacao::Apropriavel)),
        travado: soma(|s| matches!(s, Situacao::Travado)),
        sem_direito: soma(|s| matches!(s, Situacao::SemDireito(_))),
        itens,
        achados,
    }
}

/// Valores de CBS e IBS do item. Travado e sem destaque: estima pela tabela,
/// para mostrar quanto está em risco.
fn valores(
    item: &Item,
    nota: &NotaFiscal,
    tabela: &TabelaAliquotas,
    travado: bool,
) -> (Dinheiro, Dinheiro, bool) {
    match &item.tributos {
        Some(t) => (t.valor_cbs(), t.valor_ibs(), false),
        None if travado => match tabela.vigente_em(nota.data_emissao()) {
            Some(v) => {
                let base = item.valor_operacao();
                (
                    base.aplicar(v.cbs),
                    base.aplicar(v.ibs_uf) + base.aplicar(v.ibs_mun),
                    true,
                )
            }
            None => (Dinheiro::ZERO, Dinheiro::ZERO, false),
        },
        None => (Dinheiro::ZERO, Dinheiro::ZERO, false),
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::nota::Protocolo;
    use crate::verificacao::testes::{empresa, nota_boa};
    use chrono::DateTime;
    use rust_decimal_macros::dec;

    fn calc(
        nota: &NotaFiscal,
        categorias: &HashMap<u32, Categoria>,
        substituida: bool,
    ) -> CreditoNota {
        let empresa = empresa();
        let tabela = TabelaAliquotas::padrao();
        calcular(
            nota,
            &Contexto {
                empresa: &empresa,
                tabela: &tabela,
                categorias,
                substituida,
            },
        )
    }

    #[test]
    fn nota_boa_e_toda_apropriavel() {
        let c = calc(&nota_boa(), &HashMap::new(), false);
        // 98 × 10,5% = 10,19 + 0,05 + 0,05 = 10,29 ; 250 × ... = 26,00 + 0,13 + 0,13 = 26,26
        assert_eq!(c.apropriavel, Dinheiro::new(dec!(36.55)));
        assert_eq!(c.travado, Dinheiro::ZERO);
        assert!(c.itens.iter().all(|i| i.situacao == Situacao::Apropriavel));
    }

    #[test]
    fn trava_de_nota_inteira_trava_todos_os_itens() {
        let mut n = nota_boa();
        n.protocolo = Some(Protocolo {
            status: 110,
            motivo: "Uso denegado".into(),
            numero: "1".into(),
        });
        let c = calc(&n, &HashMap::new(), false);
        assert_eq!(c.apropriavel, Dinheiro::ZERO);
        assert_eq!(c.travado, Dinheiro::new(dec!(36.55)));
        assert!(c.tem_trava());
    }

    #[test]
    fn trava_de_item_so_trava_aquele_item_e_estima_o_risco() {
        let mut n = nota_boa();
        n.itens[1].tributos = None;
        // sem o total, a nota inteira travaria; aqui o total bate com o item 1
        n.totais.ibs_cbs = Some(crate::nota::TotaisIbsCbs {
            base: Dinheiro::new(dec!(98)),
            ibs: n.valor_ibs_destacado(),
            cbs: n.valor_cbs_destacado(),
        });
        let c = calc(&n, &HashMap::new(), false);
        assert_eq!(c.itens[0].situacao, Situacao::Apropriavel);
        assert_eq!(c.itens[1].situacao, Situacao::Travado);
        assert!(c.itens[1].estimado);
        assert_eq!(c.travado, Dinheiro::new(dec!(26.26)));
        assert_eq!(c.apropriavel, Dinheiro::new(dec!(10.29)));
    }

    #[test]
    fn uso_pessoal_nao_da_credito() {
        let categorias = HashMap::from([(2, Categoria::UsoPessoal)]);
        let c = calc(&nota_boa(), &categorias, false);
        assert_eq!(
            c.itens[1].situacao,
            Situacao::SemDireito(MotivoSemDireito::UsoPessoal)
        );
        assert_eq!(c.apropriavel, Dinheiro::new(dec!(10.29)));
        assert_eq!(c.sem_direito, Dinheiro::new(dec!(26.26)));
    }

    #[test]
    fn nota_de_2026_e_sem_direito_mesmo_com_destaque() {
        let mut n = nota_boa();
        n.emitida_em = DateTime::parse_from_rfc3339("2026-12-20T08:00:00-03:00").expect("data");
        let c = calc(&n, &HashMap::new(), false);
        assert!(
            c.itens
                .iter()
                .all(|i| i.situacao == Situacao::SemDireito(MotivoSemDireito::AntesDaVigencia))
        );
        assert_eq!(c.apropriavel, Dinheiro::ZERO);
    }

    #[test]
    fn nota_substituida_nao_conta_duas_vezes() {
        let c = calc(&nota_boa(), &HashMap::new(), true);
        assert_eq!(c.apropriavel, Dinheiro::ZERO);
        assert_eq!(c.travado, Dinheiro::ZERO);
        assert!(
            c.itens
                .iter()
                .all(|i| i.situacao == Situacao::SemDireito(MotivoSemDireito::Substituida))
        );
    }

    #[test]
    fn cst_410_sem_tributo() {
        let mut n = nota_boa();
        let t = n.itens[0].tributos.as_mut().expect("trib");
        t.cst = "410".into();
        t.cbs = None;
        t.ibs_uf = None;
        t.ibs_mun = None;
        n.totais.ibs_cbs = Some(crate::nota::TotaisIbsCbs {
            base: Dinheiro::new(dec!(250)),
            ibs: n.valor_ibs_destacado(),
            cbs: n.valor_cbs_destacado(),
        });
        let c = calc(&n, &HashMap::new(), false);
        assert_eq!(
            c.itens[0].situacao,
            Situacao::SemDireito(MotivoSemDireito::SemTributo)
        );
        assert_eq!(c.apropriavel, Dinheiro::new(dec!(26.26)));
    }
}
