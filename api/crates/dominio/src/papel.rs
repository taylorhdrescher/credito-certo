//! Quem pode o quê. A regra mora aqui, num lugar só, e a API só pergunta.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Papel {
    /// Dono ou sócio: tudo.
    Dono,
    /// Quem compra: importa notas, cobra fornecedor, marca itens.
    Compras,
    /// O escritório de contabilidade: vê e exporta, não mexe.
    Contador,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Acao {
    VerNotas,
    ImportarNotas,
    MarcarItem,
    CobrarFornecedor,
    DescartarPendencia,
    Exportar,
}

impl Papel {
    pub fn parse(texto: &str) -> Option<Papel> {
        match texto {
            "dono" => Some(Papel::Dono),
            "compras" => Some(Papel::Compras),
            "contador" => Some(Papel::Contador),
            _ => None,
        }
    }

    pub fn como_str(self) -> &'static str {
        match self {
            Papel::Dono => "dono",
            Papel::Compras => "compras",
            Papel::Contador => "contador",
        }
    }

    pub fn pode(self, acao: Acao) -> bool {
        match self {
            Papel::Dono => true,
            Papel::Compras => !matches!(acao, Acao::DescartarPendencia),
            Papel::Contador => matches!(acao, Acao::VerNotas | Acao::Exportar),
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_o_dono_assume_a_perda() {
        assert!(Papel::Dono.pode(Acao::DescartarPendencia));
        assert!(!Papel::Compras.pode(Acao::DescartarPendencia));
        assert!(!Papel::Contador.pode(Acao::DescartarPendencia));
    }

    #[test]
    fn contador_ve_e_exporta_mas_nao_mexe() {
        assert!(Papel::Contador.pode(Acao::VerNotas));
        assert!(Papel::Contador.pode(Acao::Exportar));
        for acao in [
            Acao::ImportarNotas,
            Acao::MarcarItem,
            Acao::CobrarFornecedor,
        ] {
            assert!(!Papel::Contador.pode(acao));
            assert!(Papel::Compras.pode(acao));
        }
    }

    #[test]
    fn texto_ida_e_volta() {
        for p in [Papel::Dono, Papel::Compras, Papel::Contador] {
            assert_eq!(Papel::parse(p.como_str()), Some(p));
        }
        assert_eq!(Papel::parse("admin"), None);
    }
}
