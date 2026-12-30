//! # Servidor do Crédito Certo
//!
//! Monólito modular: cada módulo é uma área do produto e conversa com o
//! domínio, nunca o contrário.
//!
//! | Módulo           | Rotas                                   |
//! |------------------|-----------------------------------------|
//! | [`contas`]       | entrar, sair, eu, demonstração          |
//! | [`notas`]        | importar XML/ZIP, listar, ver, marcar   |
//! | [`casos`]        | pendências: cobrar, descartar           |
//! | [`painel`]       | o resumo do mês                         |
//! | [`fornecedores`] | resumo por fornecedor e comparador      |
//! | [`regras`]       | tabela de alíquotas, catálogo, simulador|
//! | [`relatorios`]   | CSV para o contador                     |
//! | [`demo`]         | padaria fictícia e arquivos de exemplo  |

pub mod analise;
pub mod casos;
pub mod contas;
pub mod demo;
pub mod fornecedores;
pub mod notas;
pub mod painel;
pub mod plataforma;
pub mod regras;
pub mod relatorios;

use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::{HeaderValue, header};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde_json::{Value, json};

use plataforma::{ApiErro, Estado, sessao};

async fn saude(State(estado): State<Estado>) -> Json<Value> {
    Json(json!({
        "ok": true,
        "demo": estado.config.demo,
        "hoje": estado.relogio.agora().format("%Y-%m-%d").to_string(),
    }))
}

async fn nao_encontrado() -> ApiErro {
    ApiErro::NaoEncontrado("Rota não encontrada.")
}

/// Cabeçalhos de segurança e "não guarde em cache" em toda resposta da API.
async fn cabecalhos(req: Request, next: Next) -> Response {
    let mut resposta = next.run(req).await;
    let h = resposta.headers_mut();
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    resposta
}

pub fn rotas(estado: Estado) -> Router {
    let api = Router::new()
        .route("/saude", get(saude))
        .route("/csrf", get(contas::csrf))
        .route("/entrar", post(contas::entrar))
        .route("/demo/entrar", post(contas::entrar_demo))
        .route("/sair", post(contas::sair))
        .route("/eu", get(contas::eu))
        .route("/painel", get(painel::painel))
        .route(
            "/notas",
            // Lote de até 500 notas: o limite padrão de 2 MB é pouco.
            get(notas::listar)
                .post(notas::importar)
                .layer(DefaultBodyLimit::max(80 * 1024 * 1024)),
        )
        .route("/notas/{id}", get(notas::detalhe))
        .route("/notas/{id}/xml", get(notas::xml))
        .route("/notas/{id}/itens/{item}/categoria", put(notas::marcar))
        .route("/pendencias", get(casos::listar))
        .route("/pendencias/{id}", get(casos::detalhe))
        .route("/pendencias/{id}/cobrar", post(casos::cobrar))
        .route("/pendencias/{id}/descartar", post(casos::descartar))
        .route("/fornecedores", get(fornecedores::listar))
        .route("/comparador", get(fornecedores::comparador))
        .route("/simulador", get(regras::simulador))
        .route("/regras", get(regras::regras))
        .route("/relatorios/creditos.csv", get(relatorios::creditos_csv))
        .route("/exemplos", get(demo::exemplos))
        .route("/exemplos/{nome}", get(demo::exemplo))
        .fallback(nao_encontrado)
        .layer(middleware::from_fn_with_state(
            estado.clone(),
            sessao::exigir_csrf,
        ));
    Router::new()
        .nest("/api", api)
        .layer(middleware::from_fn(cabecalhos))
        .with_state(estado)
}
