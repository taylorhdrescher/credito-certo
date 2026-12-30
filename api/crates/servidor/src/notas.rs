//! Notas: importar (XML solto ou ZIP do contador), listar, ver, marcar itens.
//!
//! A importação é **idempotente**: a mesma chave de acesso duas vezes não vira
//! duas notas (o banco também garante, com `UNIQUE (empresa_id, chave)`).
//! Cada arquivo é importado na sua própria transação: um arquivo ruim no meio
//! de 300 não derruba os outros 299.

use std::collections::HashMap;
use std::io::{Cursor, Read};

use axum::Json;
use axum::extract::{Multipart, Path, Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, Utc};
use dominio::credito::{Categoria, Contexto, CreditoNota, calcular};
use dominio::dinheiro::Dinheiro;
use dominio::documento::Cnpj;
use dominio::fornecedor::raiz;
use dominio::nota::NotaFiscal;
use dominio::papel::Acao;
use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::analise::{AchadoTela, NotaCarregada, achados_tela, carregar, carregar_uma};
use crate::casos;
use crate::plataforma::banco::{instante, novo_id};
use crate::plataforma::sessao::Usuario;
use crate::plataforma::{ApiErro, Estado, Resultado, registrar_evento};

pub const ARQUIVOS_POR_ENVIO: usize = 500;
const TAMANHO_ARQUIVO: u64 = 5 * 1024 * 1024;
const TAMANHO_ZIP_ABERTO: u64 = 60 * 1024 * 1024;

/// Para quem e por quem a nota está sendo importada.
pub struct Importacao<'a> {
    pub estado: &'a Estado,
    pub empresa_id: &'a str,
    pub empresa_cnpj: &'a Cnpj,
    pub usuario_id: &'a str,
    pub agora: DateTime<Utc>,
}

#[derive(Serialize, Debug)]
pub struct ResultadoArquivo {
    pub arquivo: String,
    /// "importada", "duplicada" ou "recusada"
    pub situacao: &'static str,
    pub mensagem: String,
    pub nota_id: Option<String>,
    pub fornecedor: Option<String>,
    pub numero: Option<u64>,
    pub apropriavel: Dinheiro,
    pub travado: Dinheiro,
    pub travas: usize,
    /// A nota corrigiu uma pendência: qual.
    pub resolveu: Option<String>,
    /// A nota aponta para outra, mas não deu para resolver (e por quê).
    pub aviso: Option<String>,
}

impl ResultadoArquivo {
    fn recusada(arquivo: &str, motivo: impl Into<String>) -> ResultadoArquivo {
        ResultadoArquivo {
            arquivo: arquivo.into(),
            situacao: "recusada",
            mensagem: motivo.into(),
            nota_id: None,
            fornecedor: None,
            numero: None,
            apropriavel: Dinheiro::ZERO,
            travado: Dinheiro::ZERO,
            travas: 0,
            resolveu: None,
            aviso: None,
        }
    }
}

fn analisar(nota: &NotaFiscal, cnpj: &Cnpj, estado: &Estado) -> CreditoNota {
    let sem_marcas = HashMap::new();
    calcular(
        nota,
        &Contexto {
            empresa: cnpj,
            tabela: &estado.tabela,
            categorias: &sem_marcas,
            substituida: false,
        },
    )
}

/// Importa um XML. Erro de conteúdo vira resultado "recusada"; só erro de
/// infraestrutura (banco fora do ar) vira `Err`.
pub async fn importar_xml(
    imp: &Importacao<'_>,
    arquivo: &str,
    xml: &str,
) -> Result<ResultadoArquivo, ApiErro> {
    let nota = match nfe::ler(xml) {
        Ok(n) => n,
        Err(e) => {
            return Ok(ResultadoArquivo::recusada(
                arquivo,
                format!("Não deu para ler: {e}"),
            ));
        }
    };
    let estado = imp.estado;

    let ja_existe = sqlx::query("SELECT id FROM notas WHERE empresa_id = $1 AND chave = $2")
        .bind(imp.empresa_id)
        .bind(&nota.chave)
        .fetch_optional(&estado.banco)
        .await?;
    if let Some(linha) = ja_existe {
        let mut r =
            ResultadoArquivo::recusada(arquivo, "Esta nota já tinha sido importada. Nada mudou.");
        r.situacao = "duplicada";
        r.nota_id = Some(linha.try_get("id")?);
        r.fornecedor = Some(nota.emitente.nome.clone());
        r.numero = Some(nota.numero);
        return Ok(r);
    }

    let credito = analisar(&nota, imp.empresa_cnpj, estado);
    let travas = credito.achados.iter().filter(|a| a.trava()).count();
    let id = novo_id();
    let mut tx = estado.banco.begin().await?;
    let inserida = sqlx::query(
        "INSERT INTO notas (id, empresa_id, chave, emitente_cnpj, emitente_nome, numero, emitida_em, competencia, valor_total, dados, xml, arquivo, substituida_por, importada_em, importada_por) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)",
    )
    .bind(&id)
    .bind(imp.empresa_id)
    .bind(&nota.chave)
    .bind(&nota.emitente.cnpj)
    .bind(&nota.emitente.nome)
    .bind(nota.numero as i64)
    .bind(instante(nota.emitida_em.with_timezone(&Utc)))
    .bind(nota.competencia())
    .bind(nota.totais.valor_nota.valor().to_string())
    .bind(serde_json::to_string(&nota)?)
    .bind(xml)
    .bind(arquivo)
    .bind(None::<String>)
    .bind(instante(imp.agora))
    .bind(imp.usuario_id)
    .execute(&mut *tx)
    .await;
    if let Err(e) = inserida {
        // Duas importações da mesma nota ao mesmo tempo: a outra ganhou.
        if e.as_database_error()
            .is_some_and(|d| d.is_unique_violation())
        {
            let mut r = ResultadoArquivo::recusada(
                arquivo,
                "Esta nota já tinha sido importada. Nada mudou.",
            );
            r.situacao = "duplicada";
            return Ok(r);
        }
        return Err(e.into());
    }
    let resumo = format!(
        "NF-e nº {} de {} importada ({})",
        nota.numero, nota.emitente.nome, arquivo
    );
    registrar_evento(
        &mut *tx,
        imp.empresa_id,
        imp.agora,
        Some(imp.usuario_id),
        "nota_importada",
        Some(&id),
        &resumo,
    )
    .await?;

    if travas > 0 {
        casos::inserir(
            &mut *tx,
            imp.empresa_id,
            &id,
            &dominio::caso::Caso::abrir(imp.agora),
        )
        .await?;
        let detalhe = format!(
            "Pendência aberta: {} trava(s), {} em risco",
            travas, credito.travado
        );
        registrar_evento(
            &mut *tx,
            imp.empresa_id,
            imp.agora,
            None,
            "caso_aberto",
            Some(&id),
            &detalhe,
        )
        .await?;
    }

    // Esta nota corrige alguma que estava com pendência?
    let mut resolveu = None;
    let mut aviso = None;
    for referencia in &nota.referencias {
        let original =
            sqlx::query("SELECT id, dados, numero FROM notas WHERE empresa_id = $1 AND chave = $2")
                .bind(imp.empresa_id)
                .bind(referencia)
                .fetch_optional(&mut *tx)
                .await?;
        let Some(original) = original else { continue };
        let original_id: String = original.try_get("id")?;
        let Some(mut caso) = casos::aberto_da_nota(&mut *tx, &original_id).await? else {
            continue;
        };
        let dados: String = original.try_get("dados")?;
        let nota_original: NotaFiscal = serde_json::from_str(&dados)?;
        match caso
            .caso
            .resolver_com(imp.agora, &nota_original, &nota, travas)
        {
            Ok(()) => {
                caso.substituta_id = Some(id.clone());
                casos::salvar(&mut *tx, &caso).await?;
                sqlx::query("UPDATE notas SET substituida_por = $1 WHERE id = $2")
                    .bind(&id)
                    .bind(&original_id)
                    .execute(&mut *tx)
                    .await?;
                let detalhe = format!(
                    "Resolvida pela NF-e nº {} ({} de crédito)",
                    nota.numero, credito.apropriavel
                );
                registrar_evento(
                    &mut *tx,
                    imp.empresa_id,
                    imp.agora,
                    Some(imp.usuario_id),
                    "caso_resolvido",
                    Some(&original_id),
                    &detalhe,
                )
                .await?;
                resolveu = Some(format!("NF-e nº {}", nota_original.numero));
            }
            Err(e) => {
                aviso = Some(format!(
                    "Ela aponta para a NF-e nº {}, mas não resolveu a pendência: {e}.",
                    nota_original.numero
                ))
            }
        }
    }
    tx.commit().await?;

    let mensagem = match (&resolveu, travas) {
        (Some(o), _) => format!("Importada e resolveu a pendência da {o}."),
        (None, 0) => "Importada. Tudo certo com o crédito.".to_string(),
        (None, n) => {
            format!("Importada com {n} problema(s) que travam o crédito. Abrimos uma pendência.")
        }
    };
    Ok(ResultadoArquivo {
        arquivo: arquivo.into(),
        situacao: "importada",
        mensagem,
        nota_id: Some(id),
        fornecedor: Some(nota.emitente.nome.clone()),
        numero: Some(nota.numero),
        apropriavel: credito.apropriavel,
        travado: credito.travado,
        travas,
        resolveu,
        aviso,
    })
}

fn eh_zip(nome: &str, bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04") || nome.to_ascii_lowercase().ends_with(".zip")
}

/// Abre o ZIP com limites (contra "bomba de zip": 1 MB que vira 10 GB).
/// Devolve (nome, conteúdo ou motivo da recusa) de cada XML.
/// Cada entrada do ZIP: o nome e o conteúdo (ou o motivo de ter sido recusada).
type EntradaZip = (String, Result<Vec<u8>, String>);

fn abrir_zip(nome_zip: &str, bytes: &[u8]) -> Result<Vec<EntradaZip>, ApiErro> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|_| ApiErro::Invalido(format!("{nome_zip}: não é um ZIP válido.")))?;
    if zip.len() > ARQUIVOS_POR_ENVIO * 2 {
        return Err(ApiErro::Invalido(format!(
            "{nome_zip}: tem arquivos demais (máximo {ARQUIVOS_POR_ENVIO})."
        )));
    }
    let mut saida = Vec::new();
    let mut total = 0u64;
    for i in 0..zip.len() {
        let mut entrada = zip
            .by_index(i)
            .map_err(|_| ApiErro::Invalido(format!("{nome_zip}: arquivo interno corrompido.")))?;
        if entrada.is_dir() {
            continue;
        }
        let interno = entrada.name().map(|n| n.to_string()).unwrap_or_default();
        let nome = format!("{nome_zip}/{interno}");
        if !interno.to_ascii_lowercase().ends_with(".xml") {
            continue;
        }
        if entrada.size() > TAMANHO_ARQUIVO {
            saida.push((nome, Err("O arquivo passa de 5 MB.".to_string())));
            continue;
        }
        // Não confia no tamanho declarado: lê no máximo o limite + 1 byte.
        let mut conteudo = Vec::new();
        let lido = (&mut entrada)
            .take(TAMANHO_ARQUIVO + 1)
            .read_to_end(&mut conteudo);
        if lido.is_err() {
            saida.push((nome, Err("Não deu para descompactar.".to_string())));
            continue;
        }
        if conteudo.len() as u64 > TAMANHO_ARQUIVO {
            saida.push((nome, Err("O arquivo passa de 5 MB.".to_string())));
            continue;
        }
        total += conteudo.len() as u64;
        if total > TAMANHO_ZIP_ABERTO {
            return Err(ApiErro::Invalido(format!(
                "{nome_zip}: descompactado passa de 60 MB. Mande em partes."
            )));
        }
        saida.push((nome, Ok(conteudo)));
    }
    Ok(saida)
}

/// `POST /api/notas`: um ou mais arquivos (XML ou ZIP) num formulário multipart.
pub async fn importar(
    State(estado): State<Estado>,
    u: Usuario,
    mut formulario: Multipart,
) -> Resultado<Json<Vec<ResultadoArquivo>>> {
    u.exigir(Acao::ImportarNotas)?;
    let mut arquivos: Vec<(String, Result<Vec<u8>, String>)> = Vec::new();
    while let Some(campo) = formulario
        .next_field()
        .await
        .map_err(|e| ApiErro::Invalido(format!("Envio incompleto: {e}")))?
    {
        let nome = campo
            .file_name()
            .unwrap_or("arquivo.xml")
            .replace(['\\', '/'], "_");
        let bytes = campo
            .bytes()
            .await
            .map_err(|e| ApiErro::Invalido(format!("Envio incompleto: {e}")))?;
        if eh_zip(&nome, &bytes) {
            arquivos.extend(abrir_zip(&nome, &bytes)?);
        } else if bytes.len() as u64 > TAMANHO_ARQUIVO {
            arquivos.push((nome, Err("O arquivo passa de 5 MB.".to_string())));
        } else {
            arquivos.push((nome, Ok(bytes.to_vec())));
        }
        if arquivos.len() > ARQUIVOS_POR_ENVIO {
            return Err(ApiErro::Invalido(format!(
                "Mande no máximo {ARQUIVOS_POR_ENVIO} notas por vez."
            )));
        }
    }
    if arquivos.is_empty() {
        return Err(ApiErro::Invalido("Nenhum XML encontrado no envio.".into()));
    }

    let imp = Importacao {
        estado: &estado,
        empresa_id: &u.empresa_id,
        empresa_cnpj: &u.empresa_cnpj,
        usuario_id: &u.id,
        agora: estado.relogio.agora(),
    };
    let mut resultados = Vec::with_capacity(arquivos.len());
    for (nome, conteudo) in arquivos {
        let r = match conteudo {
            Err(motivo) => ResultadoArquivo::recusada(&nome, motivo),
            Ok(bytes) => match String::from_utf8(bytes) {
                Ok(xml) => importar_xml(&imp, &nome, &xml).await?,
                Err(_) => ResultadoArquivo::recusada(
                    &nome,
                    "O arquivo não é texto UTF-8 (NF-e é sempre UTF-8).",
                ),
            },
        };
        resultados.push(r);
    }
    Ok(Json(resultados))
}

#[derive(Deserialize)]
pub struct Filtro {
    mes: Option<String>,
    fornecedor: Option<String>,
    situacao: Option<String>,
}

#[derive(Serialize)]
pub struct NotaResumo {
    id: String,
    chave: String,
    numero: u64,
    serie: u32,
    emitida_em: String,
    competencia: String,
    fornecedor: FornecedorResumo,
    valor_nota: Dinheiro,
    apropriavel: Dinheiro,
    travado: Dinheiro,
    sem_direito: Dinheiro,
    travas: usize,
    alertas: usize,
    situacao: &'static str,
    caso: Option<&'static str>,
}

#[derive(Serialize)]
pub struct FornecedorResumo {
    nome: String,
    cnpj: String,
    raiz: String,
    regime: &'static str,
}

fn resumo(n: &NotaCarregada, caso: Option<&'static str>) -> NotaResumo {
    let travas = n.credito.achados.iter().filter(|a| a.trava()).count();
    NotaResumo {
        id: n.id.clone(),
        chave: n.nota.chave.clone(),
        numero: n.nota.numero,
        serie: n.nota.serie,
        emitida_em: n.nota.emitida_em.to_rfc3339(),
        competencia: n.nota.competencia(),
        fornecedor: FornecedorResumo {
            nome: n.nota.emitente.nome.clone(),
            cnpj: n.nota.emitente.cnpj.clone(),
            raiz: raiz(&n.nota.emitente.cnpj),
            regime: n.nota.regime.nome(),
        },
        valor_nota: n.nota.totais.valor_nota,
        apropriavel: n.credito.apropriavel,
        travado: n.credito.travado,
        sem_direito: n.credito.sem_direito,
        travas,
        alertas: n.credito.achados.len() - travas,
        situacao: n.situacao(),
        caso,
    }
}

async fn estados_dos_casos(
    estado: &Estado,
    empresa_id: &str,
) -> Result<HashMap<String, &'static str>, ApiErro> {
    Ok(casos::da_empresa(estado, empresa_id)
        .await?
        .into_iter()
        .map(|c| (c.nota_id, c.caso.estado.como_str()))
        .collect())
}

pub async fn listar(
    State(estado): State<Estado>,
    u: Usuario,
    Query(f): Query<Filtro>,
) -> Resultado<Json<Vec<NotaResumo>>> {
    u.exigir(Acao::VerNotas)?;
    let notas = carregar(&estado, &u.empresa_id, &u.empresa_cnpj, None).await?;
    let casos = estados_dos_casos(&estado, &u.empresa_id).await?;
    let lista = notas
        .iter()
        .filter(|n| f.mes.as_deref().is_none_or(|m| n.nota.competencia() == m))
        .filter(|n| {
            f.fornecedor
                .as_deref()
                .is_none_or(|r| raiz(&n.nota.emitente.cnpj) == r.to_ascii_uppercase())
        })
        .filter(|n| f.situacao.as_deref().is_none_or(|s| n.situacao() == s))
        .map(|n| resumo(n, casos.get(&n.id).copied()))
        .collect();
    Ok(Json(lista))
}

#[derive(Serialize)]
pub struct Ligacao {
    id: String,
    numero: u64,
}

#[derive(Serialize)]
pub struct NotaDetalhe {
    #[serde(flatten)]
    resumo: NotaResumo,
    arquivo: String,
    importada_em: String,
    nota: NotaFiscal,
    credito: CreditoNota,
    achados: Vec<AchadoTela>,
    caso_id: Option<String>,
    substituida_por: Option<Ligacao>,
    substitui: Vec<Ligacao>,
    pode_marcar: bool,
    eventos: Vec<casos::EventoTela>,
}

async fn detalhe_de(estado: &Estado, u: &Usuario, id: &str) -> Result<NotaDetalhe, ApiErro> {
    let n = carregar_uma(estado, &u.empresa_id, &u.empresa_cnpj, id).await?;
    let caso = sqlx::query("SELECT id, estado FROM casos WHERE nota_id = $1")
        .bind(id)
        .fetch_optional(&estado.banco)
        .await?;
    let (caso_id, caso_estado) = match caso {
        Some(c) => {
            let e: String = c.try_get("estado")?;
            (
                Some(c.try_get::<String, _>("id")?),
                dominio::caso::Estado::parse(&e).map(|e| e.como_str()),
            )
        }
        None => (None, None),
    };
    let ligacao = |linha: sqlx::any::AnyRow| -> Result<Ligacao, ApiErro> {
        let numero: i64 = linha.try_get("numero")?;
        Ok(Ligacao {
            id: linha.try_get("id")?,
            numero: numero as u64,
        })
    };
    let substituida_por = match &n.substituida_por {
        Some(s) => sqlx::query("SELECT id, numero FROM notas WHERE id = $1")
            .bind(s)
            .fetch_optional(&estado.banco)
            .await?
            .map(ligacao)
            .transpose()?,
        None => None,
    };
    let substitui =
        sqlx::query("SELECT id, numero FROM notas WHERE empresa_id = $1 AND substituida_por = $2")
            .bind(&u.empresa_id)
            .bind(id)
            .fetch_all(&estado.banco)
            .await?
            .into_iter()
            .map(ligacao)
            .collect::<Result<Vec<_>, _>>()?;
    Ok(NotaDetalhe {
        resumo: resumo(&n, caso_estado),
        arquivo: n.arquivo.clone(),
        importada_em: instante(n.importada_em),
        achados: achados_tela(&n.credito.achados),
        caso_id,
        substituida_por,
        substitui,
        pode_marcar: u.papel.pode(Acao::MarcarItem),
        eventos: casos::eventos(estado, &u.empresa_id, id).await?,
        nota: n.nota,
        credito: n.credito,
    })
}

pub async fn detalhe(
    State(estado): State<Estado>,
    u: Usuario,
    Path(id): Path<String>,
) -> Resultado<Json<NotaDetalhe>> {
    u.exigir(Acao::VerNotas)?;
    Ok(Json(detalhe_de(&estado, &u, &id).await?))
}

/// O XML original, para baixar (mandar ao contador, conferir no validador da SEFAZ).
pub async fn xml(
    State(estado): State<Estado>,
    u: Usuario,
    Path(id): Path<String>,
) -> Resultado<Response> {
    u.exigir(Acao::VerNotas)?;
    let linha = sqlx::query("SELECT chave, xml FROM notas WHERE empresa_id = $1 AND id = $2")
        .bind(&u.empresa_id)
        .bind(&id)
        .fetch_optional(&estado.banco)
        .await?
        .ok_or(ApiErro::NaoEncontrado("Nota não encontrada."))?;
    let chave: String = linha.try_get("chave")?;
    let seguro: String = chave
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(44)
        .collect();
    let conteudo: String = linha.try_get("xml")?;
    Ok((
        [
            (
                header::CONTENT_TYPE,
                "application/xml; charset=utf-8".to_string(),
            ),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"NFe{seguro}.xml\""),
            ),
        ],
        conteudo,
    )
        .into_response())
}

#[derive(Deserialize)]
pub struct NovaCategoria {
    categoria: String,
}

/// Muda a categoria de um item (por exemplo, "uso pessoal" tira o crédito).
pub async fn marcar(
    State(estado): State<Estado>,
    u: Usuario,
    Path((id, item)): Path<(String, u32)>,
    Json(c): Json<NovaCategoria>,
) -> Resultado<Json<NotaDetalhe>> {
    u.exigir(Acao::MarcarItem)?;
    let categoria = Categoria::parse(&c.categoria)
        .ok_or_else(|| ApiErro::Invalido("Categoria desconhecida.".into()))?;
    let n = carregar_uma(&estado, &u.empresa_id, &u.empresa_cnpj, &id).await?;
    let descricao = n
        .nota
        .itens
        .iter()
        .find(|i| i.numero == item)
        .map(|i| i.descricao.clone())
        .ok_or(ApiErro::NaoEncontrado("Item não encontrado nesta nota."))?;
    let agora = estado.relogio.agora();
    let mut tx = estado.banco.begin().await?;
    sqlx::query("DELETE FROM marcacoes WHERE nota_id = $1 AND item = $2")
        .bind(&id)
        .bind(i64::from(item))
        .execute(&mut *tx)
        .await?;
    if categoria != Categoria::Insumo {
        sqlx::query("INSERT INTO marcacoes (nota_id, item, categoria) VALUES ($1, $2, $3)")
            .bind(&id)
            .bind(i64::from(item))
            .bind(categoria.como_str())
            .execute(&mut *tx)
            .await?;
    }
    let detalhe = format!(
        "Item {item} ({descricao}) marcado como {}",
        categoria.como_str().replace('_', " ")
    );
    registrar_evento(
        &mut *tx,
        &u.empresa_id,
        agora,
        Some(&u.id),
        "item_marcado",
        Some(&id),
        &detalhe,
    )
    .await?;
    tx.commit().await?;
    Ok(Json(detalhe_de(&estado, &u, &id).await?))
}
