//! O comparador: **o mais barato na etiqueta nem sempre é o mais barato**.
//!
//! Custo efetivo de um insumo = preço pago − crédito que ele gera. Em dez sacos
//! de farinha a R$ 98,00, cada saco gera R$ 10,29 de crédito e custa R$ 87,71.
//! Os de R$ 93,50 do fornecedor do Simples geram R$ 0,58 e custam R$ 92,92:
//! pareciam mais baratos e saem R$ 5,21 mais caros por saco.
//!
//! "Mesmo insumo" = mesmo **NCM** e mesma **unidade** (cada fornecedor escreve
//! a descrição de um jeito, mas o NCM é o mesmo).

use std::collections::BTreeMap;

use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};

use crate::credito::{Categoria, MotivoSemDireito, Situacao};
use crate::dinheiro::Dinheiro;
use crate::fornecedor::{Analisada, raiz};
use crate::nota::Regime;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Oferta {
    pub fornecedor_raiz: String,
    pub fornecedor_nome: String,
    pub regime: Regime,
    pub quantidade: Decimal,
    pub valor: Dinheiro,
    /// Crédito apropriável.
    pub credito: Dinheiro,
    /// Crédito se as pendências fossem corrigidas (apropriável + travado).
    pub credito_potencial: Dinheiro,
    pub preco_unitario: Decimal,
    pub credito_unitario: Decimal,
    pub custo_efetivo: Decimal,
    pub custo_se_corrigir: Decimal,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Insumo {
    pub ncm: String,
    pub unidade: String,
    pub descricao: String,
    /// Ordenadas pelo custo efetivo (a primeira é a mais barata de verdade).
    pub ofertas: Vec<Oferta>,
    /// Raiz do fornecedor mais barato na etiqueta.
    pub mais_barato_na_etiqueta: String,
    /// O mais barato na etiqueta não é o mais barato de verdade.
    pub inverte: bool,
    /// Quanto teria sobrado comprando tudo do mais barato de verdade.
    pub economia_possivel: Dinheiro,
}

fn quatro_casas(v: Decimal) -> Decimal {
    v.round_dp_with_strategy(4, RoundingStrategy::MidpointAwayFromZero)
}

pub fn comparar(analisadas: &[Analisada<'_>]) -> Vec<Insumo> {
    // (ncm, unidade) -> raiz -> oferta acumulada
    let mut mapa: BTreeMap<(String, String), (String, BTreeMap<String, Oferta>)> = BTreeMap::new();

    for a in analisadas.iter().filter(|a| a.conta_como_compra()) {
        for item in &a.nota.itens {
            let Some(credito) = a.credito.itens.iter().find(|c| c.item == item.numero) else {
                continue;
            };
            // Compra de antes de 2027 (ano de teste) não tem crédito nenhum e puxaria a
            // média para baixo: preço daquela época não serve para comparar custo efetivo.
            let antes = credito.situacao == Situacao::SemDireito(MotivoSemDireito::AntesDaVigencia);
            if antes
                || credito.categoria == Categoria::UsoPessoal
                || item.quantidade <= Decimal::ZERO
            {
                continue;
            }
            let chave = (item.ncm.clone(), item.unidade.trim().to_uppercase());
            let (_, ofertas) = mapa
                .entry(chave)
                .or_insert_with(|| (item.descricao.clone(), BTreeMap::new()));
            let r = raiz(&a.nota.emitente.cnpj);
            let oferta = ofertas.entry(r.clone()).or_insert_with(|| Oferta {
                fornecedor_raiz: r,
                fornecedor_nome: a.nota.emitente.nome.clone(),
                regime: a.nota.regime,
                quantidade: Decimal::ZERO,
                valor: Dinheiro::ZERO,
                credito: Dinheiro::ZERO,
                credito_potencial: Dinheiro::ZERO,
                preco_unitario: Decimal::ZERO,
                credito_unitario: Decimal::ZERO,
                custo_efetivo: Decimal::ZERO,
                custo_se_corrigir: Decimal::ZERO,
            });
            oferta.quantidade += item.quantidade;
            oferta.valor += credito.valor_operacao;
            match credito.situacao {
                Situacao::Apropriavel => {
                    oferta.credito += credito.total;
                    oferta.credito_potencial += credito.total;
                }
                Situacao::Travado => oferta.credito_potencial += credito.total,
                Situacao::SemDireito(_) => {}
            }
        }
    }

    let mut insumos: Vec<Insumo> = mapa
        .into_iter()
        .map(|((ncm, unidade), (descricao, ofertas))| {
            let mut ofertas: Vec<Oferta> = ofertas
                .into_values()
                .map(|mut o| {
                    o.preco_unitario = quatro_casas(o.valor.valor() / o.quantidade);
                    o.credito_unitario = quatro_casas(o.credito.valor() / o.quantidade);
                    o.custo_efetivo = o.preco_unitario - o.credito_unitario;
                    o.custo_se_corrigir =
                        o.preco_unitario - quatro_casas(o.credito_potencial.valor() / o.quantidade);
                    o
                })
                .collect();
            ofertas.sort_by(|a, b| {
                a.custo_efetivo
                    .cmp(&b.custo_efetivo)
                    .then_with(|| a.fornecedor_nome.cmp(&b.fornecedor_nome))
            });

            let etiqueta = ofertas
                .iter()
                .min_by(|a, b| {
                    a.preco_unitario
                        .cmp(&b.preco_unitario)
                        .then_with(|| a.custo_efetivo.cmp(&b.custo_efetivo))
                })
                .map(|o| o.fornecedor_raiz.clone())
                .unwrap_or_default();
            let menor = ofertas.first().map(|o| o.custo_efetivo).unwrap_or_default();
            let economia = ofertas
                .iter()
                .map(|o| Dinheiro::new((o.custo_efetivo - menor) * o.quantidade))
                .sum();
            let inverte = ofertas
                .first()
                .is_some_and(|o| o.fornecedor_raiz != etiqueta);

            Insumo {
                ncm,
                unidade,
                descricao,
                mais_barato_na_etiqueta: etiqueta,
                inverte,
                economia_possivel: economia,
                ofertas,
            }
        })
        .collect();

    // Primeiro onde há escolha (2+ fornecedores) e mais dinheiro em jogo.
    insumos.sort_by(|a, b| {
        (b.ofertas.len() > 1)
            .cmp(&(a.ofertas.len() > 1))
            .then_with(|| b.economia_possivel.cmp(&a.economia_possivel))
            .then_with(|| a.descricao.cmp(&b.descricao))
    });
    insumos
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::credito::{Contexto, CreditoNota, calcular};
    use crate::dinheiro::Percentual;
    use crate::documento::{ChaveAcesso, Cnpj};
    use crate::nota::{NotaFiscal, Parcela};
    use crate::tabela::TabelaAliquotas;
    use crate::verificacao::testes::{empresa, nota_boa};
    use rust_decimal_macros::dec;
    use std::collections::HashMap;

    /// Nota de 10 sacos de farinha, do fornecedor `base12`.
    fn farinha(base12: &str, regime: Regime, preco: Decimal, aliquota_cbs: Decimal) -> NotaFiscal {
        let cnpj = Cnpj::com_digitos(base12).expect("ok");
        let mut n = nota_boa();
        n.emitente.cnpj = cnpj.como_str().into();
        n.emitente.nome = base12[..8].to_string();
        n.regime = regime;
        n.chave = ChaveAcesso::montar("35", "2702", &cnpj, 55, 1, 4821, 1);
        n.itens.truncate(1);
        let item = &mut n.itens[0];
        item.quantidade = dec!(10);
        item.valor_unitario = preco;
        item.valor_produto = Dinheiro::new(preco * dec!(10));
        let base = item.valor_produto;
        let t = item.tributos.as_mut().expect("trib");
        t.base = base;
        let p = |a: Decimal| {
            Some(Parcela {
                aliquota: Percentual::new(a),
                reducao: None,
                valor: base.aplicar(Percentual::new(a)),
            })
        };
        t.cbs = p(aliquota_cbs);
        t.ibs_uf = p(dec!(0.05));
        t.ibs_mun = p(dec!(0.05));
        n.totais.valor_nota = base;
        n.totais.valor_produtos = base;
        n.totais.ibs_cbs = Some(crate::nota::TotaisIbsCbs {
            base,
            ibs: n.valor_ibs_destacado(),
            cbs: n.valor_cbs_destacado(),
        });
        n
    }

    fn rodar(notas: &[NotaFiscal]) -> Vec<Insumo> {
        let (empresa, tabela, categorias) = (empresa(), TabelaAliquotas::padrao(), HashMap::new());
        let creditos: Vec<CreditoNota> = notas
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
            .collect();
        let analisadas: Vec<Analisada> = notas
            .iter()
            .zip(&creditos)
            .map(|(nota, credito)| Analisada {
                nota,
                credito,
                substituida: false,
            })
            .collect();
        comparar(&analisadas)
    }

    #[test]
    fn o_mais_barato_na_etiqueta_sai_mais_caro() {
        let regular = farinha("MOINHOSA0001", Regime::Normal, dec!(98), dec!(10.4));
        let simples = farinha(
            "GRAOFINO0001",
            Regime::SimplesNacional,
            dec!(93.50),
            dec!(0.52),
        );
        let insumos = rodar(&[regular, simples]);
        assert_eq!(insumos.len(), 1);
        let farinha = &insumos[0];
        assert_eq!(farinha.mais_barato_na_etiqueta, "GRAOFINO");
        assert!(farinha.inverte);
        assert_eq!(farinha.ofertas[0].fornecedor_raiz, "MOINHOSA");
        // 98 − (101,92 + 0,49 + 0,49) / 10 = 98 − 10,29 = 87,71
        assert_eq!(farinha.ofertas[0].custo_efetivo, dec!(87.71));
        // 93,50 − (4,86 + 0,47 + 0,47) / 10 = 93,50 − 0,58 = 92,92
        assert_eq!(farinha.ofertas[1].custo_efetivo, dec!(92.92));
        // 10 sacos × (92,92 − 87,71)
        assert_eq!(farinha.economia_possivel, Dinheiro::new(dec!(52.10)));
    }

    #[test]
    fn quando_o_barato_e_barato_mesmo_nao_inverte() {
        let a = farinha("MOINHOSA0001", Regime::Normal, dec!(90), dec!(10.4));
        let b = farinha("GRAOFINO0001", Regime::Normal, dec!(95), dec!(10.4));
        let insumos = rodar(&[a, b]);
        assert!(!insumos[0].inverte);
        assert_eq!(insumos[0].mais_barato_na_etiqueta, "MOINHOSA");
    }

    #[test]
    fn credito_travado_aparece_como_potencial() {
        let mut travada = farinha("MOINHOSA0001", Regime::Normal, dec!(98), dec!(10.4));
        travada.destinatario.cnpj = Cnpj::com_digitos("OUTRAEMP0001")
            .expect("ok")
            .como_str()
            .into();
        let insumos = rodar(&[travada]);
        let o = &insumos[0].ofertas[0];
        assert_eq!(o.credito, Dinheiro::ZERO);
        assert_eq!(o.custo_efetivo, dec!(98));
        assert_eq!(o.custo_se_corrigir, dec!(87.71));
    }

    #[test]
    fn compra_de_2026_nao_entra_na_media() {
        let mut antiga = farinha("MOINHOSA0001", Regime::Normal, dec!(80), dec!(0.9));
        antiga.emitida_em =
            chrono::DateTime::parse_from_rfc3339("2026-12-10T10:00:00-03:00").expect("data");
        let atual = farinha("MOINHOSA0001", Regime::Normal, dec!(98), dec!(10.4));
        let insumos = rodar(&[antiga, atual]);
        let o = &insumos[0].ofertas[0];
        // Só a nota de 2027 conta: o preço e o crédito são os dela.
        assert_eq!(o.quantidade, dec!(10));
        assert_eq!(o.custo_efetivo, dec!(87.71));
    }
}
