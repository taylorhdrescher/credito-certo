//! Verificação: o que nesta nota vai travar o crédito?
//!
//! Cada problema vira um [`Achado`] com um [`Codigo`]. O código sabe três
//! coisas: a gravidade (trava o crédito ou é só um alerta), a explicação em
//! português de gente e **o que pedir ao fornecedor** para consertar.
//! Isso é o coração do produto: a reportagem diz que "nota com erro impede o
//! crédito", mas ninguém diz *qual* erro nem *o que fazer*.

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::dinheiro::{Dinheiro, Percentual};
use crate::documento::{ChaveAcesso, Cnpj};
use crate::nota::{NotaFiscal, Parcela};
use crate::tabela::TabelaAliquotas;

/// Diferença tolerada entre o valor calculado e o destacado (arredondamento).
pub fn tolerancia() -> Dinheiro {
    Dinheiro::new(Decimal::new(1, 2))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gravidade {
    /// Enquanto não corrigir, o crédito não pode ser usado.
    Trava,
    /// Vale olhar, mas não impede o crédito.
    Alerta,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Codigo {
    SemProtocolo,
    NaoAutorizada,
    ChaveInvalida,
    ChaveDivergente,
    CnpjEmitenteInvalido,
    DestinatarioDiferente,
    SemDestaque,
    AliquotaDeTeste,
    AliquotaDivergente,
    ValorDivergente,
    ReducaoSemPercentual,
    TotalDivergente,
    SemTabela,
    CstDesconhecido,
    BaseMaiorQueOperacao,
    NcmInvalido,
}

impl Codigo {
    pub const TODOS: [Codigo; 16] = [
        Codigo::SemProtocolo,
        Codigo::NaoAutorizada,
        Codigo::ChaveInvalida,
        Codigo::ChaveDivergente,
        Codigo::CnpjEmitenteInvalido,
        Codigo::DestinatarioDiferente,
        Codigo::SemDestaque,
        Codigo::AliquotaDeTeste,
        Codigo::AliquotaDivergente,
        Codigo::ValorDivergente,
        Codigo::ReducaoSemPercentual,
        Codigo::TotalDivergente,
        Codigo::SemTabela,
        Codigo::CstDesconhecido,
        Codigo::BaseMaiorQueOperacao,
        Codigo::NcmInvalido,
    ];

    pub fn gravidade(self) -> Gravidade {
        match self {
            Codigo::SemTabela
            | Codigo::CstDesconhecido
            | Codigo::BaseMaiorQueOperacao
            | Codigo::NcmInvalido => Gravidade::Alerta,
            _ => Gravidade::Trava,
        }
    }

    /// Trava a nota inteira (e não só um item).
    pub fn da_nota_inteira(self) -> bool {
        matches!(
            self,
            Codigo::SemProtocolo
                | Codigo::NaoAutorizada
                | Codigo::ChaveInvalida
                | Codigo::ChaveDivergente
                | Codigo::CnpjEmitenteInvalido
                | Codigo::DestinatarioDiferente
                | Codigo::TotalDivergente
        )
    }

    pub fn titulo(self) -> &'static str {
        match self {
            Codigo::SemProtocolo => "XML sem o protocolo de autorização",
            Codigo::NaoAutorizada => "Nota não autorizada pela SEFAZ",
            Codigo::ChaveInvalida => "Chave de acesso inválida",
            Codigo::ChaveDivergente => "A chave de acesso não bate com a nota",
            Codigo::CnpjEmitenteInvalido => "CNPJ do fornecedor inválido",
            Codigo::DestinatarioDiferente => "Nota emitida para outro CNPJ",
            Codigo::SemDestaque => "Item sem CBS/IBS destacados",
            Codigo::AliquotaDeTeste => "Alíquota de teste de 2026 numa nota de 2027",
            Codigo::AliquotaDivergente => "Alíquota diferente da vigente",
            Codigo::ValorDivergente => "Valor do tributo não fecha com a base",
            Codigo::ReducaoSemPercentual => "Redução de alíquota sem o percentual",
            Codigo::TotalDivergente => "Total de CBS/IBS diferente da soma dos itens",
            Codigo::SemTabela => "Data sem alíquota conhecida",
            Codigo::CstDesconhecido => "CST que o Crédito Certo não conhece",
            Codigo::BaseMaiorQueOperacao => "Base de cálculo maior que o valor do item",
            Codigo::NcmInvalido => "NCM inválido",
        }
    }

    pub fn explicacao(self) -> &'static str {
        match self {
            Codigo::SemProtocolo => {
                "O arquivo é só a nota, sem o protocolo da SEFAZ (o XML de distribuição, nfeProc). Sem ele não dá para provar que a nota foi autorizada."
            }
            Codigo::NaoAutorizada => {
                "A SEFAZ não autorizou o uso desta nota (cancelada, denegada ou rejeitada). Nota sem autorização não gera crédito."
            }
            Codigo::ChaveInvalida => {
                "O dígito verificador da chave de 44 posições não confere. O arquivo pode ter sido digitado ou alterado à mão."
            }
            Codigo::ChaveDivergente => {
                "A chave diz um CNPJ, número, série ou mês, e o conteúdo da nota diz outro. Um dos dois foi alterado."
            }
            Codigo::CnpjEmitenteInvalido => "O CNPJ do emitente não passa no dígito verificador.",
            Codigo::DestinatarioDiferente => {
                "O crédito é de quem aparece como destinatário. Se a nota saiu no CNPJ de outra empresa (ou de outra filial), o crédito não é desta."
            }
            Codigo::SemDestaque => {
                "Desde 01/01/2027 o crédito depende do valor de CBS/IBS destacado em cada item. Item sem o grupo IBSCBS não gera crédito, mesmo que o fornecedor pague o tributo."
            }
            Codigo::AliquotaDeTeste => {
                "O sistema do fornecedor ainda está com a alíquota de 2026 (0,9%), que era só teste. O crédito fica errado para menos e a nota precisa ser corrigida."
            }
            Codigo::AliquotaDivergente => {
                "A alíquota informada não é a que vale na data de emissão para este tipo de operação."
            }
            Codigo::ValorDivergente => {
                "Base × alíquota não dá o valor destacado. Pode ser erro de arredondamento grande ou de cadastro do produto."
            }
            Codigo::ReducaoSemPercentual => {
                "O CST 200 diz que a alíquota é reduzida, mas a nota não informa de quanto é a redução."
            }
            Codigo::TotalDivergente => {
                "O total de CBS/IBS da nota não é a soma dos itens. O valor que vale para o crédito fica em dúvida."
            }
            Codigo::SemTabela => {
                "Não há alíquota cadastrada para a data de emissão. O valor da nota foi aceito como veio."
            }
            Codigo::CstDesconhecido => {
                "O código de situação tributária não está entre os que o Crédito Certo confere (000, 200 e 410). O valor foi aceito como veio."
            }
            Codigo::BaseMaiorQueOperacao => {
                "A base de cálculo passou do valor do item. Normalmente é erro de cadastro e faz você pagar crédito a mais para o fornecedor."
            }
            Codigo::NcmInvalido => {
                "O NCM precisa ter 8 dígitos. NCM errado leva a classificação e alíquota erradas."
            }
        }
    }

    /// O texto que vai na mensagem ao fornecedor.
    pub fn pedido(self) -> &'static str {
        match self {
            Codigo::SemProtocolo => {
                "enviar o XML de distribuição (nfeProc), com o protocolo de autorização"
            }
            Codigo::NaoAutorizada => "emitir uma nota nova, autorizada, se a venda aconteceu",
            Codigo::ChaveInvalida | Codigo::ChaveDivergente => {
                "reenviar o XML original, como saiu do sistema emissor"
            }
            Codigo::CnpjEmitenteInvalido => {
                "conferir o CNPJ no cadastro do sistema emissor e reenviar o XML"
            }
            Codigo::DestinatarioDiferente => {
                "cancelar e emitir a nota no CNPJ correto (ou emitir nota de devolução e uma nova)"
            }
            Codigo::SemDestaque => {
                "emitir nota complementar com o grupo IBSCBS preenchido nos itens"
            }
            Codigo::AliquotaDeTeste => {
                "atualizar a alíquota de CBS para a de 2027 e emitir nota de ajuste"
            }
            Codigo::AliquotaDivergente => {
                "conferir CST, classificação tributária e alíquota do produto e emitir nota de ajuste"
            }
            Codigo::ValorDivergente => {
                "recalcular o valor do tributo do item e emitir nota de ajuste"
            }
            Codigo::ReducaoSemPercentual => {
                "informar o percentual de redução (pRedAliq) e emitir nota de ajuste"
            }
            Codigo::TotalDivergente => "corrigir os totais de CBS/IBS e emitir nota de ajuste",
            Codigo::SemTabela | Codigo::CstDesconhecido => "confirmar a tributação aplicada",
            Codigo::BaseMaiorQueOperacao => "conferir a base de cálculo do item",
            Codigo::NcmInvalido => "corrigir o NCM do produto no cadastro",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Achado {
    pub codigo: Codigo,
    /// Número do item, ou `None` quando o problema é da nota inteira.
    pub item: Option<u32>,
    /// O que era esperado e o que veio.
    pub detalhe: String,
}

impl Achado {
    fn nota(codigo: Codigo, detalhe: impl Into<String>) -> Achado {
        Achado {
            codigo,
            item: None,
            detalhe: detalhe.into(),
        }
    }

    fn item(codigo: Codigo, item: u32, detalhe: impl Into<String>) -> Achado {
        Achado {
            codigo,
            item: Some(item),
            detalhe: detalhe.into(),
        }
    }

    pub fn trava(&self) -> bool {
        self.codigo.gravidade() == Gravidade::Trava
    }
}

fn so_alfanumerico(texto: &str) -> String {
    texto
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// Confere a nota de compra da empresa `empresa` usando a `tabela` de alíquotas.
pub fn verificar(nota: &NotaFiscal, empresa: &Cnpj, tabela: &TabelaAliquotas) -> Vec<Achado> {
    let mut achados = Vec::new();

    // 1. A nota existe de verdade?
    match &nota.protocolo {
        None => achados.push(Achado::nota(
            Codigo::SemProtocolo,
            "o arquivo não tem protNFe",
        )),
        Some(p) if !p.autorizada() => achados.push(Achado::nota(
            Codigo::NaoAutorizada,
            format!("situação {}: {}", p.status, p.motivo),
        )),
        Some(_) => {}
    }

    match ChaveAcesso::parse(&nota.chave) {
        Err(e) => achados.push(Achado::nota(Codigo::ChaveInvalida, e.to_string())),
        Ok(chave) => {
            let mut diferencas = Vec::new();
            if chave.cnpj_emitente != so_alfanumerico(&nota.emitente.cnpj) {
                diferencas.push(format!(
                    "CNPJ na chave {}, na nota {}",
                    chave.cnpj_emitente, nota.emitente.cnpj
                ));
            }
            if chave.numero != nota.numero {
                diferencas.push(format!(
                    "número na chave {}, na nota {}",
                    chave.numero, nota.numero
                ));
            }
            if chave.serie != nota.serie {
                diferencas.push(format!(
                    "série na chave {}, na nota {}",
                    chave.serie, nota.serie
                ));
            }
            let aamm = nota.emitida_em.format("%y%m").to_string();
            if chave.aamm != aamm {
                diferencas.push(format!("mês na chave {}, emissão em {}", chave.aamm, aamm));
            }
            if !diferencas.is_empty() {
                achados.push(Achado::nota(Codigo::ChaveDivergente, diferencas.join("; ")));
            }
        }
    }

    if Cnpj::parse(&nota.emitente.cnpj).is_err() {
        achados.push(Achado::nota(
            Codigo::CnpjEmitenteInvalido,
            format!("veio {}", nota.emitente.cnpj),
        ));
    }

    // 2. O crédito é desta empresa?
    let destino = so_alfanumerico(&nota.destinatario.cnpj);
    if destino != empresa.como_str() {
        let detalhe = if destino.len() == 14 && destino[..8] == *empresa.raiz() {
            format!(
                "a nota saiu para outra filial ({destino}); a sua é {}",
                empresa.como_str()
            )
        } else {
            format!(
                "a nota saiu para {destino}; a sua empresa é {}",
                empresa.como_str()
            )
        };
        achados.push(Achado::nota(Codigo::DestinatarioDiferente, detalhe));
    }

    // 3. Os tributos de cada item.
    let vigencia = tabela.vigente_em(nota.data_emissao());
    if vigencia.is_none() {
        achados.push(Achado::nota(
            Codigo::SemTabela,
            format!("emitida em {}", nota.data_emissao().format("%d/%m/%Y")),
        ));
    }
    let exige_destaque = vigencia.is_some_and(|v| v.gera_credito);

    for item in &nota.itens {
        if item.ncm.len() != 8 || !item.ncm.chars().all(|c| c.is_ascii_digit()) {
            achados.push(Achado::item(
                Codigo::NcmInvalido,
                item.numero,
                format!("veio {:?}", item.ncm),
            ));
        }

        let Some(t) = &item.tributos else {
            if exige_destaque {
                achados.push(Achado::item(
                    Codigo::SemDestaque,
                    item.numero,
                    "o item não tem o grupo IBSCBS",
                ));
            }
            continue;
        };

        if !matches!(t.cst.as_str(), "000" | "200" | "410") {
            achados.push(Achado::item(
                Codigo::CstDesconhecido,
                item.numero,
                format!("CST {}", t.cst),
            ));
        }
        if t.cst == "410" {
            continue; // sem tributo: nada a conferir
        }
        if t.cst == "200"
            && t.parcelas()
                .iter()
                .any(|(_, p)| p.is_some_and(|p| p.reducao.is_none()))
        {
            achados.push(Achado::item(
                Codigo::ReducaoSemPercentual,
                item.numero,
                "CST 200 sem gRed/pRedAliq",
            ));
        }
        if t.base > item.valor_operacao() {
            achados.push(Achado::item(
                Codigo::BaseMaiorQueOperacao,
                item.numero,
                format!("base {} para um item de {}", t.base, item.valor_operacao()),
            ));
        }

        let Some(v) = vigencia else { continue };
        let esperadas = [v.cbs, v.ibs_uf, v.ibs_mun];
        for ((nome, parcela), esperada) in t.parcelas().into_iter().zip(esperadas) {
            match parcela {
                None => {
                    if exige_destaque && esperada > Percentual::ZERO {
                        achados.push(Achado::item(
                            Codigo::SemDestaque,
                            item.numero,
                            format!("falta a parcela de {nome}"),
                        ));
                    }
                }
                Some(p) => conferir_parcela(
                    &mut achados,
                    nota,
                    item.numero,
                    nome,
                    p,
                    esperada,
                    t.base,
                    exige_destaque,
                ),
            }
        }
    }

    // 4. Os totais.
    let algum_item_tributado = nota.itens.iter().any(|i| i.tributos.is_some());
    match nota.totais.ibs_cbs {
        Some(tot) => {
            let (cbs, ibs) = (nota.valor_cbs_destacado(), nota.valor_ibs_destacado());
            let mut partes = Vec::new();
            if tot.cbs.distancia(cbs) > tolerancia() {
                partes.push(format!("CBS: total {}, soma dos itens {}", tot.cbs, cbs));
            }
            if tot.ibs.distancia(ibs) > tolerancia() {
                partes.push(format!("IBS: total {}, soma dos itens {}", tot.ibs, ibs));
            }
            if !partes.is_empty() {
                achados.push(Achado::nota(Codigo::TotalDivergente, partes.join("; ")));
            }
        }
        None if algum_item_tributado && exige_destaque => achados.push(Achado::nota(
            Codigo::TotalDivergente,
            "os itens têm CBS/IBS, mas a nota não tem o total IBSCBSTot",
        )),
        None => {}
    }

    achados
}

#[allow(clippy::too_many_arguments)]
fn conferir_parcela(
    achados: &mut Vec<Achado>,
    nota: &NotaFiscal,
    item: u32,
    nome: &str,
    p: Parcela,
    esperada: Percentual,
    base: Dinheiro,
    exige_destaque: bool,
) {
    let teste_2026 = Percentual::new(Decimal::new(9, 1));
    if nota.regime.recolhe_no_das() {
        // Simples e MEI destacam o que recolhem no DAS: menor que a cheia, nunca maior.
        if p.aliquota > esperada {
            achados.push(Achado::item(
                Codigo::AliquotaDivergente,
                item,
                format!(
                    "{nome}: {} é maior que a alíquota cheia ({}) e o fornecedor é do {}",
                    p.aliquota,
                    esperada,
                    nota.regime.nome()
                ),
            ));
        }
    } else if p.aliquota != esperada {
        if exige_destaque && nome == "CBS" && p.aliquota == teste_2026 {
            achados.push(Achado::item(
                Codigo::AliquotaDeTeste,
                item,
                format!("{nome}: veio {}, em 2027 é {}", p.aliquota, esperada),
            ));
        } else {
            achados.push(Achado::item(
                Codigo::AliquotaDivergente,
                item,
                format!("{nome}: veio {}, o esperado é {}", p.aliquota, esperada),
            ));
        }
    }

    let calculado = base.aplicar(p.aliquota_efetiva());
    if calculado.distancia(p.valor) > tolerancia() {
        achados.push(Achado::item(
            Codigo::ValorDivergente,
            item,
            format!(
                "{nome}: {} × {} = {}, mas a nota destaca {}",
                base,
                p.aliquota_efetiva(),
                calculado,
                p.valor
            ),
        ));
    }
}

#[cfg(test)]
pub(crate) mod testes {
    use super::*;
    use crate::nota::*;
    use chrono::DateTime;
    use rust_decimal_macros::dec;

    pub fn empresa() -> Cnpj {
        Cnpj::com_digitos("TRIGOBOM0001").expect("ok")
    }

    pub fn fornecedor() -> Cnpj {
        Cnpj::com_digitos("MOINHOSA0001").expect("ok")
    }

    pub fn parcela(aliquota: Decimal, base: Decimal) -> Parcela {
        Parcela {
            aliquota: Percentual::new(aliquota),
            reducao: None,
            valor: Dinheiro::new(base).aplicar(Percentual::new(aliquota)),
        }
    }

    /// Uma nota certinha de 2027: dois itens, regime normal, tudo fechando.
    pub fn nota_boa() -> NotaFiscal {
        let emit = fornecedor();
        let emitida_em = DateTime::parse_from_rfc3339("2027-02-10T09:30:00-03:00").expect("data");
        let item = |n: u32, valor: Decimal| Item {
            numero: n,
            codigo: format!("P{n}"),
            descricao: format!("Produto {n}"),
            ncm: "11010010".into(),
            cfop: "5102".into(),
            unidade: "SC".into(),
            quantidade: dec!(1),
            valor_unitario: valor,
            valor_produto: Dinheiro::new(valor),
            desconto: Dinheiro::ZERO,
            frete: Dinheiro::ZERO,
            outros: Dinheiro::ZERO,
            tributos: Some(IbsCbs {
                cst: "000".into(),
                class_trib: "000001".into(),
                base: Dinheiro::new(valor),
                cbs: Some(parcela(dec!(10.4), valor)),
                ibs_uf: Some(parcela(dec!(0.05), valor)),
                ibs_mun: Some(parcela(dec!(0.05), valor)),
            }),
        };
        let itens = vec![item(1, dec!(98)), item(2, dec!(250))];
        let mut nota = NotaFiscal {
            chave: ChaveAcesso::montar("35", "2702", &emit, 55, 1, 4821, 1),
            modelo: "55".into(),
            serie: 1,
            numero: 4821,
            emitida_em,
            emitente: Participante {
                cnpj: emit.como_str().into(),
                nome: "Moinho".into(),
                uf: "SP".into(),
            },
            regime: Regime::Normal,
            destinatario: Participante {
                cnpj: empresa().como_str().into(),
                nome: "Padaria".into(),
                uf: "SP".into(),
            },
            itens,
            totais: Totais {
                valor_produtos: Dinheiro::new(dec!(348)),
                valor_nota: Dinheiro::new(dec!(348)),
                ibs_cbs: None,
            },
            referencias: vec![],
            protocolo: Some(Protocolo {
                status: 100,
                motivo: "Autorizado o uso da NF-e".into(),
                numero: "135270000000001".into(),
            }),
        };
        nota.totais.ibs_cbs = Some(TotaisIbsCbs {
            base: Dinheiro::new(dec!(348)),
            ibs: nota.valor_ibs_destacado(),
            cbs: nota.valor_cbs_destacado(),
        });
        nota
    }

    fn codigos(nota: &NotaFiscal) -> Vec<Codigo> {
        verificar(nota, &empresa(), &TabelaAliquotas::padrao())
            .into_iter()
            .map(|a| a.codigo)
            .collect()
    }

    #[test]
    fn nota_certinha_nao_tem_achado() {
        assert_eq!(codigos(&nota_boa()), vec![]);
    }

    #[test]
    fn xml_sem_protocolo_trava() {
        let mut n = nota_boa();
        n.protocolo = None;
        assert_eq!(codigos(&n), vec![Codigo::SemProtocolo]);
    }

    #[test]
    fn nota_cancelada_trava() {
        let mut n = nota_boa();
        n.protocolo = Some(Protocolo {
            status: 101,
            motivo: "Cancelamento homologado".into(),
            numero: "1".into(),
        });
        assert_eq!(codigos(&n), vec![Codigo::NaoAutorizada]);
    }

    #[test]
    fn chave_que_nao_bate_com_o_numero() {
        let mut n = nota_boa();
        n.numero = 4822;
        let achados = verificar(&n, &empresa(), &TabelaAliquotas::padrao());
        assert_eq!(achados[0].codigo, Codigo::ChaveDivergente);
        assert!(
            achados[0]
                .detalhe
                .contains("número na chave 4821, na nota 4822")
        );
    }

    #[test]
    fn nota_de_outra_filial() {
        let mut n = nota_boa();
        n.destinatario.cnpj = Cnpj::com_digitos("TRIGOBOM0002")
            .expect("ok")
            .como_str()
            .into();
        let achados = verificar(&n, &empresa(), &TabelaAliquotas::padrao());
        assert_eq!(achados.len(), 1);
        assert_eq!(achados[0].codigo, Codigo::DestinatarioDiferente);
        assert!(achados[0].detalhe.contains("outra filial"));
    }

    #[test]
    fn item_sem_grupo_ibscbs_em_2027() {
        let mut n = nota_boa();
        n.itens[1].tributos = None;
        let achados = verificar(&n, &empresa(), &TabelaAliquotas::padrao());
        assert!(
            achados
                .iter()
                .any(|a| a.codigo == Codigo::SemDestaque && a.item == Some(2))
        );
        // e o total não bate mais com a soma
        assert!(achados.iter().any(|a| a.codigo == Codigo::TotalDivergente));
    }

    #[test]
    fn item_sem_grupo_em_2026_nao_e_problema() {
        let mut n = nota_boa();
        n.emitida_em = DateTime::parse_from_rfc3339("2026-12-15T10:00:00-03:00").expect("data");
        n.chave = ChaveAcesso::montar("35", "2612", &fornecedor(), 55, 1, 4821, 1);
        for i in &mut n.itens {
            i.tributos = None;
        }
        n.totais.ibs_cbs = None;
        assert_eq!(codigos(&n), vec![]);
    }

    #[test]
    fn aliquota_de_teste_esquecida_no_sistema_do_fornecedor() {
        let mut n = nota_boa();
        if let Some(t) = n.itens[0].tributos.as_mut() {
            t.cbs = Some(parcela(dec!(0.9), dec!(98)));
        }
        n.totais.ibs_cbs.as_mut().expect("tot").cbs = n.valor_cbs_destacado();
        assert_eq!(codigos(&n), vec![Codigo::AliquotaDeTeste]);
    }

    #[test]
    fn valor_que_nao_fecha_com_a_base() {
        let mut n = nota_boa();
        if let Some(cbs) = n.itens[0].tributos.as_mut().and_then(|t| t.cbs.as_mut()) {
            cbs.valor = Dinheiro::new(dec!(9.80));
        }
        n.totais.ibs_cbs.as_mut().expect("tot").cbs = n.valor_cbs_destacado();
        let achados = verificar(&n, &empresa(), &TabelaAliquotas::padrao());
        assert_eq!(achados.len(), 1);
        assert_eq!(achados[0].codigo, Codigo::ValorDivergente);
        assert!(achados[0].detalhe.contains("R$ 10,19"));
    }

    #[test]
    fn um_centavo_de_arredondamento_passa() {
        let mut n = nota_boa();
        if let Some(cbs) = n.itens[0].tributos.as_mut().and_then(|t| t.cbs.as_mut()) {
            cbs.valor = Dinheiro::new(dec!(10.20));
        }
        n.totais.ibs_cbs.as_mut().expect("tot").cbs = n.valor_cbs_destacado();
        assert_eq!(codigos(&n), vec![]);
    }

    #[test]
    fn simples_pode_destacar_menos_mas_nao_mais() {
        let mut n = nota_boa();
        n.regime = Regime::SimplesNacional;
        for i in &mut n.itens {
            let base = i.valor_produto.valor();
            let t = i.tributos.as_mut().expect("trib");
            t.cbs = Some(parcela(dec!(0.62), base));
        }
        n.totais.ibs_cbs.as_mut().expect("tot").cbs = n.valor_cbs_destacado();
        assert_eq!(codigos(&n), vec![]);

        let t = n.itens[0].tributos.as_mut().expect("trib");
        t.cbs = Some(parcela(dec!(12), dec!(98)));
        n.totais.ibs_cbs.as_mut().expect("tot").cbs = n.valor_cbs_destacado();
        assert_eq!(codigos(&n), vec![Codigo::AliquotaDivergente]);
    }

    #[test]
    fn reducao_sem_percentual_e_com_percentual() {
        let mut n = nota_boa();
        let t = n.itens[0].tributos.as_mut().expect("trib");
        t.cst = "200".into();
        let c = codigos(&n);
        assert!(c.contains(&Codigo::ReducaoSemPercentual));

        // Com 60% de redução e o valor certo, passa.
        let mut n = nota_boa();
        let t = n.itens[0].tributos.as_mut().expect("trib");
        t.cst = "200".into();
        for p in [&mut t.cbs, &mut t.ibs_uf, &mut t.ibs_mun]
            .into_iter()
            .flatten()
        {
            p.reducao = Some(Percentual::new(dec!(60)));
            p.valor = Dinheiro::new(dec!(98)).aplicar(p.aliquota_efetiva());
        }
        n.totais.ibs_cbs = Some(TotaisIbsCbs {
            base: Dinheiro::new(dec!(348)),
            ibs: n.valor_ibs_destacado(),
            cbs: n.valor_cbs_destacado(),
        });
        assert_eq!(codigos(&n), vec![]);
    }

    #[test]
    fn alertas_nao_travam() {
        let mut n = nota_boa();
        n.itens[0].ncm = "1101".into();
        let achados = verificar(&n, &empresa(), &TabelaAliquotas::padrao());
        assert_eq!(achados.len(), 1);
        assert!(!achados[0].trava());
    }

    #[test]
    fn todo_codigo_tem_texto() {
        for c in Codigo::TODOS {
            assert!(!c.titulo().is_empty() && !c.explicacao().is_empty() && !c.pedido().is_empty());
        }
    }
}
