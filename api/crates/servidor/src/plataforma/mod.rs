//! Plataforma: o que todo módulo usa (configuração, banco, erros, sessão).

pub mod banco;
pub mod config;
pub mod erro;
pub mod sessao;

use std::ops::Deref;
use std::sync::{Arc, Mutex};

use chrono::Duration;
use dominio::relogio::Relogio;
use dominio::tabela::TabelaAliquotas;
use dominio::tentativas::LimiteTentativas;
use sqlx::AnyPool;

pub use config::Config;
pub use erro::{ApiErro, Resultado};

/// Estado compartilhado por todas as requisições. Clonar é barato (é um `Arc`).
#[derive(Clone)]
pub struct Estado(Arc<Interno>);

pub struct Interno {
    pub banco: AnyPool,
    pub relogio: Arc<dyn Relogio>,
    pub tabela: TabelaAliquotas,
    pub config: Config,
    pub tentativas: Mutex<LimiteTentativas>,
}

impl Estado {
    pub fn novo(banco: AnyPool, relogio: Arc<dyn Relogio>, config: Config) -> Estado {
        Estado(Arc::new(Interno {
            banco,
            relogio,
            tabela: TabelaAliquotas::padrao(),
            config,
            tentativas: Mutex::new(LimiteTentativas::novo(5, Duration::minutes(15))),
        }))
    }
}

impl Deref for Estado {
    type Target = Interno;
    fn deref(&self) -> &Interno {
        &self.0
    }
}

/// Registra um evento na linha do tempo da empresa.
pub async fn registrar_evento<'e, E>(
    executor: E,
    empresa_id: &str,
    em: chrono::DateTime<chrono::Utc>,
    usuario_id: Option<&str>,
    tipo: &str,
    alvo: Option<&str>,
    detalhe: &str,
) -> Result<(), sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Any>,
{
    sqlx::query("INSERT INTO eventos (id, empresa_id, em, usuario_id, tipo, alvo, detalhe) VALUES ($1, $2, $3, $4, $5, $6, $7)")
        .bind(banco::novo_id())
        .bind(empresa_id)
        .bind(banco::instante(em))
        .bind(usuario_id.map(str::to_string))
        .bind(tipo)
        .bind(alvo.map(str::to_string))
        .bind(detalhe)
        .execute(executor)
        .await?;
    Ok(())
}
