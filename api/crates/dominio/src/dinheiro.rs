//! Dinheiro e percentual.
//!
//! Regra de ouro: **dinheiro nunca é `f64`**. `0.1 + 0.2` em ponto flutuante dá
//! `0.30000000000000004`; num imposto isso vira centavo sumindo. Aqui tudo é
//! `Decimal` (base 10, exato) e o arredondamento é um só, em um lugar só:
//! duas casas, metade para longe do zero (0,005 vira 0,01), como a nota fiscal faz.

use std::fmt;
use std::iter::Sum;
use std::ops::{Add, AddAssign, Neg, Sub, SubAssign};

use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};

/// Arredonda para centavos.
pub fn para_centavos(v: Decimal) -> Decimal {
    v.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
}

/// Um valor em reais, sempre com duas casas.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Dinheiro(Decimal);

impl Dinheiro {
    pub const ZERO: Dinheiro = Dinheiro(Decimal::ZERO);

    /// Cria arredondando para centavos.
    pub fn new(v: Decimal) -> Self {
        Dinheiro(para_centavos(v))
    }

    pub fn valor(self) -> Decimal {
        self.0
    }

    pub fn eh_zero(self) -> bool {
        self.0.is_zero()
    }

    /// Diferença absoluta entre dois valores (para tolerâncias).
    pub fn distancia(self, outro: Dinheiro) -> Dinheiro {
        Dinheiro((self.0 - outro.0).abs())
    }

    /// Aplica um percentual: `base × p / 100`, arredondado.
    pub fn aplicar(self, p: Percentual) -> Dinheiro {
        Dinheiro::new(self.0 * p.0 / Decimal::ONE_HUNDRED)
    }

    /// Quanto este valor representa de `total`, em percentual (0 se total é zero).
    pub fn percentual_de(self, total: Dinheiro) -> Percentual {
        if total.0.is_zero() {
            return Percentual::ZERO;
        }
        Percentual::new(self.0 * Decimal::ONE_HUNDRED / total.0)
    }

    /// Formato brasileiro: `R$ 1.234,56`.
    pub fn brl(self) -> String {
        let negativo = self.0.is_sign_negative() && !self.0.is_zero();
        let texto = format!("{:.2}", self.0.abs());
        let (inteiro, centavos) = texto.split_once('.').unwrap_or((&texto, "00"));
        let mut agrupado = String::new();
        for (i, c) in inteiro.chars().enumerate() {
            if i > 0 && (inteiro.len() - i) % 3 == 0 {
                agrupado.push('.');
            }
            agrupado.push(c);
        }
        format!(
            "{}R$ {agrupado},{centavos}",
            if negativo { "-" } else { "" }
        )
    }
}

impl fmt::Display for Dinheiro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.brl())
    }
}

impl Add for Dinheiro {
    type Output = Dinheiro;
    fn add(self, o: Dinheiro) -> Dinheiro {
        Dinheiro(self.0 + o.0)
    }
}

impl Sub for Dinheiro {
    type Output = Dinheiro;
    fn sub(self, o: Dinheiro) -> Dinheiro {
        Dinheiro(self.0 - o.0)
    }
}

impl Neg for Dinheiro {
    type Output = Dinheiro;
    fn neg(self) -> Dinheiro {
        Dinheiro(-self.0)
    }
}

impl AddAssign for Dinheiro {
    fn add_assign(&mut self, o: Dinheiro) {
        self.0 += o.0;
    }
}

impl SubAssign for Dinheiro {
    fn sub_assign(&mut self, o: Dinheiro) {
        self.0 -= o.0;
    }
}

impl Sum for Dinheiro {
    fn sum<I: Iterator<Item = Dinheiro>>(iter: I) -> Dinheiro {
        iter.fold(Dinheiro::ZERO, Add::add)
    }
}

impl<'a> Sum<&'a Dinheiro> for Dinheiro {
    fn sum<I: Iterator<Item = &'a Dinheiro>>(iter: I) -> Dinheiro {
        iter.copied().sum()
    }
}

/// Um percentual como aparece na nota: `10.4` quer dizer 10,4%.
/// Guardado com até 4 casas (a NF-e usa 4 casas nas alíquotas).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Percentual(Decimal);

impl Percentual {
    pub const ZERO: Percentual = Percentual(Decimal::ZERO);
    pub const CEM: Percentual = Percentual(Decimal::ONE_HUNDRED);

    pub fn new(v: Decimal) -> Self {
        Percentual(
            v.round_dp_with_strategy(4, RoundingStrategy::MidpointAwayFromZero)
                .normalize(),
        )
    }

    pub fn valor(self) -> Decimal {
        self.0
    }

    /// Alíquota depois de uma redução: `10,4%` com redução de `60%` vira `4,16%`.
    pub fn reduzida(self, reducao: Percentual) -> Percentual {
        Percentual::new(self.0 * (Decimal::ONE_HUNDRED - reducao.0) / Decimal::ONE_HUNDRED)
    }

    /// Fração de um percentual: `7,3%` de `15,5%` = `1,1315%`.
    pub fn fracao(self, parte: Percentual) -> Percentual {
        Percentual::new(self.0 * parte.0 / Decimal::ONE_HUNDRED)
    }

    /// Formato brasileiro sem zeros sobrando: `10,4%`.
    pub fn br(self) -> String {
        format!("{}%", self.0.normalize().to_string().replace('.', ","))
    }
}

impl Add for Percentual {
    type Output = Percentual;
    fn add(self, o: Percentual) -> Percentual {
        Percentual::new(self.0 + o.0)
    }
}

impl fmt::Display for Percentual {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.br())
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn decimal_nao_perde_centavo_como_float() {
        let soma: Dinheiro = [dec!(0.1), dec!(0.2)].into_iter().map(Dinheiro::new).sum();
        assert_eq!(soma, Dinheiro::new(dec!(0.3)));
    }

    #[test]
    fn arredonda_meio_centavo_para_cima() {
        assert_eq!(Dinheiro::new(dec!(1.005)).valor(), dec!(1.01));
        assert_eq!(Dinheiro::new(dec!(1.004)).valor(), dec!(1.00));
        assert_eq!(Dinheiro::new(dec!(-1.005)).valor(), dec!(-1.01));
    }

    #[test]
    fn aplica_aliquota_arredondando_no_item() {
        // 98,00 × 10,4% = 10,192 -> 10,19
        assert_eq!(
            Dinheiro::new(dec!(98))
                .aplicar(Percentual::new(dec!(10.4)))
                .valor(),
            dec!(10.19)
        );
    }

    #[test]
    fn reducao_de_aliquota() {
        assert_eq!(
            Percentual::new(dec!(10.4))
                .reduzida(Percentual::new(dec!(60)))
                .valor(),
            dec!(4.16)
        );
        assert_eq!(
            Percentual::new(dec!(10.4)).reduzida(Percentual::CEM),
            Percentual::ZERO
        );
    }

    #[test]
    fn formata_em_reais() {
        assert_eq!(Dinheiro::new(dec!(1234567.891)).brl(), "R$ 1.234.567,89");
        assert_eq!(Dinheiro::new(dec!(5)).brl(), "R$ 5,00");
        assert_eq!(Dinheiro::new(dec!(-980.5)).brl(), "-R$ 980,50");
        assert_eq!(Percentual::new(dec!(10.4000)).br(), "10,4%");
    }

    #[test]
    fn percentual_de_total_zero_e_zero() {
        assert_eq!(
            Dinheiro::new(dec!(10)).percentual_de(Dinheiro::ZERO),
            Percentual::ZERO
        );
        assert_eq!(
            Dinheiro::new(dec!(25))
                .percentual_de(Dinheiro::new(dec!(200)))
                .valor(),
            dec!(12.5)
        );
    }
}
