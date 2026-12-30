//! A mensagem para o fornecedor, pronta para colar no e-mail ou no WhatsApp.
//!
//! Sai dos achados da nota: cada trava vira um item com o que está errado e o
//! que pedir. Pedidos repetidos (dois itens com o mesmo erro) aparecem uma vez.

use crate::dinheiro::Dinheiro;
use crate::nota::NotaFiscal;
use crate::verificacao::Achado;

pub fn carta(nota: &NotaFiscal, achados: &[Achado], empresa: &str, em_risco: Dinheiro) -> String {
    let travas: Vec<&Achado> = achados.iter().filter(|a| a.trava()).collect();
    let mut texto = format!(
        "Olá, {}!\n\nRecebemos a NF-e nº {}, série {}, emitida em {} (chave {}).\n",
        nota.emitente.nome,
        nota.numero,
        nota.serie,
        nota.emitida_em.format("%d/%m/%Y"),
        nota.chave
    );
    if travas.is_empty() {
        texto.push_str("\nEstá tudo certo com ela. Obrigado!\n");
        texto.push_str(&format!("\n{empresa}\n"));
        return texto;
    }
    texto.push_str("Ao conferir a CBS e o IBS da nota, encontramos o seguinte:\n");
    let mut pedidos: Vec<&str> = Vec::new();
    for (i, a) in travas.iter().enumerate() {
        let onde = a.item.map(|n| format!(" (item {n})")).unwrap_or_default();
        texto.push_str(&format!(
            "\n{}. {}{}: {}.",
            i + 1,
            a.codigo.titulo(),
            onde,
            a.detalhe
        ));
        if !pedidos.contains(&a.codigo.pedido()) {
            pedidos.push(a.codigo.pedido());
        }
    }
    texto.push_str("\n\nPara corrigir, pedimos:\n");
    for p in &pedidos {
        texto.push_str(&format!("- {p};\n"));
    }
    texto.push_str(&format!(
        "\nEnquanto isso, {} de crédito ficam travados do nosso lado. Na nota de ajuste, por favor, referencie a chave acima (campo NFref) e nos envie o XML de distribuição.\n\nObrigado,\n{empresa}\n",
        em_risco.brl()
    ));
    texto
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::tabela::TabelaAliquotas;
    use crate::verificacao::testes::{empresa, nota_boa};
    use crate::verificacao::{Codigo, verificar};
    use rust_decimal_macros::dec;

    #[test]
    fn lista_os_problemas_e_os_pedidos_sem_repetir() {
        let mut n = nota_boa();
        n.itens[0].tributos = None;
        n.itens[1].tributos = None;
        n.totais.ibs_cbs = None;
        let achados = verificar(&n, &empresa(), &TabelaAliquotas::padrao());
        assert_eq!(
            achados
                .iter()
                .filter(|a| a.codigo == Codigo::SemDestaque)
                .count(),
            2
        );
        let texto = carta(
            &n,
            &achados,
            "Padaria Trigo Bom",
            Dinheiro::new(dec!(36.55)),
        );
        assert!(texto.contains("1. Item sem CBS/IBS destacados (item 1)"));
        assert!(texto.contains("2. Item sem CBS/IBS destacados (item 2)"));
        assert_eq!(texto.matches("emitir nota complementar").count(), 1);
        assert!(texto.contains("R$ 36,55 de crédito ficam travados"));
        assert!(texto.ends_with("Padaria Trigo Bom\n"));
    }

    #[test]
    fn nota_sem_trava_agradece() {
        let n = nota_boa();
        let texto = carta(&n, &[], "Padaria", Dinheiro::ZERO);
        assert!(texto.contains("Está tudo certo"));
    }
}
