//! Pendências: o caso de cada nota com trava, da abertura até resolver.
//!
//! As regras de transição estão em [`dominio::caso`]; aqui só carrega,
//! chama o domínio e grava.

use std::collections::HashMap;

use axum::Json;
use axum::extract::{Path, State};
use dominio::carta::carta;
use dominio::caso::{Caso, ErroCaso, Estado as EstadoCaso};
use dominio::dinheiro::Dinheiro;
use dominio::papel::Acao;
use serde::{Deserialize, Serialize};
use sqlx::any::AnyRow;
use sqlx::{Any, Executor, Row};

use crate::analise::{AchadoTela, NotaCarregada, achados_tela, carregar};
use crate::plataforma::banco::{instante, ler_instante, novo_id};
use crate::plataforma::sessao::Usuario;
use crate::plataforma::{ApiErro, Estado, Resultado, registrar_evento};

pub struct LinhaCaso {
    pub id: String,
    pub nota_id: String,
    pub caso: Caso,
    pub substituta_id: Option<String>,
}

const COLUNAS: &str = "id, nota_id, estado, aberto_em, cobrancas, ultima_cobranca, encerrado_em, motivo_descarte, substituta_id";

fn de_linha(l: &AnyRow) -> Result<LinhaCaso, ApiErro> {
    let estado: String = l.try_get("estado")?;
    let opcional = |coluna: &str| -> Result<Option<String>, ApiErro> {
        Ok(l.try_get::<Option<String>, _>(coluna)?)
    };
    let aberto: String = l.try_get("aberto_em")?;
    let cobrancas: i64 = l.try_get("cobrancas")?;
    Ok(LinhaCaso {
        id: l.try_get("id")?,
        nota_id: l.try_get("nota_id")?,
        caso: Caso {
            estado: EstadoCaso::parse(&estado)
                .ok_or_else(|| ApiErro::Interno(format!("estado de caso: {estado}")))?,
            aberto_em: ler_instante(&aberto),
            cobrancas: cobrancas as u32,
            ultima_cobranca: opcional("ultima_cobranca")?.as_deref().map(ler_instante),
            encerrado_em: opcional("encerrado_em")?.as_deref().map(ler_instante),
            motivo_descarte: opcional("motivo_descarte")?,
            substituta: None,
        },
        substituta_id: opcional("substituta_id")?,
    })
}

pub async fn inserir<'e, E: Executor<'e, Database = Any>>(
    executor: E,
    empresa_id: &str,
    nota_id: &str,
    caso: &Caso,
) -> Result<String, ApiErro> {
    let id = novo_id();
    sqlx::query(
        "INSERT INTO casos (id, empresa_id, nota_id, estado, aberto_em, cobrancas, ultima_cobranca, encerrado_em, motivo_descarte, substituta_id) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(&id)
    .bind(empresa_id)
    .bind(nota_id)
    .bind(caso.estado.como_str())
    .bind(instante(caso.aberto_em))
    .bind(i64::from(caso.cobrancas))
    .bind(caso.ultima_cobranca.map(instante))
    .bind(caso.encerrado_em.map(instante))
    .bind(caso.motivo_descarte.clone())
    .bind(None::<String>)
    .execute(executor)
    .await?;
    Ok(id)
}

pub async fn salvar<'e, E: Executor<'e, Database = Any>>(
    executor: E,
    linha: &LinhaCaso,
) -> Result<(), ApiErro> {
    let c = &linha.caso;
    sqlx::query(
        "UPDATE casos SET estado = $1, cobrancas = $2, ultima_cobranca = $3, encerrado_em = $4, motivo_descarte = $5, substituta_id = $6 WHERE id = $7",
    )
    .bind(c.estado.como_str())
    .bind(i64::from(c.cobrancas))
    .bind(c.ultima_cobranca.map(instante))
    .bind(c.encerrado_em.map(instante))
    .bind(c.motivo_descarte.clone())
    .bind(linha.substituta_id.clone())
    .bind(&linha.id)
    .execute(executor)
    .await?;
    Ok(())
}

pub async fn da_empresa(estado: &Estado, empresa_id: &str) -> Result<Vec<LinhaCaso>, ApiErro> {
    let sql = format!("SELECT {COLUNAS} FROM casos WHERE empresa_id = $1 ORDER BY aberto_em DESC");
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(empresa_id)
        .fetch_all(&estado.banco)
        .await?
        .iter()
        .map(de_linha)
        .collect()
}

/// O caso ainda aberto (aberta ou cobrada) de uma nota, se houver.
pub async fn aberto_da_nota<'e, E: Executor<'e, Database = Any>>(
    executor: E,
    nota_id: &str,
) -> Result<Option<LinhaCaso>, ApiErro> {
    let sql = format!(
        "SELECT {COLUNAS} FROM casos WHERE nota_id = $1 AND estado IN ('aberta', 'cobrada')"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(nota_id)
        .fetch_optional(executor)
        .await?
        .as_ref()
        .map(de_linha)
        .transpose()
}

async fn buscar(estado: &Estado, empresa_id: &str, id: &str) -> Result<LinhaCaso, ApiErro> {
    let sql = format!("SELECT {COLUNAS} FROM casos WHERE empresa_id = $1 AND id = $2");
    let linha = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(empresa_id)
        .bind(id)
        .fetch_optional(&estado.banco)
        .await?
        .ok_or(ApiErro::NaoEncontrado("Pendência não encontrada."))?;
    de_linha(&linha)
}

fn erro_de_caso(e: ErroCaso) -> ApiErro {
    match e {
        ErroCaso::MotivoCurto => ApiErro::Invalido(e.to_string()),
        _ => ApiErro::Conflito(e.to_string()),
    }
}

#[derive(Serialize)]
pub struct Fornecedor {
    nome: String,
    cnpj: String,
    regime: &'static str,
}

#[derive(Serialize)]
pub struct CasoResumo {
    id: String,
    nota_id: String,
    estado: EstadoCaso,
    atrasado: bool,
    dias_aberto: i64,
    cobrancas: u32,
    aberto_em: String,
    ultima_cobranca: Option<String>,
    encerrado_em: Option<String>,
    motivo_descarte: Option<String>,
    /// Aberta/cobrada: crédito travado. Descartada: o que se perdeu.
    em_risco: Dinheiro,
    /// Resolvida: o crédito que a nota corrigida trouxe.
    recuperado: Dinheiro,
    fornecedor: Fornecedor,
    numero: u64,
    emitida_em: String,
    problemas: Vec<&'static str>,
    substituta_id: Option<String>,
}

fn resumo(
    estado: &Estado,
    linha: &LinhaCaso,
    notas: &HashMap<&str, &NotaCarregada>,
) -> Option<CasoResumo> {
    let n = notas.get(linha.nota_id.as_str())?;
    let agora = estado.relogio.agora();
    let mut problemas: Vec<&'static str> = Vec::new();
    for a in n.credito.achados.iter().filter(|a| a.trava()) {
        if !problemas.contains(&a.codigo.titulo()) {
            problemas.push(a.codigo.titulo());
        }
    }
    let recuperado = linha
        .substituta_id
        .as_deref()
        .and_then(|s| notas.get(s))
        .map(|s| s.credito.apropriavel)
        .unwrap_or_default();
    Some(CasoResumo {
        id: linha.id.clone(),
        nota_id: linha.nota_id.clone(),
        estado: linha.caso.estado,
        atrasado: linha.caso.atrasado(agora),
        dias_aberto: linha.caso.dias_aberto(agora),
        cobrancas: linha.caso.cobrancas,
        aberto_em: instante(linha.caso.aberto_em),
        ultima_cobranca: linha.caso.ultima_cobranca.map(instante),
        encerrado_em: linha.caso.encerrado_em.map(instante),
        motivo_descarte: linha.caso.motivo_descarte.clone(),
        em_risco: n.credito.travado,
        recuperado,
        fornecedor: Fornecedor {
            nome: n.nota.emitente.nome.clone(),
            cnpj: n.nota.emitente.cnpj.clone(),
            regime: n.nota.regime.nome(),
        },
        numero: n.nota.numero,
        emitida_em: n.nota.emitida_em.to_rfc3339(),
        problemas,
        substituta_id: linha.substituta_id.clone(),
    })
}

pub async fn listar(State(estado): State<Estado>, u: Usuario) -> Resultado<Json<Vec<CasoResumo>>> {
    u.exigir(Acao::VerNotas)?;
    let notas = carregar(&estado, &u.empresa_id, &u.empresa_cnpj, None).await?;
    let por_id: HashMap<&str, &NotaCarregada> = notas.iter().map(|n| (n.id.as_str(), n)).collect();
    let mut lista: Vec<CasoResumo> = da_empresa(&estado, &u.empresa_id)
        .await?
        .iter()
        .filter_map(|l| resumo(&estado, l, &por_id))
        .collect();
    // Primeiro o que está aberto e vale mais.
    lista.sort_by(|a, b| {
        a.estado
            .final_()
            .cmp(&b.estado.final_())
            .then_with(|| b.em_risco.cmp(&a.em_risco))
    });
    Ok(Json(lista))
}

#[derive(Serialize)]
pub struct EventoTela {
    em: String,
    tipo: String,
    detalhe: String,
    quem: Option<String>,
}

pub async fn eventos(
    estado: &Estado,
    empresa_id: &str,
    alvo: &str,
) -> Result<Vec<EventoTela>, ApiErro> {
    let linhas = sqlx::query(
        "SELECT e.em, e.tipo, e.detalhe, u.nome FROM eventos e LEFT JOIN usuarios u ON u.id = e.usuario_id \
         WHERE e.empresa_id = $1 AND e.alvo = $2 ORDER BY e.em, e.id",
    )
    .bind(empresa_id)
    .bind(alvo)
    .fetch_all(&estado.banco)
    .await?;
    linhas
        .iter()
        .map(|l| {
            Ok(EventoTela {
                em: l.try_get("em")?,
                tipo: l.try_get("tipo")?,
                detalhe: l.try_get("detalhe")?,
                quem: l.try_get::<Option<String>, _>("nome")?,
            })
        })
        .collect()
}

#[derive(Serialize)]
pub struct CasoDetalhe {
    #[serde(flatten)]
    resumo: CasoResumo,
    chave: String,
    achados: Vec<AchadoTela>,
    carta: String,
    eventos: Vec<EventoTela>,
    pode_cobrar: bool,
    pode_descartar: bool,
}

async fn detalhe_de(estado: &Estado, u: &Usuario, id: &str) -> Result<CasoDetalhe, ApiErro> {
    let linha = buscar(estado, &u.empresa_id, id).await?;
    let notas = carregar(estado, &u.empresa_id, &u.empresa_cnpj, None).await?;
    let por_id: HashMap<&str, &NotaCarregada> = notas.iter().map(|n| (n.id.as_str(), n)).collect();
    let resumo = resumo(estado, &linha, &por_id).ok_or(ApiErro::NaoEncontrado(
        "A nota desta pendência não existe mais.",
    ))?;
    let nota = por_id[linha.nota_id.as_str()];
    let aberto = !linha.caso.estado.final_();
    Ok(CasoDetalhe {
        chave: nota.nota.chave.clone(),
        achados: achados_tela(&nota.credito.achados),
        carta: carta(
            &nota.nota,
            &nota.credito.achados,
            &u.empresa_nome,
            nota.credito.travado,
        ),
        eventos: eventos(estado, &u.empresa_id, &linha.nota_id).await?,
        pode_cobrar: aberto && u.papel.pode(Acao::CobrarFornecedor),
        pode_descartar: aberto && u.papel.pode(Acao::DescartarPendencia),
        resumo,
    })
}

pub async fn detalhe(
    State(estado): State<Estado>,
    u: Usuario,
    Path(id): Path<String>,
) -> Resultado<Json<CasoDetalhe>> {
    u.exigir(Acao::VerNotas)?;
    Ok(Json(detalhe_de(&estado, &u, &id).await?))
}

/// Ação de cobrar, usada pelo handler e pela demonstração.
pub async fn cobrar_caso(
    estado: &Estado,
    empresa_id: &str,
    usuario_id: &str,
    id: &str,
    agora: chrono::DateTime<chrono::Utc>,
) -> Result<(), ApiErro> {
    let mut linha = buscar(estado, empresa_id, id).await?;
    linha.caso.cobrar(agora).map_err(erro_de_caso)?;
    let mut tx = estado.banco.begin().await?;
    salvar(&mut *tx, &linha).await?;
    let detalhe = format!("Fornecedor cobrado ({}ª vez)", linha.caso.cobrancas);
    registrar_evento(
        &mut *tx,
        empresa_id,
        agora,
        Some(usuario_id),
        "caso_cobrado",
        Some(&linha.nota_id),
        &detalhe,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn descartar_caso(
    estado: &Estado,
    empresa_id: &str,
    usuario_id: &str,
    id: &str,
    motivo: &str,
    agora: chrono::DateTime<chrono::Utc>,
) -> Result<(), ApiErro> {
    let mut linha = buscar(estado, empresa_id, id).await?;
    linha.caso.descartar(agora, motivo).map_err(erro_de_caso)?;
    let mut tx = estado.banco.begin().await?;
    salvar(&mut *tx, &linha).await?;
    let detalhe = format!("Crédito descartado: {}", motivo.trim());
    registrar_evento(
        &mut *tx,
        empresa_id,
        agora,
        Some(usuario_id),
        "caso_descartado",
        Some(&linha.nota_id),
        &detalhe,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn cobrar(
    State(estado): State<Estado>,
    u: Usuario,
    Path(id): Path<String>,
) -> Resultado<Json<CasoDetalhe>> {
    u.exigir(Acao::CobrarFornecedor)?;
    cobrar_caso(&estado, &u.empresa_id, &u.id, &id, estado.relogio.agora()).await?;
    Ok(Json(detalhe_de(&estado, &u, &id).await?))
}

#[derive(Deserialize)]
pub struct Descarte {
    motivo: String,
}

pub async fn descartar(
    State(estado): State<Estado>,
    u: Usuario,
    Path(id): Path<String>,
    Json(d): Json<Descarte>,
) -> Resultado<Json<CasoDetalhe>> {
    u.exigir(Acao::DescartarPendencia)?;
    descartar_caso(
        &estado,
        &u.empresa_id,
        &u.id,
        &id,
        &d.motivo,
        estado.relogio.agora(),
    )
    .await?;
    Ok(Json(detalhe_de(&estado, &u, &id).await?))
}
