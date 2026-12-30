//! Carrega as notas da empresa e passa cada uma pelo domínio.
//!
//! O crédito não fica gravado: é recalculado a cada leitura a partir do XML já
//! lido (coluna `dados`) e da tabela de alíquotas. Para uma pequena empresa
//! (centenas de notas por mês) isso é rápido, e garante que nenhum número
//! fica velho depois de uma correção de regra.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use dominio::credito::{Categoria, Contexto, CreditoNota, Situacao, calcular};
use dominio::documento::Cnpj;
use dominio::fornecedor::Analisada;
use dominio::nota::NotaFiscal;
use dominio::verificacao::{Achado, Gravidade};
use serde::Serialize;
use sqlx::Row;

use crate::plataforma::banco::ler_instante;
use crate::plataforma::{ApiErro, Estado};

pub struct NotaCarregada {
    pub id: String,
    pub nota: NotaFiscal,
    pub arquivo: String,
    pub importada_em: DateTime<Utc>,
    pub substituida_por: Option<String>,
    pub credito: CreditoNota,
}

impl NotaCarregada {
    pub fn analisada(&self) -> Analisada<'_> {
        Analisada {
            nota: &self.nota,
            credito: &self.credito,
            substituida: self.substituida_por.is_some(),
        }
    }

    /// Resumo em uma palavra, para filtros e etiquetas.
    pub fn situacao(&self) -> &'static str {
        if self.substituida_por.is_some() {
            "substituida"
        } else if self.credito.tem_trava() {
            "travada"
        } else if self
            .credito
            .itens
            .iter()
            .all(|i| matches!(i.situacao, Situacao::SemDireito(_)))
        {
            "sem_direito"
        } else {
            "ok"
        }
    }
}

/// Carrega as notas da empresa (todas, ou só a de `so_id`), mais recentes primeiro.
pub async fn carregar(
    estado: &Estado,
    empresa_id: &str,
    cnpj: &Cnpj,
    so_id: Option<&str>,
) -> Result<Vec<NotaCarregada>, ApiErro> {
    let mut sql = String::from(
        "SELECT id, dados, arquivo, importada_em, substituida_por FROM notas WHERE empresa_id = $1",
    );
    if so_id.is_some() {
        sql.push_str(" AND id = $2");
    }
    sql.push_str(" ORDER BY emitida_em DESC, numero DESC");
    // O texto só junta pedaços fixos; os valores vão por parâmetro ($1, $2).
    let mut consulta = sqlx::query(sqlx::AssertSqlSafe(sql)).bind(empresa_id);
    if let Some(id) = so_id {
        consulta = consulta.bind(id);
    }
    let linhas = consulta.fetch_all(&estado.banco).await?;

    let mut categorias: HashMap<String, HashMap<u32, Categoria>> = HashMap::new();
    let marcas = sqlx::query(
        "SELECT m.nota_id, m.item, m.categoria FROM marcacoes m JOIN notas n ON n.id = m.nota_id WHERE n.empresa_id = $1",
    )
    .bind(empresa_id)
    .fetch_all(&estado.banco)
    .await?;
    for m in marcas {
        let item: i64 = m.try_get("item")?;
        let categoria: String = m.try_get("categoria")?;
        if let Some(c) = Categoria::parse(&categoria) {
            categorias
                .entry(m.try_get("nota_id")?)
                .or_default()
                .insert(item as u32, c);
        }
    }

    let vazio = HashMap::new();
    let mut notas = Vec::with_capacity(linhas.len());
    for l in linhas {
        let id: String = l.try_get("id")?;
        let dados: String = l.try_get("dados")?;
        let nota: NotaFiscal = serde_json::from_str(&dados)?;
        let substituida_por: Option<String> = l.try_get("substituida_por")?;
        let credito = calcular(
            &nota,
            &Contexto {
                empresa: cnpj,
                tabela: &estado.tabela,
                categorias: categorias.get(&id).unwrap_or(&vazio),
                substituida: substituida_por.is_some(),
            },
        );
        let importada_em: String = l.try_get("importada_em")?;
        notas.push(NotaCarregada {
            arquivo: l.try_get("arquivo")?,
            importada_em: ler_instante(&importada_em),
            id,
            nota,
            substituida_por,
            credito,
        });
    }
    Ok(notas)
}

pub async fn carregar_uma(
    estado: &Estado,
    empresa_id: &str,
    cnpj: &Cnpj,
    id: &str,
) -> Result<NotaCarregada, ApiErro> {
    carregar(estado, empresa_id, cnpj, Some(id))
        .await?
        .into_iter()
        .next()
        .ok_or(ApiErro::NaoEncontrado("Nota não encontrada."))
}

/// Um achado com os textos para a tela.
#[derive(Serialize)]
pub struct AchadoTela {
    pub codigo: dominio::verificacao::Codigo,
    pub gravidade: Gravidade,
    pub item: Option<u32>,
    pub titulo: &'static str,
    pub explicacao: &'static str,
    pub pedido: &'static str,
    pub detalhe: String,
}

pub fn achados_tela(achados: &[Achado]) -> Vec<AchadoTela> {
    let mut lista: Vec<AchadoTela> = achados
        .iter()
        .map(|a| AchadoTela {
            codigo: a.codigo,
            gravidade: a.codigo.gravidade(),
            item: a.item,
            titulo: a.codigo.titulo(),
            explicacao: a.codigo.explicacao(),
            pedido: a.codigo.pedido(),
            detalhe: a.detalhe.clone(),
        })
        .collect();
    // travas primeiro
    lista.sort_by_key(|a| (a.gravidade == Gravidade::Alerta, a.item.unwrap_or(0)));
    lista
}
