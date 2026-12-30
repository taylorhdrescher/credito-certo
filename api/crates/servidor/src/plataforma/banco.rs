//! Banco de dados: um código SQL só para SQLite e PostgreSQL.
//!
//! O driver "Any" do SQLx manda o SQL direto para o banco escolhido na URL.
//! Para o mesmo texto funcionar nos dois, o projeto segue três regras:
//!
//! 1. Só tipos `TEXT` e `BIGINT` (datas em texto ISO-8601 UTC, que ordena
//!    certo como texto; dinheiro em texto decimal, nunca `REAL`).
//! 2. Parâmetros `$1, $2...` sempre em ordem crescente no texto.
//! 3. Somas e regras ficam no Rust (o domínio), não no SQL.
//!
//! No computador os testes rodam no SQLite; no CI rodam de novo no PostgreSQL.

use std::path::Path;

use chrono::{DateTime, SecondsFormat, Utc};
use sqlx::any::AnyPoolOptions;
use sqlx::{AnyPool, Executor};

const MIGRACOES: &[(i64, &str)] = &[(1, include_str!("migracoes/001_inicial.sql"))];

pub async fn conectar(url: &str) -> Result<AnyPool, sqlx::Error> {
    sqlx::any::install_default_drivers();
    let sqlite = url.starts_with("sqlite:");
    if sqlite {
        criar_pasta_do_arquivo(url);
    }
    AnyPoolOptions::new()
        .max_connections(if sqlite { 4 } else { 10 })
        .after_connect(move |conexao, _| {
            Box::pin(async move {
                if sqlite {
                    // No SQLite a checagem de chave estrangeira vem desligada.
                    conexao.execute("PRAGMA foreign_keys = ON").await?;
                    conexao.execute("PRAGMA busy_timeout = 5000").await?;
                }
                Ok(())
            })
        })
        .connect(url)
        .await
}

fn criar_pasta_do_arquivo(url: &str) {
    let caminho = url
        .trim_start_matches("sqlite://")
        .trim_start_matches("sqlite:");
    let caminho = caminho.split('?').next().unwrap_or_default();
    if caminho.is_empty() || caminho.starts_with(':') {
        return;
    }
    if let Some(pasta) = Path::new(caminho)
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
    {
        let _ = std::fs::create_dir_all(pasta);
    }
}

/// Aplica as migrações que ainda não rodaram, cada uma numa transação.
pub async fn migrar(banco: &AnyPool) -> Result<(), sqlx::Error> {
    banco.execute("CREATE TABLE IF NOT EXISTS migracoes (versao BIGINT PRIMARY KEY, aplicada_em TEXT NOT NULL)").await?;
    for (versao, sql) in MIGRACOES {
        let ja: Option<(i64,)> = sqlx::query_as("SELECT versao FROM migracoes WHERE versao = $1")
            .bind(*versao)
            .fetch_optional(banco)
            .await?;
        if ja.is_some() {
            continue;
        }
        let mut tx = banco.begin().await?;
        for comando in comandos(sql) {
            sqlx::query(sqlx::AssertSqlSafe(comando))
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query("INSERT INTO migracoes (versao, aplicada_em) VALUES ($1, $2)")
            .bind(*versao)
            .bind(instante(Utc::now()))
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
    }
    Ok(())
}

/// Separa o arquivo de migração em comandos: tira as linhas de comentário
/// (que podem ter `;`) e corta nos `;`.
fn comandos(sql: &str) -> Vec<String> {
    let sem_comentario: String = sql
        .lines()
        .filter(|l| !l.trim_start().starts_with("--"))
        .collect::<Vec<_>>()
        .join("\n");
    sem_comentario
        .split(';')
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .map(str::to_string)
        .collect()
}

/// Instante em texto, sempre no mesmo formato (ordena certo como texto).
pub fn instante(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Millis, true)
}

pub fn ler_instante(texto: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(texto)
        .map(|t| t.with_timezone(&Utc))
        .unwrap_or_default()
}

/// UUID v7: aleatório, mas em ordem de criação (bom para índice).
pub fn novo_id() -> String {
    uuid::Uuid::now_v7().to_string()
}
