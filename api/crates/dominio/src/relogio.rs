//! O relógio entra de fora (injeção de dependência).
//!
//! O domínio nunca chama `Utc::now()` sozinho. Assim um teste diz "agora são
//! 10h" e avança o tempo quando quiser, e a demonstração pode viver em abril
//! de 2027 (as notas de CBS ainda nem existem de verdade hoje).

use std::sync::Mutex;

use chrono::{DateTime, Duration, Utc};

pub trait Relogio: Send + Sync {
    fn agora(&self) -> DateTime<Utc>;
}

/// A hora do computador.
pub struct RelogioDoSistema;

impl Relogio for RelogioDoSistema {
    fn agora(&self) -> DateTime<Utc> {
        Utc::now()
    }
}

/// A hora do computador deslocada: começa no instante escolhido e anda
/// normalmente a partir dele. É o relógio da demonstração.
pub struct RelogioDeslocado {
    deslocamento: Duration,
}

impl RelogioDeslocado {
    pub fn comecando_em(inicio: DateTime<Utc>) -> RelogioDeslocado {
        RelogioDeslocado {
            deslocamento: inicio - Utc::now(),
        }
    }
}

impl Relogio for RelogioDeslocado {
    fn agora(&self) -> DateTime<Utc> {
        Utc::now() + self.deslocamento
    }
}

/// Relógio de teste: parado até alguém mandar andar.
pub struct RelogioManual {
    agora: Mutex<DateTime<Utc>>,
}

impl RelogioManual {
    pub fn em(inicio: DateTime<Utc>) -> RelogioManual {
        RelogioManual {
            agora: Mutex::new(inicio),
        }
    }

    pub fn avancar(&self, quanto: Duration) {
        let mut agora = self.agora.lock().unwrap_or_else(|e| e.into_inner());
        *agora += quanto;
    }
}

impl Relogio for RelogioManual {
    fn agora(&self) -> DateTime<Utc> {
        *self.agora.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn manual_so_anda_quando_mandam() {
        let inicio = DateTime::parse_from_rfc3339("2027-04-06T12:00:00Z")
            .expect("data")
            .with_timezone(&Utc);
        let r = RelogioManual::em(inicio);
        assert_eq!(r.agora(), inicio);
        r.avancar(Duration::hours(3));
        assert_eq!(r.agora(), inicio + Duration::hours(3));
    }

    #[test]
    fn deslocado_comeca_no_dia_escolhido() {
        let inicio = DateTime::parse_from_rfc3339("2027-04-06T12:00:00Z")
            .expect("data")
            .with_timezone(&Utc);
        let r = RelogioDeslocado::comecando_em(inicio);
        let diferenca = (r.agora() - inicio).num_seconds();
        assert!((0..5).contains(&diferenca));
    }
}
