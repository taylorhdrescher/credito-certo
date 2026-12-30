//! Todo erro da API vira JSON com a mesma cara:
//! `{ "erro": "mensagem para a pessoa", "codigo": "para_o_programa" }`.
//! Erro interno nunca vaza detalhe (o detalhe vai para o log).

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

#[derive(Debug)]
pub enum ApiErro {
    NaoAutenticado,
    Proibido(&'static str),
    NaoEncontrado(&'static str),
    Invalido(String),
    Conflito(String),
    MuitasTentativas(i64),
    Csrf,
    Interno(String),
}

pub type Resultado<T> = Result<T, ApiErro>;

impl IntoResponse for ApiErro {
    fn into_response(self) -> Response {
        let (status, codigo, mensagem) = match self {
            ApiErro::NaoAutenticado => (
                StatusCode::UNAUTHORIZED,
                "nao_autenticado",
                "Entre para continuar.".to_string(),
            ),
            ApiErro::Proibido(m) => (StatusCode::FORBIDDEN, "proibido", m.to_string()),
            ApiErro::NaoEncontrado(m) => (StatusCode::NOT_FOUND, "nao_encontrado", m.to_string()),
            ApiErro::Invalido(m) => (StatusCode::UNPROCESSABLE_ENTITY, "invalido", m),
            ApiErro::Conflito(m) => (StatusCode::CONFLICT, "conflito", m),
            ApiErro::MuitasTentativas(s) => (
                StatusCode::TOO_MANY_REQUESTS,
                "muitas_tentativas",
                format!("Muitas tentativas. Tente de novo em {} min.", (s + 59) / 60),
            ),
            ApiErro::Csrf => (
                StatusCode::FORBIDDEN,
                "csrf",
                "A página ficou velha. Recarregue e tente de novo.".to_string(),
            ),
            ApiErro::Interno(detalhe) => {
                tracing::error!(%detalhe, "erro interno");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "interno",
                    "Algo deu errado do nosso lado. Tente de novo.".to_string(),
                )
            }
        };
        (status, Json(json!({ "erro": mensagem, "codigo": codigo }))).into_response()
    }
}

impl From<sqlx::Error> for ApiErro {
    fn from(e: sqlx::Error) -> ApiErro {
        ApiErro::Interno(format!("banco: {e}"))
    }
}

impl From<serde_json::Error> for ApiErro {
    fn from(e: serde_json::Error) -> ApiErro {
        ApiErro::Interno(format!("json: {e}"))
    }
}
