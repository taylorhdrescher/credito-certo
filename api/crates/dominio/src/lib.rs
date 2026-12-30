//! # Domínio do Crédito Certo
//!
//! Tudo aqui é **puro**: recebe dados, devolve dados. Nada de banco, rede,
//! arquivo ou relógio do sistema (a hora chega de fora, pelo [`relogio`]).
//! Por isso cada regra tem teste rápido e determinístico.
//!
//! Mapa dos módulos, na ordem em que uma nota passa por eles:
//!
//! 1. [`documento`]: CNPJ (inclusive o alfanumérico de 2026) e chave de acesso.
//! 2. [`nota`]: o modelo da NF-e já lida do XML.
//! 3. [`tabela`]: alíquotas de CBS e IBS com data de vigência.
//! 4. [`verificacao`]: procura o que vai travar o crédito (os "achados").
//! 5. [`credito`]: calcula, item por item, o que é crédito, o que travou e o
//!    que não dá direito.
//! 6. [`caso`] e [`carta`]: o caso de pendência com o fornecedor (aberta, cobrada,
//!    resolvida ou descartada).
//! 7. [`fornecedor`] e [`comparador`]: quem é mais barato de verdade.
//! 8. [`simulador`]: o lado de quem vende (Simples puro ou híbrido?).
//!
//! E os de apoio: [`dinheiro`], [`papel`] (quem pode o quê),
//! [`tentativas`] (limite de login) e [`relogio`].

pub mod carta;
pub mod caso;
pub mod comparador;
pub mod credito;
pub mod dinheiro;
pub mod documento;
pub mod fornecedor;
pub mod nota;
pub mod papel;
pub mod relogio;
pub mod simulador;
pub mod tabela;
pub mod tentativas;
pub mod verificacao;
