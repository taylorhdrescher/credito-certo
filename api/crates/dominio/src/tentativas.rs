//! Limite de tentativas de login (contra quem tenta adivinhar senha).
//!
//! Janela deslizante: no máximo `maximo` erros por `janela` para a mesma chave
//! (o e-mail digitado). O relógio vem de fora, então o teste não precisa esperar.

use std::collections::HashMap;

use chrono::{DateTime, Duration, Utc};

pub struct LimiteTentativas {
    maximo: usize,
    janela: Duration,
    erros: HashMap<String, Vec<DateTime<Utc>>>,
}

impl LimiteTentativas {
    pub fn novo(maximo: usize, janela: Duration) -> LimiteTentativas {
        LimiteTentativas {
            maximo,
            janela,
            erros: HashMap::new(),
        }
    }

    fn limpar(&mut self, chave: &str, agora: DateTime<Utc>) {
        let janela = self.janela;
        if let Some(lista) = self.erros.get_mut(chave) {
            lista.retain(|t| agora - *t < janela);
            if lista.is_empty() {
                self.erros.remove(chave);
            }
        }
    }

    /// `Some(segundos)` se está bloqueado, com quanto falta para liberar.
    pub fn bloqueado(&mut self, chave: &str, agora: DateTime<Utc>) -> Option<i64> {
        self.limpar(chave, agora);
        let lista = self.erros.get(chave)?;
        if lista.len() < self.maximo {
            return None;
        }
        let mais_antigo = *lista.first()?;
        Some((mais_antigo + self.janela - agora).num_seconds().max(1))
    }

    pub fn registrar_erro(&mut self, chave: &str, agora: DateTime<Utc>) {
        self.limpar(chave, agora);
        self.erros.entry(chave.to_string()).or_default().push(agora);
    }

    pub fn registrar_acerto(&mut self, chave: &str) {
        self.erros.remove(chave);
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn bloqueia_depois_de_cinco_erros_e_libera_com_o_tempo() {
        let t0 = DateTime::parse_from_rfc3339("2027-04-06T12:00:00Z")
            .expect("data")
            .with_timezone(&Utc);
        let mut l = LimiteTentativas::novo(5, Duration::minutes(15));
        for i in 0..5 {
            assert_eq!(l.bloqueado("a@x.example", t0), None);
            l.registrar_erro("a@x.example", t0 + Duration::seconds(i));
        }
        assert_eq!(
            l.bloqueado("a@x.example", t0 + Duration::minutes(1)),
            Some(14 * 60)
        );
        assert_eq!(
            l.bloqueado("outra@x.example", t0),
            None,
            "cada e-mail tem a sua conta"
        );
        assert_eq!(
            l.bloqueado(
                "a@x.example",
                t0 + Duration::minutes(15) + Duration::seconds(1)
            ),
            None
        );
    }

    #[test]
    fn acerto_zera_a_conta() {
        let t0 = DateTime::parse_from_rfc3339("2027-04-06T12:00:00Z")
            .expect("data")
            .with_timezone(&Utc);
        let mut l = LimiteTentativas::novo(2, Duration::minutes(15));
        l.registrar_erro("a", t0);
        l.registrar_acerto("a");
        l.registrar_erro("a", t0);
        assert_eq!(l.bloqueado("a", t0), None);
    }
}
