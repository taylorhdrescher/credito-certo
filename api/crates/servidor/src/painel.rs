//! O painel do mês: quanto virou crédito, quanto travou e o que fazer primeiro.

use std::collections::{BTreeMap, HashMap};

use axum::Json;
use axum::extract::{Query, State};
use dominio::caso::Estado as EstadoCaso;
use dominio::comparador::comparar;
use dominio::dinheiro::{Dinheiro, Percentual};
use dominio::fornecedor::{Analisada, resumir};
use dominio::papel::Acao;
use serde::{Deserialize, Serialize};

use crate::analise::{NotaCarregada, carregar};
use crate::casos;
use crate::plataforma::sessao::Usuario;
use crate::plataforma::{Estado, Resultado};

#[derive(Deserialize)]
pub struct Filtro {
    mes: Option<String>,
}

#[derive(Serialize, Default, Clone)]
pub struct Totais {
    pub compras: Dinheiro,
    pub apropriavel: Dinheiro,
    /// Travado em pendências ainda abertas.
    pub travado: Dinheiro,
    /// Travado em pendências que a empresa descartou.
    pub perdido: Dinheiro,
    pub sem_direito: Dinheiro,
    pub notas: u32,
    pub notas_travadas: u32,
    /// Crédito apropriável sobre as compras.
    pub taxa_credito: Percentual,
}

#[derive(Serialize)]
pub struct Ponto {
    mes: String,
    #[serde(flatten)]
    totais: Totais,
}

#[derive(Serialize, Default)]
pub struct Pendencias {
    abertas: u32,
    cobradas: u32,
    atrasadas: u32,
    resolvidas: u32,
    descartadas: u32,
    em_risco: Dinheiro,
    recuperado: Dinheiro,
    perdido: Dinheiro,
}

#[derive(Serialize)]
pub struct NaFila {
    caso_id: String,
    nota_id: String,
    fornecedor: String,
    numero: u64,
    em_risco: Dinheiro,
    estado: EstadoCaso,
    atrasado: bool,
    dias_aberto: i64,
    problema: &'static str,
}

#[derive(Serialize)]
pub struct Destaque {
    descricao: String,
    unidade: String,
    etiqueta: String,
    de_verdade: String,
    diferenca_unitaria: rust_decimal::Decimal,
    economia_possivel: Dinheiro,
}

#[derive(Serialize)]
pub struct FornecedorProblema {
    nome: String,
    travado: Dinheiro,
    notas_com_trava: u32,
    notas: u32,
}

#[derive(Serialize)]
pub struct Painel {
    mes: String,
    meses: Vec<String>,
    totais: Totais,
    serie: Vec<Ponto>,
    pendencias: Pendencias,
    fila: Vec<NaFila>,
    destaque: Option<Destaque>,
    economia_total: Dinheiro,
    fornecedores_problema: Vec<FornecedorProblema>,
}

fn somar(totais: &mut Totais, n: &NotaCarregada, descartada: bool) {
    totais.notas += 1;
    if n.credito.tem_trava() && n.substituida_por.is_none() {
        totais.notas_travadas += 1;
    }
    if n.analisada().conta_como_compra() {
        totais.compras += n.nota.totais.valor_nota;
    }
    totais.apropriavel += n.credito.apropriavel;
    if descartada {
        totais.perdido += n.credito.travado;
    } else {
        totais.travado += n.credito.travado;
    }
    totais.sem_direito += n.credito.sem_direito;
}

pub async fn painel(
    State(estado): State<Estado>,
    u: Usuario,
    Query(f): Query<Filtro>,
) -> Resultado<Json<Painel>> {
    u.exigir(Acao::VerNotas)?;
    let notas = carregar(&estado, &u.empresa_id, &u.empresa_cnpj, None).await?;
    let lista_casos = casos::da_empresa(&estado, &u.empresa_id).await?;
    let estado_da_nota: HashMap<&str, EstadoCaso> = lista_casos
        .iter()
        .map(|c| (c.nota_id.as_str(), c.caso.estado))
        .collect();
    let agora = estado.relogio.agora();

    // Série mensal e totais do mês escolhido.
    let mut por_mes: BTreeMap<String, Totais> = BTreeMap::new();
    for n in &notas {
        let descartada = estado_da_nota.get(n.id.as_str()) == Some(&EstadoCaso::Descartada);
        somar(
            por_mes.entry(n.nota.competencia()).or_default(),
            n,
            descartada,
        );
    }
    for t in por_mes.values_mut() {
        t.taxa_credito = t.apropriavel.percentual_de(t.compras);
    }
    let meses: Vec<String> = por_mes.keys().cloned().collect();
    let mes_atual = agora.format("%Y-%m").to_string();
    let mes = f
        .mes
        .filter(|m| por_mes.contains_key(m))
        .or_else(|| meses.iter().rev().find(|m| **m <= mes_atual).cloned())
        .or_else(|| meses.last().cloned())
        .unwrap_or(mes_atual);
    let totais = por_mes.get(&mes).cloned().unwrap_or_default();

    // Pendências (de todos os meses: pendência não some porque o mês virou).
    let por_id: HashMap<&str, &NotaCarregada> = notas.iter().map(|n| (n.id.as_str(), n)).collect();
    let mut pend = Pendencias::default();
    let mut fila = Vec::new();
    for c in &lista_casos {
        let Some(n) = por_id.get(c.nota_id.as_str()) else {
            continue;
        };
        match c.caso.estado {
            EstadoCaso::Aberta => pend.abertas += 1,
            EstadoCaso::Cobrada => pend.cobradas += 1,
            EstadoCaso::Resolvida => pend.resolvidas += 1,
            EstadoCaso::Descartada => pend.descartadas += 1,
        }
        match c.caso.estado {
            EstadoCaso::Aberta | EstadoCaso::Cobrada => {
                pend.em_risco += n.credito.travado;
                if c.caso.atrasado(agora) {
                    pend.atrasadas += 1;
                }
                fila.push(NaFila {
                    caso_id: c.id.clone(),
                    nota_id: c.nota_id.clone(),
                    fornecedor: n.nota.emitente.nome.clone(),
                    numero: n.nota.numero,
                    em_risco: n.credito.travado,
                    estado: c.caso.estado,
                    atrasado: c.caso.atrasado(agora),
                    dias_aberto: c.caso.dias_aberto(agora),
                    problema: n
                        .credito
                        .achados
                        .iter()
                        .find(|a| a.trava())
                        .map(|a| a.codigo.titulo())
                        .unwrap_or(""),
                });
            }
            EstadoCaso::Resolvida => {
                if let Some(s) = c.substituta_id.as_deref().and_then(|s| por_id.get(s)) {
                    pend.recuperado += s.credito.apropriavel;
                }
            }
            EstadoCaso::Descartada => pend.perdido += n.credito.travado,
        }
    }
    // Atrasados primeiro, depois o que vale mais.
    fila.sort_by(|a, b| {
        b.atrasado
            .cmp(&a.atrasado)
            .then_with(|| b.em_risco.cmp(&a.em_risco))
    });
    fila.truncate(5);

    let analisadas: Vec<Analisada> = notas.iter().map(NotaCarregada::analisada).collect();
    let insumos = comparar(&analisadas);
    let economia_total = insumos.iter().map(|i| i.economia_possivel).sum();
    let destaque = insumos.iter().find(|i| i.inverte).map(|i| {
        let verdade = &i.ofertas[0];
        let etiqueta = i
            .ofertas
            .iter()
            .find(|o| o.fornecedor_raiz == i.mais_barato_na_etiqueta)
            .unwrap_or(verdade);
        Destaque {
            descricao: i.descricao.clone(),
            unidade: i.unidade.clone(),
            etiqueta: etiqueta.fornecedor_nome.clone(),
            de_verdade: verdade.fornecedor_nome.clone(),
            diferenca_unitaria: etiqueta.custo_efetivo - verdade.custo_efetivo,
            economia_possivel: i.economia_possivel,
        }
    });

    let mut fornecedores_problema: Vec<FornecedorProblema> = resumir(&analisadas)
        .into_iter()
        .filter(|f| f.notas_com_trava > 0)
        .map(|f| FornecedorProblema {
            nome: f.nome,
            travado: f.travado,
            notas_com_trava: f.notas_com_trava,
            notas: f.notas,
        })
        .collect();
    fornecedores_problema.sort_by(|a, b| {
        b.notas_com_trava
            .cmp(&a.notas_com_trava)
            .then_with(|| b.travado.cmp(&a.travado))
    });
    fornecedores_problema.truncate(3);

    Ok(Json(Painel {
        serie: por_mes
            .into_iter()
            .map(|(mes, totais)| Ponto { mes, totais })
            .collect(),
        mes,
        meses,
        totais,
        pendencias: pend,
        fila,
        destaque,
        economia_total,
        fornecedores_problema,
    }))
}
