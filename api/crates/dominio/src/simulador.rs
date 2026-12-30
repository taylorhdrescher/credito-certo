//! O outro lado: **o pequeno fornecedor** que vende para empresas.
//!
//! Quem está no Simples recolhe CBS dentro do DAS, e o cliente só leva de
//! crédito a parcela de CBS que está no DAS (um pedaço pequeno). No **Simples
//! híbrido** a empresa recolhe CBS/IBS por fora, com a alíquota cheia, e o
//! cliente leva o crédito inteiro. Vale a pena?
//!
//! É uma **simulação simplificada** para começar a conversa com o contador,
//! não um cálculo de apuração:
//!
//! - Simples puro: paga o DAS; o cliente leva `alíquota do DAS × parcela da CBS no DAS`.
//! - Híbrido: paga o DAS sem a parcela da CBS, mais `alíquota cheia × (vendas − compras com crédito)`;
//!   o cliente leva a alíquota cheia.
//! - O ganho do cliente só existe nas vendas para empresas (B2B). Na venda para
//!   o consumidor final o híbrido só custa mais.

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::dinheiro::{Dinheiro, Percentual};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entrada {
    pub faturamento_mensal: Dinheiro,
    /// Quanto das vendas vai para empresas que tomam crédito.
    pub fatia_b2b: Percentual,
    /// Alíquota efetiva do DAS.
    pub aliquota_das: Percentual,
    /// Quanto do DAS é CBS (na repartição do anexo; no Anexo I, faixa 1, PIS+Cofins = 15,5%).
    pub parcela_cbs_no_das: Percentual,
    /// Compras do mês de fornecedores que dão crédito cheio.
    pub compras_com_credito: Dinheiro,
    /// CBS + IBS da tabela vigente.
    pub aliquota_cheia: Percentual,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cenario {
    /// A cada R$ 100 vendidos, quanto o cliente leva de crédito.
    pub credito_a_cada_100: Dinheiro,
    /// Crédito que os clientes empresa levam no mês.
    pub credito_dos_clientes: Dinheiro,
    /// O que a empresa paga de tributo no mês (DAS + CBS/IBS por fora).
    pub tributos_do_mes: Dinheiro,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Recomendacao {
    FicarNoSimples,
    Empate,
    HibridoPodeCompensar,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resultado {
    pub simples: Cenario,
    pub hibrido: Cenario,
    /// Quanto o híbrido custa a mais por mês para quem vende.
    pub custo_extra: Dinheiro,
    /// Quanto de crédito a mais os clientes levam por mês.
    pub ganho_dos_clientes: Dinheiro,
    /// `ganho_dos_clientes − custo_extra`: o que sobra para negociar preço.
    pub saldo: Dinheiro,
    /// Desconto que daria para oferecer aos clientes empresa sem perder nada.
    pub desconto_possivel: Percentual,
    pub recomendacao: Recomendacao,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ErroSimulacao {
    #[error("{0} precisa estar entre 0% e 100%")]
    PercentualForaDaFaixa(&'static str),
    #[error("{0} não pode ser negativo")]
    Negativo(&'static str),
}

fn conferir(e: &Entrada) -> Result<(), ErroSimulacao> {
    for (nome, p) in [
        ("A fatia de vendas para empresas", e.fatia_b2b),
        ("A alíquota do DAS", e.aliquota_das),
        ("A parcela da CBS no DAS", e.parcela_cbs_no_das),
        ("A alíquota cheia", e.aliquota_cheia),
    ] {
        if p < Percentual::ZERO || p > Percentual::CEM {
            return Err(ErroSimulacao::PercentualForaDaFaixa(nome));
        }
    }
    if e.faturamento_mensal < Dinheiro::ZERO {
        return Err(ErroSimulacao::Negativo("O faturamento"));
    }
    if e.compras_com_credito < Dinheiro::ZERO {
        return Err(ErroSimulacao::Negativo("As compras"));
    }
    Ok(())
}

pub fn simular(e: &Entrada) -> Result<Resultado, ErroSimulacao> {
    conferir(e)?;
    let cem = Dinheiro::new(Decimal::ONE_HUNDRED);
    let aliquota_simples = e.aliquota_das.fracao(e.parcela_cbs_no_das);
    let vendas_b2b = e.faturamento_mensal.aplicar(e.fatia_b2b);

    let das = e.faturamento_mensal.aplicar(e.aliquota_das);
    let cbs_no_das = das.aplicar(e.parcela_cbs_no_das);
    let por_fora = (e.faturamento_mensal - e.compras_com_credito)
        .aplicar(e.aliquota_cheia)
        .max(Dinheiro::ZERO);

    let simples = Cenario {
        credito_a_cada_100: cem.aplicar(aliquota_simples),
        credito_dos_clientes: vendas_b2b.aplicar(aliquota_simples),
        tributos_do_mes: das,
    };
    let hibrido = Cenario {
        credito_a_cada_100: cem.aplicar(e.aliquota_cheia),
        credito_dos_clientes: vendas_b2b.aplicar(e.aliquota_cheia),
        tributos_do_mes: das - cbs_no_das + por_fora,
    };

    let custo_extra = hibrido.tributos_do_mes - simples.tributos_do_mes;
    let ganho = hibrido.credito_dos_clientes - simples.credito_dos_clientes;
    let saldo = ganho - custo_extra;

    // Diferença de até 0,5% do faturamento é empate: o resto da conta decide.
    let margem = e
        .faturamento_mensal
        .aplicar(Percentual::new(Decimal::new(5, 1)));
    let recomendacao = if saldo.distancia(Dinheiro::ZERO) <= margem {
        Recomendacao::Empate
    } else if saldo > Dinheiro::ZERO {
        Recomendacao::HibridoPodeCompensar
    } else {
        Recomendacao::FicarNoSimples
    };
    let desconto_possivel = if saldo > Dinheiro::ZERO && !vendas_b2b.eh_zero() {
        saldo.percentual_de(vendas_b2b)
    } else {
        Percentual::ZERO
    };

    Ok(Resultado {
        simples,
        hibrido,
        custo_extra,
        ganho_dos_clientes: ganho,
        saldo,
        desconto_possivel,
        recomendacao,
    })
}

#[cfg(test)]
mod testes {
    use super::*;
    use rust_decimal_macros::dec;

    fn entrada(fatia_b2b: Decimal, compras: Decimal) -> Entrada {
        Entrada {
            faturamento_mensal: Dinheiro::new(dec!(100000)),
            fatia_b2b: Percentual::new(fatia_b2b),
            aliquota_das: Percentual::new(dec!(7.3)),
            parcela_cbs_no_das: Percentual::new(dec!(15.5)),
            compras_com_credito: Dinheiro::new(compras),
            aliquota_cheia: Percentual::new(dec!(10.5)),
        }
    }

    #[test]
    fn distribuidora_que_vende_para_empresas() {
        let r = simular(&entrada(dec!(90), dec!(60000))).expect("ok");
        // DAS 7.300,00; CBS dentro dele 1.131,50; por fora 10,5% × 40.000 = 4.200,00
        assert_eq!(r.simples.tributos_do_mes, Dinheiro::new(dec!(7300)));
        assert_eq!(r.hibrido.tributos_do_mes, Dinheiro::new(dec!(10368.50)));
        assert_eq!(r.custo_extra, Dinheiro::new(dec!(3068.50)));
        // 90.000 × 10,5% − 90.000 × 1,1315%
        assert_eq!(r.ganho_dos_clientes, Dinheiro::new(dec!(8431.65)));
        assert_eq!(r.simples.credito_a_cada_100, Dinheiro::new(dec!(1.13)));
        assert_eq!(r.hibrido.credito_a_cada_100, Dinheiro::new(dec!(10.50)));
        assert_eq!(r.recomendacao, Recomendacao::HibridoPodeCompensar);
        assert!(r.desconto_possivel > Percentual::new(dec!(5.9)));
    }

    #[test]
    fn padaria_que_vende_so_para_o_consumidor() {
        let r = simular(&entrada(dec!(0), dec!(30000))).expect("ok");
        assert_eq!(r.ganho_dos_clientes, Dinheiro::ZERO);
        assert_eq!(r.recomendacao, Recomendacao::FicarNoSimples);
        assert_eq!(r.desconto_possivel, Percentual::ZERO);
    }

    #[test]
    fn compras_maiores_que_vendas_nao_viram_tributo_negativo() {
        let r = simular(&entrada(dec!(50), dec!(150000))).expect("ok");
        // por fora fica zero (o saldo credor fica para depois, fora desta conta)
        assert_eq!(
            r.hibrido.tributos_do_mes,
            Dinheiro::new(dec!(7300)) - Dinheiro::new(dec!(1131.50))
        );
    }

    #[test]
    fn recusa_entrada_sem_sentido() {
        let mut e = entrada(dec!(120), dec!(0));
        assert_eq!(
            simular(&e),
            Err(ErroSimulacao::PercentualForaDaFaixa(
                "A fatia de vendas para empresas"
            ))
        );
        e.fatia_b2b = Percentual::new(dec!(10));
        e.faturamento_mensal = Dinheiro::new(dec!(-1));
        assert_eq!(simular(&e), Err(ErroSimulacao::Negativo("O faturamento")));
    }
}
