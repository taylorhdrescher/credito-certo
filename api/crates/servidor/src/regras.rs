//! Regras públicas: a tabela de alíquotas, o catálogo do que trava o crédito
//! e o simulador do Simples híbrido (não precisam de login: não têm dado de ninguém).

use std::str::FromStr;

use axum::Json;
use axum::extract::{Query, State};
use dominio::dinheiro::{Dinheiro, Percentual};
use dominio::simulador::{Entrada, Resultado as ResultadoSimulacao, simular};
use dominio::tabela::Vigencia;
use dominio::verificacao::{Codigo, Gravidade};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::plataforma::{ApiErro, Estado, Resultado};

#[derive(Serialize)]
pub struct CodigoTela {
    codigo: Codigo,
    gravidade: Gravidade,
    nota_inteira: bool,
    titulo: &'static str,
    explicacao: &'static str,
    pedido: &'static str,
}

#[derive(Serialize)]
pub struct Regras {
    vigencias: Vec<Vigencia>,
    codigos: Vec<CodigoTela>,
}

pub async fn regras(State(estado): State<Estado>) -> Json<Regras> {
    Json(Regras {
        vigencias: estado.tabela.vigencias().to_vec(),
        codigos: Codigo::TODOS
            .iter()
            .map(|&c| CodigoTela {
                codigo: c,
                gravidade: c.gravidade(),
                nota_inteira: c.da_nota_inteira(),
                titulo: c.titulo(),
                explicacao: c.explicacao(),
                pedido: c.pedido(),
            })
            .collect(),
    })
}

#[derive(Deserialize)]
pub struct Parametros {
    faturamento: String,
    b2b: String,
    das: String,
    parcela: Option<String>,
    compras: Option<String>,
}

#[derive(Serialize)]
pub struct Simulacao {
    #[serde(flatten)]
    resultado: ResultadoSimulacao,
    aliquota_cheia: Percentual,
}

fn numero(nome: &str, texto: &str) -> Result<Decimal, ApiErro> {
    Decimal::from_str(&texto.trim().replace(',', "."))
        .map_err(|_| ApiErro::Invalido(format!("{nome}: número inválido.")))
}

/// `GET /api/simulador?faturamento=100000&b2b=90&das=7.3&parcela=15.5&compras=60000`
pub async fn simulador(
    State(estado): State<Estado>,
    Query(p): Query<Parametros>,
) -> Resultado<Json<Simulacao>> {
    let hoje = estado.relogio.agora().date_naive();
    // A alíquota cheia é a da tabela de hoje (ou a de 2027, se hoje ainda é 2026).
    let vigencia = estado
        .tabela
        .vigente_em(hoje)
        .filter(|v| v.gera_credito)
        .or_else(|| estado.tabela.vigencias().iter().find(|v| v.gera_credito))
        .ok_or_else(|| ApiErro::Interno("tabela sem vigência que gera crédito".into()))?;
    let aliquota_cheia = vigencia.total();
    let entrada = Entrada {
        faturamento_mensal: Dinheiro::new(numero("Faturamento", &p.faturamento)?),
        fatia_b2b: Percentual::new(numero("Vendas para empresas", &p.b2b)?),
        aliquota_das: Percentual::new(numero("Alíquota do DAS", &p.das)?),
        parcela_cbs_no_das: Percentual::new(numero(
            "Parcela da CBS",
            p.parcela.as_deref().unwrap_or("15.5"),
        )?),
        compras_com_credito: Dinheiro::new(numero("Compras", p.compras.as_deref().unwrap_or("0"))?),
        aliquota_cheia,
    };
    let resultado = simular(&entrada).map_err(|e| ApiErro::Invalido(e.to_string()))?;
    Ok(Json(Simulacao {
        resultado,
        aliquota_cheia,
    }))
}
