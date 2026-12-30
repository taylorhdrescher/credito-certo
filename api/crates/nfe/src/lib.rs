//! # NF-e: do XML para o domínio e de volta
//!
//! - [`ler`] transforma o XML (o `nfeProc` que o fornecedor manda, ou só a
//!   `NFe`) num [`dominio::nota::NotaFiscal`].
//! - [`escrever`] faz o caminho contrário. A demonstração usa para gerar as
//!   notas fictícias, que depois passam pelo mesmo [`ler`] de qualquer arquivo
//!   enviado: a demo exercita o caminho de verdade.
//!
//! Segurança: o XML vem de fora, então é tratado como hostil. Ver [`xml`].

mod escrever;
mod ler;
mod xml;

pub use escrever::escrever;
pub use ler::{ErroLeitura, ler};
