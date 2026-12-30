//! Relatório para o contador: o crédito do mês, item por item, em CSV.
//!
//! Separador `;` e vírgula decimal (o Excel em português abre direto), e BOM
//! UTF-8 no começo para os acentos não virarem lixo.

use axum::extract::{Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use dominio::credito::{MotivoSemDireito, Situacao};
use dominio::papel::Acao;
use serde::Deserialize;

use crate::analise::carregar;
use crate::plataforma::sessao::Usuario;
use crate::plataforma::{ApiErro, Estado, Resultado};

#[derive(Deserialize)]
pub struct Filtro {
    mes: String,
}

/// Campo de CSV: aspas se tiver separador, aspas ou quebra de linha. E fórmula
/// (=, +, -, @) ganha um apóstrofo, para o Excel não executar nada ("CSV injection").
fn campo(texto: &str) -> String {
    let mut t = texto.replace(['\r', '\n'], " ");
    if t.starts_with(['=', '+', '-', '@']) {
        t.insert(0, '\'');
    }
    if t.contains([';', '"']) {
        format!("\"{}\"", t.replace('"', "\"\""))
    } else {
        t
    }
}

fn valor(d: rust_decimal::Decimal) -> String {
    format!("{:.2}", d).replace('.', ",")
}

fn situacao(s: &Situacao) -> &'static str {
    match s {
        Situacao::Apropriavel => "Apropriável",
        Situacao::Travado => "Travado",
        Situacao::SemDireito(MotivoSemDireito::AntesDaVigencia) => "Sem direito: antes de 2027",
        Situacao::SemDireito(MotivoSemDireito::UsoPessoal) => "Sem direito: uso pessoal",
        Situacao::SemDireito(MotivoSemDireito::SemTributo) => "Sem direito: sem tributo",
        Situacao::SemDireito(MotivoSemDireito::Substituida) => "Sem direito: nota substituída",
    }
}

pub async fn creditos_csv(
    State(estado): State<Estado>,
    u: Usuario,
    Query(f): Query<Filtro>,
) -> Resultado<Response> {
    u.exigir(Acao::Exportar)?;
    if f.mes.len() != 7
        || !f
            .mes
            .chars()
            .enumerate()
            .all(|(i, c)| if i == 4 { c == '-' } else { c.is_ascii_digit() })
    {
        return Err(ApiErro::Invalido("Mês no formato AAAA-MM.".into()));
    }
    let notas = carregar(&estado, &u.empresa_id, &u.empresa_cnpj, None).await?;
    let mut csv = String::from(
        "\u{feff}Competência;Emissão;Fornecedor;CNPJ;NF-e;Chave;Item;Descrição;NCM;Valor da operação;CBS;IBS;Crédito;Situação\n",
    );
    for n in notas.iter().filter(|n| n.nota.competencia() == f.mes) {
        for c in &n.credito.itens {
            let Some(item) = n.nota.itens.iter().find(|i| i.numero == c.item) else {
                continue;
            };
            let linha = [
                f.mes.clone(),
                n.nota.emitida_em.format("%d/%m/%Y").to_string(),
                campo(&n.nota.emitente.nome),
                campo(&n.nota.emitente.cnpj),
                n.nota.numero.to_string(),
                campo(&n.nota.chave),
                c.item.to_string(),
                campo(&item.descricao),
                campo(&item.ncm),
                valor(c.valor_operacao.valor()),
                valor(c.cbs.valor()),
                valor(c.ibs.valor()),
                valor(c.total.valor()),
                situacao(&c.situacao).to_string(),
            ];
            csv.push_str(&linha.join(";"));
            csv.push('\n');
        }
    }
    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"creditos-{}.csv\"", f.mes),
            ),
        ],
        csv,
    )
        .into_response())
}

#[cfg(test)]
mod testes {
    use super::campo;

    #[test]
    fn campo_seguro_para_o_excel() {
        assert_eq!(campo("Moinho; Filhos"), "\"Moinho; Filhos\"");
        assert_eq!(campo("=HYPERLINK(\"x\")"), "\"'=HYPERLINK(\"\"x\"\")\"");
        assert_eq!(campo("Leite\nUHT"), "Leite UHT");
    }
}
