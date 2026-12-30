//! Configuração lida das variáveis de ambiente (nada de segredo no código).
//!
//! | Variável           | Padrão                                     | Para quê                                  |
//! |--------------------|--------------------------------------------|-------------------------------------------|
//! | `CC_PORTA`         | `8094`                                     | porta HTTP                                |
//! | `CC_BANCO`         | `sqlite://data/credito-certo.db?mode=rwc`  | SQLite no PC, `postgres://...` em produção|
//! | `CC_DEMO`          | ligado no SQLite, desligado no PostgreSQL  | cria a padaria de demonstração            |
//! | `CC_HOJE`          | `2027-04-06` na demo                       | "hoje" da demo (`real` = relógio do PC)   |
//! | `CC_COOKIE_SEGURO` | `0`                                        | `1` em produção (cookie só por HTTPS)     |
//! | `CC_ORIGEM_WEB`    | `http://localhost:3104`                    | único site que pode mandar formulários    |

use chrono::{DateTime, NaiveDate, Utc};

#[derive(Clone, Debug)]
pub struct Config {
    pub porta: u16,
    pub banco: String,
    pub demo: bool,
    /// `Some` = a demo vive nesta data (relógio deslocado).
    pub hoje: Option<DateTime<Utc>>,
    pub cookie_seguro: bool,
    pub origem_web: String,
}

fn ligado(v: &str) -> bool {
    matches!(
        v.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "sim" | "on"
    )
}

impl Config {
    pub fn do_ambiente() -> Result<Config, String> {
        let var = |nome: &str| std::env::var(nome).ok().filter(|v| !v.trim().is_empty());
        let porta = match var("CC_PORTA") {
            Some(p) => p.parse().map_err(|_| format!("CC_PORTA inválida: {p}"))?,
            None => 8094,
        };
        let banco =
            var("CC_BANCO").unwrap_or_else(|| "sqlite://data/credito-certo.db?mode=rwc".into());
        let demo = var("CC_DEMO")
            .map(|v| ligado(&v))
            .unwrap_or_else(|| banco.starts_with("sqlite:"));
        let hoje = match var("CC_HOJE").as_deref() {
            Some("real") => None,
            Some(dia) => Some(meio_dia(dia)?),
            None if demo => Some(meio_dia("2027-04-06")?),
            None => None,
        };
        Ok(Config {
            porta,
            banco,
            demo,
            hoje,
            cookie_seguro: var("CC_COOKIE_SEGURO").is_some_and(|v| ligado(&v)),
            origem_web: var("CC_ORIGEM_WEB").unwrap_or_else(|| "http://localhost:3104".into()),
        })
    }

    /// Configuração dos testes: SQLite descartável e relógio controlado por fora.
    pub fn de_teste(banco: String) -> Config {
        Config {
            porta: 0,
            banco,
            demo: true,
            hoje: None,
            cookie_seguro: false,
            origem_web: "http://localhost:3104".into(),
        }
    }
}

/// Meio-dia de Brasília (15h UTC) do dia informado.
pub fn meio_dia(dia: &str) -> Result<DateTime<Utc>, String> {
    let d = NaiveDate::parse_from_str(dia, "%Y-%m-%d")
        .map_err(|_| format!("data inválida: {dia} (use AAAA-MM-DD)"))?;
    Ok(d.and_hms_opt(15, 0, 0).expect("hora fixa").and_utc())
}
