//! A empresa de demonstração: **Padaria Trigo Bom Ltda** (fictícia).
//!
//! Tudo aqui é inventado: empresas, pessoas, CNPJs e e-mails. Os CNPJs usam o
//! formato alfanumérico de 2026 com raízes que formam palavras (`TR.IGO.BOM`,
//! `MO.INH.OSA`), para ninguém confundir com empresa de verdade, e os e-mails
//! usam o domínio reservado `.example`, que não existe na internet.
//!
//! As notas são montadas como [`NotaFiscal`], viram XML com [`nfe::escrever`]
//! e entram pelo **mesmo** caminho de importação de um arquivo enviado. A demo
//! vive em 06/04/2027 (relógio deslocado), e cada nota tem um motivo de existir:
//!
//! | Fornecedor             | O que mostra                                                   |
//! |------------------------|----------------------------------------------------------------|
//! | Moinho Serra Azul      | regime normal, crédito cheio; nota de dez/2026 sem direito     |
//! | Grão Fino (Simples)    | parece mais barato e sai mais caro (comparador)                |
//! | Papel & Cia (híbrido)  | Simples que recolhe por fora e dá crédito cheio                |
//! | Vale Verde             | valor de CBS errado, cobrado e sem resposta (atrasado)         |
//! | Atacadão Bom Preço     | alíquota de teste de 2026: resolvida por nota corrigida; e uma |
//! |                        | nota de março com item sem tributo (a corrigida está nos exemplos) |
//! | Chama Gás              | nota emitida para a filial                                     |
//! | Granja Feliz (MEI)     | ovos com alíquota zero: sem tributo, sem crédito               |
//! | Café Serrano           | XML sem protocolo; item marcado como uso pessoal               |
//! | Higiene Total          | itens sem CBS/IBS; o fornecedor fechou e a dona descartou      |

use std::io::Write;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, Duration, FixedOffset, Utc};
use dominio::dinheiro::{Dinheiro, Percentual};
use dominio::documento::{ChaveAcesso, Cnpj};
use dominio::nota::*;
use rust_decimal::Decimal;
use serde::Serialize;
use sqlx::Row;

use crate::casos;
use crate::contas::hash_senha;
use crate::notas::{Importacao, importar_xml};
use crate::plataforma::banco::{instante, novo_id};
use crate::plataforma::{ApiErro, Estado, Resultado, registrar_evento};

pub const EMPRESA: &str = "Padaria Trigo Bom Ltda";
pub const SENHA: &str = "demo-credito-certo";

pub fn cnpj_empresa() -> Cnpj {
    Cnpj::com_digitos("TRIGOBOM0001").expect("CNPJ fixo válido")
}

const PESSOAS: [(&str, &str, &str); 3] = [
    ("dono", "Rita Albuquerque", "rita@trigobom.example"),
    ("compras", "Caio Menezes", "caio@trigobom.example"),
    (
        "contador",
        "Balanço Contabilidade",
        "contato@balancocontabil.example",
    ),
];

pub fn email_do_papel(papel: &str) -> Option<&'static str> {
    PESSOAS
        .iter()
        .find(|(p, _, _)| *p == papel)
        .map(|(_, _, e)| *e)
}

#[derive(Clone, Copy)]
struct Fornecedor {
    base: &'static str,
    nome: &'static str,
    uf: &'static str,
    regime: Regime,
}

const MOINHO: Fornecedor = Fornecedor {
    base: "MOINHOSA0001",
    nome: "Moinho Serra Azul S.A.",
    uf: "SP",
    regime: Regime::Normal,
};
const GRAO_FINO: Fornecedor = Fornecedor {
    base: "GRAOFINO0001",
    nome: "Distribuidora Grão Fino Ltda",
    uf: "SP",
    regime: Regime::SimplesNacional,
};
const PAPEL: Fornecedor = Fornecedor {
    base: "PAPELCIA0001",
    nome: "Embalagens Papel & Cia Ltda",
    uf: "SP",
    regime: Regime::SimplesNacional,
};
const VALE_VERDE: Fornecedor = Fornecedor {
    base: "VALEVERD0001",
    nome: "Laticínios Vale Verde Ltda",
    uf: "MG",
    regime: Regime::Normal,
};
const ATACADAO: Fornecedor = Fornecedor {
    base: "BOMPRECO0001",
    nome: "Atacadão Bom Preço Ltda",
    uf: "SP",
    regime: Regime::Normal,
};
const CHAMA: Fornecedor = Fornecedor {
    base: "CHAMAGAS0001",
    nome: "Chama Gás Distribuidora Ltda",
    uf: "SP",
    regime: Regime::Normal,
};
const GRANJA: Fornecedor = Fornecedor {
    base: "GRANJAFE0001",
    nome: "Granja Feliz (MEI)",
    uf: "SP",
    regime: Regime::Mei,
};
const CAFE: Fornecedor = Fornecedor {
    base: "CAFESERR0001",
    nome: "Café Serrano Torrefação Ltda",
    uf: "MG",
    regime: Regime::Normal,
};
const HIGIENE: Fornecedor = Fornecedor {
    base: "HIGIENET0001",
    nome: "Higiene Total Ltda",
    uf: "SP",
    regime: Regime::Normal,
};

fn d(texto: &str) -> Decimal {
    texto.parse().expect("número fixo válido")
}

/// Como o item é tributado na nota.
#[derive(Clone, Copy)]
enum Trib {
    /// Regime normal em 2027: CBS 10,4% + IBS 0,05% + 0,05%.
    Cheia,
    /// Simples: destaca só o que recolhe no DAS.
    Simples(&'static str),
    /// CST 200 com redução (100 = alíquota zero, como ovos e leite).
    Reduzida(&'static str),
    /// Sistema do fornecedor parado em 2026: CBS 0,9% numa nota de 2027.
    Teste2026,
    /// Nota de dezembro de 2026 (ano de teste).
    Ano2026,
    /// Sem o grupo IBSCBS.
    SemGrupo,
}

struct ItemDemo {
    descricao: &'static str,
    ncm: &'static str,
    unidade: &'static str,
    quantidade: &'static str,
    preco: &'static str,
    trib: Trib,
}

fn it(
    descricao: &'static str,
    ncm: &'static str,
    unidade: &'static str,
    quantidade: &'static str,
    preco: &'static str,
    trib: Trib,
) -> ItemDemo {
    ItemDemo {
        descricao,
        ncm,
        unidade,
        quantidade,
        preco,
        trib,
    }
}

fn codigo_uf(uf: &str) -> &'static str {
    match uf {
        "MG" => "31",
        _ => "35",
    }
}

fn parcela(base: Dinheiro, aliquota: &str, reducao: Option<&str>) -> Parcela {
    let mut p = Parcela {
        aliquota: Percentual::new(d(aliquota)),
        reducao: reducao.map(|r| Percentual::new(d(r))),
        valor: Dinheiro::ZERO,
    };
    p.valor = base.aplicar(p.aliquota_efetiva());
    p
}

fn tributos(base: Dinheiro, trib: Trib) -> Option<IbsCbs> {
    let grupo = |cst: &str, class: &str, cbs: Parcela, uf: Parcela, mun: Parcela| IbsCbs {
        cst: cst.into(),
        class_trib: class.into(),
        base,
        cbs: Some(cbs),
        ibs_uf: Some(uf),
        ibs_mun: Some(mun),
    };
    match trib {
        Trib::Cheia => Some(grupo(
            "000",
            "000001",
            parcela(base, "10.4", None),
            parcela(base, "0.05", None),
            parcela(base, "0.05", None),
        )),
        Trib::Simples(p) => Some(grupo(
            "000",
            "000001",
            parcela(base, p, None),
            parcela(base, "0.01", None),
            parcela(base, "0.01", None),
        )),
        Trib::Reduzida(r) => Some(grupo(
            "200",
            "200003",
            parcela(base, "10.4", Some(r)),
            parcela(base, "0.05", Some(r)),
            parcela(base, "0.05", Some(r)),
        )),
        Trib::Teste2026 => Some(grupo(
            "000",
            "000001",
            parcela(base, "0.9", None),
            parcela(base, "0.05", None),
            parcela(base, "0.05", None),
        )),
        Trib::Ano2026 => Some(grupo(
            "000",
            "000001",
            parcela(base, "0.9", None),
            parcela(base, "0.1", None),
            parcela(base, "0", None),
        )),
        Trib::SemGrupo => None,
    }
}

/// Monta uma nota de compra da padaria. `ajuste` mexe nos itens antes de
/// fechar os totais (para criar um defeito sem desarrumar o resto).
fn nota(
    f: Fornecedor,
    numero: u64,
    emitida: &str,
    itens: Vec<ItemDemo>,
    ajuste: impl FnOnce(&mut Vec<Item>),
) -> NotaFiscal {
    let emitente = Cnpj::com_digitos(f.base).expect("CNPJ fixo válido");
    let emitida_em = DateTime::parse_from_rfc3339(emitida).expect("data fixa válida");
    let mut lista: Vec<Item> = itens
        .into_iter()
        .enumerate()
        .map(|(i, x)| {
            let quantidade = d(x.quantidade);
            let preco = d(x.preco);
            let valor = Dinheiro::new(quantidade * preco);
            Item {
                numero: i as u32 + 1,
                codigo: format!("{}-{:02}", &f.base[..3], i + 1),
                descricao: x.descricao.into(),
                ncm: x.ncm.into(),
                cfop: if f.uf == "SP" {
                    "5102".into()
                } else {
                    "6102".into()
                },
                unidade: x.unidade.into(),
                quantidade,
                valor_unitario: preco,
                valor_produto: valor,
                desconto: Dinheiro::ZERO,
                frete: Dinheiro::ZERO,
                outros: Dinheiro::ZERO,
                tributos: tributos(valor, x.trib),
            }
        })
        .collect();
    ajuste(&mut lista);

    let valor_produtos: Dinheiro = lista.iter().map(|i| i.valor_produto).sum();
    let valor_nota: Dinheiro = lista.iter().map(Item::valor_operacao).sum();
    let tributados: Vec<&IbsCbs> = lista.iter().filter_map(|i| i.tributos.as_ref()).collect();
    let ibs_cbs = (!tributados.is_empty()).then(|| TotaisIbsCbs {
        base: tributados.iter().map(|t| t.base).sum(),
        ibs: tributados.iter().map(|t| t.valor_ibs()).sum(),
        cbs: tributados.iter().map(|t| t.valor_cbs()).sum(),
    });
    let chave = ChaveAcesso::montar(
        codigo_uf(f.uf),
        &emitida_em.format("%y%m").to_string(),
        &emitente,
        55,
        1,
        numero,
        (numero * 7919 % 100_000_000) as u32,
    );
    NotaFiscal {
        protocolo: Some(Protocolo {
            status: 100,
            motivo: "Autorizado o uso da NF-e".into(),
            numero: format!(
                "1{}{}{:09}",
                codigo_uf(f.uf),
                emitida_em.format("%y"),
                numero
            ),
        }),
        chave,
        modelo: "55".into(),
        serie: 1,
        numero,
        emitida_em,
        emitente: Participante {
            cnpj: emitente.como_str().into(),
            nome: f.nome.into(),
            uf: f.uf.into(),
        },
        regime: f.regime,
        destinatario: Participante {
            cnpj: cnpj_empresa().como_str().into(),
            nome: EMPRESA.into(),
            uf: "SP".into(),
        },
        itens: lista,
        totais: Totais {
            valor_produtos,
            valor_nota,
            ibs_cbs,
        },
        referencias: vec![],
    }
}

fn nada(_: &mut Vec<Item>) {}

fn farinha(qtd: &'static str, preco: &'static str, trib: Trib) -> ItemDemo {
    it(
        "Farinha de trigo tipo 1 - saco 25 kg",
        "11010010",
        "SC",
        qtd,
        preco,
        trib,
    )
}

fn saco_papel(qtd: &'static str, preco: &'static str, trib: Trib) -> ItemDemo {
    it(
        "Saco de papel kraft para pão - milheiro",
        "48193000",
        "MI",
        qtd,
        preco,
        trib,
    )
}

/// A nota de março do Atacadão (com o óleo sem tributo cadastrado).
fn atacadao_marco() -> NotaFiscal {
    nota(
        ATACADAO,
        50997,
        "2027-03-24T10:40:00-03:00",
        vec![
            it(
                "Açúcar refinado - fardo 1 kg",
                "17019900",
                "KG",
                "60",
                "4.45",
                Trib::Cheia,
            ),
            it(
                "Óleo de soja 900 ml",
                "15079011",
                "UN",
                "30",
                "8.10",
                Trib::SemGrupo,
            ),
        ],
        nada,
    )
}

/// A correção que o Atacadão mandaria: mesma compra, óleo tributado, apontando a original.
fn atacadao_marco_corrigida() -> NotaFiscal {
    let original = atacadao_marco();
    let mut n = nota(
        ATACADAO,
        51040,
        "2027-04-02T09:15:00-03:00",
        vec![
            it(
                "Açúcar refinado - fardo 1 kg",
                "17019900",
                "KG",
                "60",
                "4.45",
                Trib::Cheia,
            ),
            it(
                "Óleo de soja 900 ml",
                "15079011",
                "UN",
                "30",
                "8.10",
                Trib::Cheia,
            ),
        ],
        nada,
    );
    n.referencias = vec![original.chave];
    n
}

/// Todas as notas da demo, na ordem em que chegam, com quando foram importadas
/// e (se for o caso) o que acontece depois.
enum Depois {
    Nada,
    /// Cobrar o fornecedor nestes instantes.
    Cobrar(&'static [&'static str]),
    /// Cobrar e depois descartar.
    CobrarEDescartar(&'static [&'static str], &'static str, &'static str),
    /// Marcar o item como uso pessoal.
    UsoPessoal(u32),
}

fn roteiro() -> Vec<(NotaFiscal, Depois)> {
    use Trib::*;
    let mut v = vec![
        // Dezembro de 2026: ano de teste, sem direito a crédito.
        (
            nota(
                MOINHO,
                3311,
                "2026-12-14T08:20:00-03:00",
                vec![farinha("20", "96.00", Ano2026)],
                nada,
            ),
            Depois::Nada,
        ),
        (
            nota(
                ATACADAO,
                50113,
                "2026-12-18T11:05:00-03:00",
                vec![
                    it(
                        "Açúcar refinado - fardo 1 kg",
                        "17019900",
                        "KG",
                        "50",
                        "4.20",
                        Ano2026,
                    ),
                    it(
                        "Óleo de soja 900 ml",
                        "15079011",
                        "UN",
                        "24",
                        "7.80",
                        Ano2026,
                    ),
                ],
                nada,
            ),
            Depois::Nada,
        ),
        // Janeiro de 2027: a CBS começa.
        (
            nota(
                MOINHO,
                3402,
                "2027-01-06T08:10:00-03:00",
                vec![farinha("20", "98.00", Cheia)],
                nada,
            ),
            Depois::Nada,
        ),
        (
            nota(
                CHAMA,
                20310,
                "2027-01-09T07:45:00-03:00",
                vec![it(
                    "Gás GLP - cilindro 45 kg",
                    "27111910",
                    "UN",
                    "2",
                    "420.00",
                    Cheia,
                )],
                nada,
            ),
            Depois::Nada,
        ),
        (
            nota(
                VALE_VERDE,
                8801,
                "2027-01-11T09:30:00-03:00",
                vec![
                    it(
                        "Manteiga sem sal - balde 5 kg",
                        "04051000",
                        "KG",
                        "15",
                        "42.00",
                        Cheia,
                    ),
                    it(
                        "Leite UHT integral 1 L",
                        "04012010",
                        "UN",
                        "120",
                        "4.39",
                        Reduzida("100"),
                    ),
                ],
                nada,
            ),
            Depois::Nada,
        ),
        (
            nota(
                GRANJA,
                45,
                "2027-01-13T06:50:00-03:00",
                vec![it(
                    "Ovos brancos - dúzia",
                    "04072100",
                    "DZ",
                    "30",
                    "9.50",
                    Reduzida("100"),
                )],
                nada,
            ),
            Depois::Nada,
        ),
        (
            nota(
                GRAO_FINO,
                1207,
                "2027-01-15T10:00:00-03:00",
                vec![
                    farinha("10", "93.50", Simples("0.52")),
                    it(
                        "Fermento biológico seco 500 g",
                        "21021090",
                        "PC",
                        "12",
                        "14.90",
                        Simples("0.52"),
                    ),
                    saco_papel("2", "84.00", Simples("0.52")),
                ],
                nada,
            ),
            Depois::Nada,
        ),
        (
            nota(
                PAPEL,
                702,
                "2027-01-20T14:20:00-03:00",
                vec![saco_papel("3", "89.00", Cheia)],
                nada,
            ),
            Depois::Nada,
        ),
        (
            nota(
                ATACADAO,
                50421,
                "2027-01-21T10:30:00-03:00",
                vec![
                    it(
                        "Açúcar refinado - fardo 1 kg",
                        "17019900",
                        "KG",
                        "50",
                        "4.30",
                        Teste2026,
                    ),
                    it(
                        "Óleo de soja 900 ml",
                        "15079011",
                        "UN",
                        "24",
                        "7.90",
                        Teste2026,
                    ),
                ],
                nada,
            ),
            Depois::Cobrar(&["2027-01-25T09:00:00-03:00"]),
        ),
        (
            nota(
                HIGIENE,
                3051,
                "2027-01-28T15:10:00-03:00",
                vec![
                    it(
                        "Detergente neutro 5 L",
                        "34022000",
                        "UN",
                        "6",
                        "18.90",
                        SemGrupo,
                    ),
                    it(
                        "Pano multiuso - pacote",
                        "63071000",
                        "PC",
                        "10",
                        "3.20",
                        SemGrupo,
                    ),
                ],
                nada,
            ),
            Depois::CobrarEDescartar(
                &["2027-02-01T10:00:00-03:00", "2027-02-15T10:00:00-03:00"],
                "2027-03-01T11:30:00-03:00",
                "O fornecedor encerrou as atividades e não emite mais nota. Valor pequeno: assumimos a perda.",
            ),
        ),
    ];

    // A correção do Atacadão chega em fevereiro e resolve a pendência de janeiro.
    let original = &v[8].0;
    let mut corrigida = nota(
        ATACADAO,
        50588,
        "2027-02-02T09:00:00-03:00",
        vec![
            it(
                "Açúcar refinado - fardo 1 kg",
                "17019900",
                "KG",
                "50",
                "4.30",
                Cheia,
            ),
            it("Óleo de soja 900 ml", "15079011", "UN", "24", "7.90", Cheia),
        ],
        nada,
    );
    corrigida.referencias = vec![original.chave.clone()];

    v.extend([
        (corrigida, Depois::Nada),
        // Fevereiro.
        (
            nota(
                MOINHO,
                3488,
                "2027-02-03T08:15:00-03:00",
                vec![farinha("20", "98.00", Cheia)],
                nada,
            ),
            Depois::Nada,
        ),
        (
            nota(
                CAFE,
                1190,
                "2027-02-05T13:00:00-03:00",
                vec![
                    it(
                        "Café torrado em grão - kg",
                        "09012100",
                        "KG",
                        "10",
                        "58.00",
                        Cheia,
                    ),
                    it(
                        "Kit presente café especial",
                        "09012100",
                        "UN",
                        "1",
                        "189.00",
                        Cheia,
                    ),
                ],
                nada,
            ),
            Depois::UsoPessoal(2),
        ),
        (
            nota(
                VALE_VERDE,
                8874,
                "2027-02-08T09:20:00-03:00",
                vec![
                    it(
                        "Manteiga sem sal - balde 5 kg",
                        "04051000",
                        "KG",
                        "15",
                        "42.00",
                        Cheia,
                    ),
                    it(
                        "Leite UHT integral 1 L",
                        "04012010",
                        "UN",
                        "120",
                        "4.39",
                        Reduzida("100"),
                    ),
                ],
                // A CBS da manteiga saiu calculada sobre a base errada.
                |itens: &mut Vec<Item>| {
                    if let Some(cbs) = itens[0].tributos.as_mut().and_then(|t| t.cbs.as_mut()) {
                        cbs.valor = Dinheiro::new(d("41.60"));
                    }
                },
            ),
            Depois::Cobrar(&["2027-03-20T16:00:00-03:00"]),
        ),
        (
            nota(
                CHAMA,
                20577,
                "2027-02-12T07:40:00-03:00",
                vec![it(
                    "Gás GLP - cilindro 45 kg",
                    "27111910",
                    "UN",
                    "2",
                    "420.00",
                    Cheia,
                )],
                nada,
            ),
            Depois::Nada,
        ),
        (
            nota(
                GRANJA,
                61,
                "2027-02-17T06:45:00-03:00",
                vec![it(
                    "Ovos brancos - dúzia",
                    "04072100",
                    "DZ",
                    "30",
                    "9.50",
                    Reduzida("100"),
                )],
                nada,
            ),
            Depois::Nada,
        ),
        (
            nota(
                GRAO_FINO,
                1288,
                "2027-02-19T10:10:00-03:00",
                vec![
                    farinha("10", "93.50", Simples("0.52")),
                    it(
                        "Fermento biológico seco 500 g",
                        "21021090",
                        "PC",
                        "12",
                        "14.90",
                        Simples("0.52"),
                    ),
                ],
                nada,
            ),
            Depois::Nada,
        ),
        (
            nota(
                ATACADAO,
                50702,
                "2027-02-24T10:25:00-03:00",
                vec![
                    it(
                        "Açúcar refinado - fardo 1 kg",
                        "17019900",
                        "KG",
                        "60",
                        "4.30",
                        Cheia,
                    ),
                    it("Óleo de soja 900 ml", "15079011", "UN", "24", "7.90", Cheia),
                ],
                nada,
            ),
            Depois::Nada,
        ),
        // Março.
        (
            nota(
                MOINHO,
                3571,
                "2027-03-03T08:05:00-03:00",
                vec![farinha("25", "99.50", Cheia)],
                nada,
            ),
            Depois::Nada,
        ),
        (
            nota(
                CAFE,
                1244,
                "2027-03-05T13:10:00-03:00",
                vec![it(
                    "Café torrado em grão - kg",
                    "09012100",
                    "KG",
                    "10",
                    "58.00",
                    Cheia,
                )],
                nada,
            ),
            Depois::Nada,
        ),
        (
            nota(
                VALE_VERDE,
                8950,
                "2027-03-08T09:25:00-03:00",
                vec![
                    it(
                        "Manteiga sem sal - balde 5 kg",
                        "04051000",
                        "KG",
                        "15",
                        "43.50",
                        Cheia,
                    ),
                    it(
                        "Leite UHT integral 1 L",
                        "04012010",
                        "UN",
                        "120",
                        "4.49",
                        Reduzida("100"),
                    ),
                ],
                nada,
            ),
            Depois::Nada,
        ),
        (
            nota(
                PAPEL,
                731,
                "2027-03-10T14:00:00-03:00",
                vec![
                    saco_papel("3", "89.00", Cheia),
                    it(
                        "Caixa para bolo 30 x 30 cm",
                        "48192000",
                        "UN",
                        "200",
                        "1.35",
                        Cheia,
                    ),
                ],
                nada,
            ),
            Depois::Nada,
        ),
        (
            nota(
                CHAMA,
                20850,
                "2027-03-12T07:50:00-03:00",
                vec![it(
                    "Gás GLP - cilindro 45 kg",
                    "27111910",
                    "UN",
                    "3",
                    "425.00",
                    Cheia,
                )],
                nada,
            ),
            Depois::Nada,
        ),
        (
            nota(
                GRANJA,
                77,
                "2027-03-16T06:40:00-03:00",
                vec![it(
                    "Ovos brancos - dúzia",
                    "04072100",
                    "DZ",
                    "35",
                    "9.80",
                    Reduzida("100"),
                )],
                nada,
            ),
            Depois::Nada,
        ),
        (
            nota(
                GRAO_FINO,
                1350,
                "2027-03-17T10:05:00-03:00",
                vec![
                    farinha("12", "94.00", Simples("0.52")),
                    saco_papel("2", "84.00", Simples("0.52")),
                ],
                nada,
            ),
            Depois::Nada,
        ),
        (atacadao_marco(), Depois::Nada),
    ]);

    // Defeitos que não são de item: nota para a filial e XML sem protocolo.
    for (n, _) in v.iter_mut() {
        if n.numero == 20850 {
            n.destinatario.cnpj = Cnpj::com_digitos("TRIGOBOM0002")
                .expect("ok")
                .como_str()
                .into();
            n.destinatario.nome = "Padaria Trigo Bom Ltda - Filial Centro".into();
        }
        if n.numero == 1244 {
            n.protocolo = None;
        }
    }
    v
}

fn quando(texto: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(texto)
        .expect("data fixa válida")
        .with_timezone(&Utc)
}

/// Importada no dia seguinte à emissão, às 10h.
fn importada_em(emitida: DateTime<FixedOffset>) -> DateTime<Utc> {
    let dia = emitida.date_naive() + Duration::days(1);
    dia.and_hms_opt(13, 0, 0).expect("hora fixa").and_utc()
}

/// Cria a padaria, as pessoas e as notas, se ainda não existirem.
pub async fn semear(estado: &Estado) -> Result<bool, ApiErro> {
    let cnpj = cnpj_empresa();
    let existe = sqlx::query("SELECT id FROM empresas WHERE cnpj = $1")
        .bind(cnpj.como_str())
        .fetch_optional(&estado.banco)
        .await?;
    if existe.is_some() {
        return Ok(false);
    }
    let criada = quando("2026-12-01T09:00:00-03:00");
    let empresa_id = novo_id();
    let mut tx = estado.banco.begin().await?;
    sqlx::query("INSERT INTO empresas (id, nome, cnpj, criada_em) VALUES ($1, $2, $3, $4)")
        .bind(&empresa_id)
        .bind(EMPRESA)
        .bind(cnpj.como_str())
        .bind(instante(criada))
        .execute(&mut *tx)
        .await?;
    let hash = hash_senha(SENHA)?;
    let mut ids = Vec::new();
    for (papel, nome, email) in PESSOAS {
        let id = novo_id();
        sqlx::query("INSERT INTO usuarios (id, empresa_id, nome, email, senha_hash, papel, criado_em) VALUES ($1, $2, $3, $4, $5, $6, $7)")
            .bind(&id)
            .bind(&empresa_id)
            .bind(nome)
            .bind(email)
            .bind(&hash)
            .bind(papel)
            .bind(instante(criada))
            .execute(&mut *tx)
            .await?;
        ids.push(id);
    }
    tx.commit().await?;
    let (rita, caio) = (&ids[0], &ids[1]);

    for (n, depois) in roteiro() {
        let xml = nfe::escrever(&n);
        let imp = Importacao {
            estado,
            empresa_id: &empresa_id,
            empresa_cnpj: &cnpj,
            usuario_id: caio,
            agora: importada_em(n.emitida_em),
        };
        let arquivo = format!("NFe{}.xml", n.chave);
        let r = importar_xml(&imp, &arquivo, &xml).await?;
        let Some(nota_id) = r.nota_id else { continue };
        let caso_id = sqlx::query("SELECT id FROM casos WHERE nota_id = $1")
            .bind(&nota_id)
            .fetch_optional(&estado.banco)
            .await?
            .map(|l| l.try_get::<String, _>("id"))
            .transpose()?;
        match (depois, caso_id) {
            (Depois::Cobrar(quandos), Some(caso)) => {
                for q in quandos {
                    casos::cobrar_caso(estado, &empresa_id, caio, &caso, quando(q)).await?;
                }
            }
            (Depois::CobrarEDescartar(quandos, em, motivo), Some(caso)) => {
                for q in quandos {
                    casos::cobrar_caso(estado, &empresa_id, caio, &caso, quando(q)).await?;
                }
                casos::descartar_caso(estado, &empresa_id, rita, &caso, motivo, quando(em)).await?;
            }
            (Depois::UsoPessoal(item), _) => {
                sqlx::query("INSERT INTO marcacoes (nota_id, item, categoria) VALUES ($1, $2, $3)")
                    .bind(&nota_id)
                    .bind(i64::from(item))
                    .bind("uso_pessoal")
                    .execute(&estado.banco)
                    .await?;
                let detalhe =
                    format!("Item {item} (Kit presente café especial) marcado como uso pessoal");
                registrar_evento(
                    &estado.banco,
                    &empresa_id,
                    imp.agora + Duration::minutes(5),
                    Some(rita),
                    "item_marcado",
                    Some(&nota_id),
                    &detalhe,
                )
                .await?;
            }
            _ => {}
        }
    }
    Ok(true)
}

/// Arquivos de exemplo para testar a importação na demo.
fn exemplos_xml() -> Vec<(&'static str, &'static str, String)> {
    let boa = nota(
        MOINHO,
        3650,
        "2027-04-05T08:00:00-03:00",
        vec![farinha("20", "99.50", Trib::Cheia)],
        nada,
    );
    let com_erro = nota(
        GRAO_FINO,
        1401,
        "2027-04-02T10:00:00-03:00",
        vec![farinha("10", "94.00", Trib::Simples("12"))],
        nada,
    );
    vec![
        (
            "nota-corrigida-atacadao.xml",
            "A correção que o Atacadão mandou para a nota de março. Importe e veja a pendência fechar sozinha.",
            nfe::escrever(&atacadao_marco_corrigida()),
        ),
        (
            "nota-certa-moinho.xml",
            "Uma compra de abril sem nenhum problema.",
            nfe::escrever(&boa),
        ),
        (
            "nota-com-erro-grao-fino.xml",
            "Fornecedor do Simples destacando 12% de CBS (mais que a alíquota cheia).",
            nfe::escrever(&com_erro),
        ),
    ]
}

/// As três notas num ZIP, como o escritório de contabilidade manda.
fn exemplo_zip() -> Result<Vec<u8>, ApiErro> {
    let mut buffer = std::io::Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut buffer);
        let opcoes = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (nome, _, xml) in exemplos_xml() {
            zip.start_file(format!("abril/{nome}"), opcoes)
                .map_err(|e| ApiErro::Interno(format!("zip: {e}")))?;
            zip.write_all(xml.as_bytes())
                .map_err(|e| ApiErro::Interno(format!("zip: {e}")))?;
        }
        zip.finish()
            .map_err(|e| ApiErro::Interno(format!("zip: {e}")))?;
    }
    Ok(buffer.into_inner())
}

#[derive(Serialize)]
pub struct Exemplo {
    nome: &'static str,
    descricao: &'static str,
}

pub async fn exemplos(State(estado): State<Estado>) -> Resultado<Json<Vec<Exemplo>>> {
    if !estado.config.demo {
        return Ok(Json(vec![]));
    }
    let mut lista: Vec<Exemplo> = exemplos_xml()
        .into_iter()
        .map(|(nome, descricao, _)| Exemplo { nome, descricao })
        .collect();
    lista.push(Exemplo {
        nome: "lote-do-contador.zip",
        descricao: "As três notas acima num ZIP, como o contador manda.",
    });
    Ok(Json(lista))
}

pub async fn exemplo(
    State(estado): State<Estado>,
    Path(nome): Path<String>,
) -> Resultado<Response> {
    if !estado.config.demo {
        return Err(ApiErro::NaoEncontrado(
            "Exemplos só existem na demonstração.",
        ));
    }
    if nome == "lote-do-contador.zip" {
        return Ok((
            [
                (header::CONTENT_TYPE, "application/zip".to_string()),
                (
                    header::CONTENT_DISPOSITION,
                    "attachment; filename=\"lote-do-contador.zip\"".to_string(),
                ),
            ],
            exemplo_zip()?,
        )
            .into_response());
    }
    let (nome, _, xml) = exemplos_xml()
        .into_iter()
        .find(|(n, _, _)| *n == nome)
        .ok_or(ApiErro::NaoEncontrado("Exemplo não encontrado."))?;
    Ok((
        [
            (
                header::CONTENT_TYPE,
                "application/xml; charset=utf-8".to_string(),
            ),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{nome}\""),
            ),
        ],
        xml,
    )
        .into_response())
}

/// Grava os exemplos numa pasta (`credito-certo exemplos <pasta>`).
pub fn gravar_exemplos(pasta: &std::path::Path) -> Result<Vec<String>, String> {
    std::fs::create_dir_all(pasta).map_err(|e| e.to_string())?;
    let mut gravados = Vec::new();
    for (nome, _, xml) in exemplos_xml() {
        let caminho = pasta.join(nome);
        std::fs::write(&caminho, xml).map_err(|e| e.to_string())?;
        gravados.push(caminho.display().to_string());
    }
    let zip = exemplo_zip().map_err(|e| format!("{e:?}"))?;
    let caminho = pasta.join("lote-do-contador.zip");
    std::fs::write(&caminho, zip).map_err(|e| e.to_string())?;
    gravados.push(caminho.display().to_string());
    Ok(gravados)
}
