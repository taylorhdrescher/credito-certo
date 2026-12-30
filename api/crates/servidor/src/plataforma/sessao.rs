//! Sessão por cookie e proteção contra CSRF.
//!
//! - `CC_SESSAO`: token aleatório de 256 bits, `HttpOnly` (o JavaScript não
//!   lê) e `SameSite=Lax`. No banco fica só o SHA-256 dele. Expira em 8 h.
//! - `CC_XSRF`: outro token, legível pelo JavaScript do site. Todo pedido que
//!   muda algo precisa repetir esse valor no cabeçalho `X-XSRF-TOKEN`. Um site
//!   malicioso consegue fazer o navegador mandar o cookie, mas não consegue
//!   ler o valor para pôr no cabeçalho ("double submit cookie").
//!
//! Os nomes têm prefixo `CC_` porque no localhost os cookies valem para todas
//! as portas, e os outros projetos do portfólio rodam ao lado.

use axum::extract::{FromRequestParts, Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, Method, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use chrono::Duration;
use dominio::documento::Cnpj;
use dominio::papel::{Acao, Papel};
use sha2::{Digest, Sha256};
use sqlx::Row;

use super::banco::{instante, ler_instante};
use super::{ApiErro, Estado};

pub const COOKIE_SESSAO: &str = "CC_SESSAO";
pub const COOKIE_XSRF: &str = "CC_XSRF";
pub const CABECALHO_XSRF: &str = "x-xsrf-token";
pub const DURACAO_SESSAO_HORAS: i64 = 8;

pub fn token_aleatorio() -> String {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).expect("o sistema operacional precisa fornecer números aleatórios");
    hex::encode(bytes)
}

pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

pub fn ler_cookie(headers: &HeaderMap, nome: &str) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|par| par.trim().split_once('='))
        .find(|(k, _)| *k == nome)
        .map(|(_, v)| v.to_string())
        .filter(|v| !v.is_empty())
}

/// Monta o `Set-Cookie`. `max_idade` = 0 apaga o cookie.
pub fn cookie(
    nome: &str,
    valor: &str,
    max_idade: i64,
    http_only: bool,
    seguro: bool,
) -> HeaderValue {
    let mut texto = format!("{nome}={valor}; Path=/; Max-Age={max_idade}; SameSite=Lax");
    if http_only {
        texto.push_str("; HttpOnly");
    }
    if seguro {
        texto.push_str("; Secure");
    }
    HeaderValue::from_str(&texto).expect("cookie só tem caracteres válidos")
}

/// Comparação em tempo constante (não revela quantos caracteres acertou).
fn iguais(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

/// Middleware: pedido que altera dado precisa do token anti-CSRF e, se o
/// navegador mandou `Origin`, ela precisa ser o site do Crédito Certo.
pub async fn exigir_csrf(State(estado): State<Estado>, req: Request, next: Next) -> Response {
    if matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS) {
        return next.run(req).await;
    }
    let headers = req.headers();
    if let Some(origem) = headers.get(header::ORIGIN).and_then(|o| o.to_str().ok())
        && origem != estado.config.origem_web
    {
        return ApiErro::Csrf.into_response();
    }
    let cookie = ler_cookie(headers, COOKIE_XSRF);
    let cabecalho = headers.get(CABECALHO_XSRF).and_then(|v| v.to_str().ok());
    match (cookie, cabecalho) {
        (Some(c), Some(h)) if iguais(&c, h) => next.run(req).await,
        _ => ApiErro::Csrf.into_response(),
    }
}

/// Quem está logado. Use como parâmetro do handler: sem sessão válida, 401.
#[derive(Clone, Debug)]
pub struct Usuario {
    pub id: String,
    pub nome: String,
    pub email: String,
    pub papel: Papel,
    pub empresa_id: String,
    pub empresa_nome: String,
    pub empresa_cnpj: Cnpj,
}

impl Usuario {
    pub fn exigir(&self, acao: Acao) -> Result<(), ApiErro> {
        if self.papel.pode(acao) {
            Ok(())
        } else {
            Err(ApiErro::Proibido(
                "O seu papel na empresa não permite fazer isso.",
            ))
        }
    }
}

impl FromRequestParts<Estado> for Usuario {
    type Rejection = ApiErro;

    async fn from_request_parts(parts: &mut Parts, estado: &Estado) -> Result<Usuario, ApiErro> {
        let token = ler_cookie(&parts.headers, COOKIE_SESSAO).ok_or(ApiErro::NaoAutenticado)?;
        let linha = sqlx::query(
            "SELECT u.id, u.nome, u.email, u.papel, e.id AS empresa_id, e.nome AS empresa_nome, e.cnpj, s.expira_em \
             FROM sessoes s JOIN usuarios u ON u.id = s.usuario_id JOIN empresas e ON e.id = u.empresa_id \
             WHERE s.token_hash = $1",
        )
        .bind(hash_token(&token))
        .fetch_optional(&estado.banco)
        .await?
        .ok_or(ApiErro::NaoAutenticado)?;

        let expira: String = linha.try_get("expira_em")?;
        if ler_instante(&expira) <= estado.relogio.agora() {
            return Err(ApiErro::NaoAutenticado);
        }
        let papel: String = linha.try_get("papel")?;
        let cnpj: String = linha.try_get("cnpj")?;
        Ok(Usuario {
            id: linha.try_get("id")?,
            nome: linha.try_get("nome")?,
            email: linha.try_get("email")?,
            papel: Papel::parse(&papel)
                .ok_or_else(|| ApiErro::Interno(format!("papel desconhecido: {papel}")))?,
            empresa_id: linha.try_get("empresa_id")?,
            empresa_nome: linha.try_get("empresa_nome")?,
            empresa_cnpj: Cnpj::parse(&cnpj)
                .map_err(|e| ApiErro::Interno(format!("cnpj da empresa: {e}")))?,
        })
    }
}

/// Cria a sessão e devolve o cabeçalho `Set-Cookie`.
pub async fn abrir_sessao(estado: &Estado, usuario_id: &str) -> Result<HeaderValue, ApiErro> {
    let token = token_aleatorio();
    let agora = estado.relogio.agora();
    sqlx::query("INSERT INTO sessoes (token_hash, usuario_id, criada_em, expira_em) VALUES ($1, $2, $3, $4)")
        .bind(hash_token(&token))
        .bind(usuario_id)
        .bind(instante(agora))
        .bind(instante(agora + Duration::hours(DURACAO_SESSAO_HORAS)))
        .execute(&estado.banco)
        .await?;
    Ok(cookie(
        COOKIE_SESSAO,
        &token,
        DURACAO_SESSAO_HORAS * 3600,
        true,
        estado.config.cookie_seguro,
    ))
}

pub async fn fechar_sessao(estado: &Estado, headers: &HeaderMap) -> Result<HeaderValue, ApiErro> {
    if let Some(token) = ler_cookie(headers, COOKIE_SESSAO) {
        sqlx::query("DELETE FROM sessoes WHERE token_hash = $1")
            .bind(hash_token(&token))
            .execute(&estado.banco)
            .await?;
    }
    Ok(cookie(
        COOKIE_SESSAO,
        "",
        0,
        true,
        estado.config.cookie_seguro,
    ))
}
