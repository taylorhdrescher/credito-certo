//! Ponto de entrada.
//!
//! - `credito-certo`                  sobe a API (porta 8094 por padrão).
//! - `credito-certo exemplos <pasta>` grava os XML de exemplo da demonstração.

use std::sync::Arc;

use dominio::relogio::{Relogio, RelogioDeslocado, RelogioDoSistema};
use servidor::plataforma::{Config, Estado, banco};
use servidor::{demo, rotas};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,sqlx=warn")),
        )
        .init();

    let argumentos: Vec<String> = std::env::args().collect();
    if argumentos.get(1).map(String::as_str) == Some("exemplos") {
        let pasta = argumentos.get(2).map(String::as_str).unwrap_or("exemplos");
        match demo::gravar_exemplos(std::path::Path::new(pasta)) {
            Ok(arquivos) => arquivos.iter().for_each(|a| println!("gravado: {a}")),
            Err(e) => {
                eprintln!("não deu para gravar os exemplos: {e}");
                std::process::exit(1);
            }
        }
        return;
    }

    if let Err(e) = subir().await {
        tracing::error!("{e}");
        std::process::exit(1);
    }
}

async fn subir() -> Result<(), String> {
    let config = Config::do_ambiente()?;
    let pool = banco::conectar(&config.banco)
        .await
        .map_err(|e| format!("não conectou no banco: {e}"))?;
    banco::migrar(&pool)
        .await
        .map_err(|e| format!("migração falhou: {e}"))?;

    let relogio: Arc<dyn Relogio> = match config.hoje {
        Some(inicio) => Arc::new(RelogioDeslocado::comecando_em(inicio)),
        None => Arc::new(RelogioDoSistema),
    };
    let estado = Estado::novo(pool, relogio, config.clone());
    if config.demo
        && demo::semear(&estado)
            .await
            .map_err(|e| format!("demonstração: {e:?}"))?
    {
        tracing::info!("padaria de demonstração criada");
    }

    let endereco = std::env::var("CC_ENDERECO").unwrap_or_else(|_| "127.0.0.1".into());
    let ouvinte = tokio::net::TcpListener::bind((endereco.as_str(), config.porta))
        .await
        .map_err(|e| format!("não abriu a porta {}: {e}", config.porta))?;
    tracing::info!(
        "Crédito Certo ouvindo em http://{}:{} (demo: {}, hoje: {})",
        endereco,
        config.porta,
        config.demo,
        estado.relogio.agora().format("%d/%m/%Y")
    );
    axum::serve(ouvinte, rotas(estado))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .map_err(|e| e.to_string())
}
