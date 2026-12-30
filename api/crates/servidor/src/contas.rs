//! Entrar, sair, "quem sou eu" e o botão da demonstração.

use std::sync::OnceLock;

use argon2::Argon2;
use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, header};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::Row;

use crate::demo;
use crate::plataforma::sessao::{self, COOKIE_XSRF, Usuario};
use crate::plataforma::{ApiErro, Estado, Resultado};

pub fn hash_senha(senha: &str) -> Result<String, ApiErro> {
    Argon2::default()
        .hash_password(senha.as_bytes())
        .map(|h| h.to_string())
        .map_err(|e| ApiErro::Interno(format!("argon2: {e}")))
}

fn senha_confere(senha: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|h| {
        Argon2::default()
            .verify_password(senha.as_bytes(), &h)
            .is_ok()
    })
}

/// Hash de mentira: quando o e-mail não existe, conferimos a senha contra ele
/// mesmo assim, para a resposta demorar o mesmo tanto (não dá para descobrir
/// quais e-mails têm conta pelo tempo de resposta).
fn hash_falso() -> &'static str {
    static HASH: OnceLock<String> = OnceLock::new();
    HASH.get_or_init(|| hash_senha("ninguem-tem-esta-senha").unwrap_or_default())
}

/// Entrega o cookie anti-CSRF (o site chama antes do primeiro formulário).
pub async fn csrf(State(estado): State<Estado>, headers: HeaderMap) -> Response {
    let mut resposta = Json(json!({ "ok": true })).into_response();
    if sessao::ler_cookie(&headers, COOKIE_XSRF).is_none() {
        let valor = sessao::cookie(
            COOKIE_XSRF,
            &sessao::token_aleatorio(),
            8 * 3600,
            false,
            estado.config.cookie_seguro,
        );
        resposta.headers_mut().append(header::SET_COOKIE, valor);
    }
    resposta
}

#[derive(Deserialize)]
pub struct Credenciais {
    email: String,
    senha: String,
}

pub async fn entrar(
    State(estado): State<Estado>,
    Json(c): Json<Credenciais>,
) -> Resultado<Response> {
    let email = c.email.trim().to_lowercase();
    let agora = estado.relogio.agora();
    {
        let mut limite = estado.tentativas.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(segundos) = limite.bloqueado(&email, agora) {
            return Err(ApiErro::MuitasTentativas(segundos));
        }
    }
    let linha = sqlx::query("SELECT id, senha_hash FROM usuarios WHERE email = $1")
        .bind(&email)
        .fetch_optional(&estado.banco)
        .await?;
    let (id, hash) = match &linha {
        Some(l) => (
            Some(l.try_get::<String, _>("id")?),
            l.try_get::<String, _>("senha_hash")?,
        ),
        None => (None, hash_falso().to_string()),
    };
    let confere = senha_confere(&c.senha, &hash);
    let Some(id) = id.filter(|_| confere) else {
        estado
            .tentativas
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .registrar_erro(&email, agora);
        return Err(ApiErro::Invalido("E-mail ou senha não conferem.".into()));
    };
    estado
        .tentativas
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .registrar_acerto(&email);
    let cookie = sessao::abrir_sessao(&estado, &id).await?;
    Ok(([(header::SET_COOKIE, cookie)], Json(json!({ "ok": true }))).into_response())
}

#[derive(Deserialize)]
pub struct EntradaDemo {
    papel: Option<String>,
}

/// "Entrar na demonstração" sem digitar senha. Só existe com `CC_DEMO` ligado.
pub async fn entrar_demo(
    State(estado): State<Estado>,
    Json(e): Json<EntradaDemo>,
) -> Resultado<Response> {
    if !estado.config.demo {
        return Err(ApiErro::NaoEncontrado(
            "A demonstração está desligada neste servidor.",
        ));
    }
    let email = demo::email_do_papel(e.papel.as_deref().unwrap_or("dono"))
        .ok_or_else(|| ApiErro::Invalido("Papel desconhecido.".into()))?;
    let id: String = sqlx::query("SELECT id FROM usuarios WHERE email = $1")
        .bind(email)
        .fetch_optional(&estado.banco)
        .await?
        .ok_or(ApiErro::NaoEncontrado(
            "A empresa de demonstração ainda não foi criada.",
        ))?
        .try_get("id")?;
    let cookie = sessao::abrir_sessao(&estado, &id).await?;
    Ok(([(header::SET_COOKIE, cookie)], Json(json!({ "ok": true }))).into_response())
}

pub async fn sair(State(estado): State<Estado>, headers: HeaderMap) -> Resultado<Response> {
    let cookie = sessao::fechar_sessao(&estado, &headers).await?;
    Ok(([(header::SET_COOKIE, cookie)], Json(json!({ "ok": true }))).into_response())
}

#[derive(Serialize)]
pub struct Eu {
    nome: String,
    email: String,
    papel: &'static str,
    empresa: EmpresaEu,
    hoje: String,
    demo: bool,
}

#[derive(Serialize)]
pub struct EmpresaEu {
    nome: String,
    cnpj: String,
}

pub async fn eu(State(estado): State<Estado>, u: Usuario) -> Json<Eu> {
    Json(Eu {
        nome: u.nome,
        email: u.email,
        papel: u.papel.como_str(),
        empresa: EmpresaEu {
            nome: u.empresa_nome,
            cnpj: u.empresa_cnpj.formatado(),
        },
        hoje: estado.relogio.agora().format("%Y-%m-%d").to_string(),
        demo: estado.config.demo,
    })
}
