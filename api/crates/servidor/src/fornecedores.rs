//! Fornecedores e o comparador de custo efetivo.

use axum::Json;
use axum::extract::State;
use dominio::comparador::{Insumo, comparar};
use dominio::dinheiro::Dinheiro;
use dominio::fornecedor::{Analisada, ResumoFornecedor, resumir};
use dominio::papel::Acao;
use serde::Serialize;

use crate::analise::{NotaCarregada, carregar};
use crate::plataforma::sessao::Usuario;
use crate::plataforma::{Estado, Resultado};

pub async fn listar(
    State(estado): State<Estado>,
    u: Usuario,
) -> Resultado<Json<Vec<ResumoFornecedor>>> {
    u.exigir(Acao::VerNotas)?;
    let notas = carregar(&estado, &u.empresa_id, &u.empresa_cnpj, None).await?;
    let analisadas: Vec<Analisada> = notas.iter().map(NotaCarregada::analisada).collect();
    Ok(Json(resumir(&analisadas)))
}

#[derive(Serialize)]
pub struct Comparador {
    insumos: Vec<Insumo>,
    economia_total: Dinheiro,
    invertidos: usize,
}

pub async fn comparador(State(estado): State<Estado>, u: Usuario) -> Resultado<Json<Comparador>> {
    u.exigir(Acao::VerNotas)?;
    let notas = carregar(&estado, &u.empresa_id, &u.empresa_cnpj, None).await?;
    let analisadas: Vec<Analisada> = notas.iter().map(NotaCarregada::analisada).collect();
    let insumos = comparar(&analisadas);
    Ok(Json(Comparador {
        economia_total: insumos.iter().map(|i| i.economia_possivel).sum(),
        invertidos: insumos.iter().filter(|i| i.inverte).count(),
        insumos,
    }))
}
