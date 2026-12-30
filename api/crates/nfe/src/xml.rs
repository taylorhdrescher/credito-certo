//! Uma árvore XML pequena e desconfiada.
//!
//! O `quick-xml` lê o arquivo como uma sequência de eventos (abriu tag, texto,
//! fechou tag). Aqui os eventos viram uma árvore de [`No`], que é mais fácil de
//! navegar (`no.caminho(&["ide", "nNF"])`).
//!
//! Defesas contra arquivo malicioso:
//! - **DOCTYPE é recusado.** É por ele que entram os ataques XXE (ler arquivo
//!   do servidor) e "bilhão de risadas" (entidade que se expande até travar a
//!   máquina). NF-e de verdade nunca tem DOCTYPE.
//! - Só as 5 entidades padrão (`&amp;` etc.) e referências numéricas valem.
//! - Limites de tamanho, de profundidade e de quantidade de nós.

use quick_xml::Reader;
use quick_xml::events::Event;
use thiserror::Error;

pub const TAMANHO_MAXIMO: usize = 5 * 1024 * 1024;
const PROFUNDIDADE_MAXIMA: usize = 32;
const NOS_MAXIMOS: usize = 100_000;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ErroXml {
    #[error("o arquivo passa de 5 MB")]
    MuitoGrande,
    #[error("XML com DOCTYPE não é aceito (NF-e não usa, e é por onde entram ataques)")]
    ComDoctype,
    #[error("XML aninhado fundo demais")]
    MuitoProfundo,
    #[error("XML com elementos demais")]
    MuitosNos,
    #[error("entidade desconhecida: &{0};")]
    EntidadeDesconhecida(String),
    #[error("XML malformado: {0}")]
    Malformado(String),
    #[error("o arquivo está vazio")]
    Vazio,
}

#[derive(Debug, Default, Clone)]
pub struct No {
    pub nome: String,
    pub atributos: Vec<(String, String)>,
    pub filhos: Vec<No>,
    pub texto: String,
}

impl No {
    pub fn filho(&self, nome: &str) -> Option<&No> {
        self.filhos.iter().find(|f| f.nome == nome)
    }

    pub fn filhos_chamados<'a>(&'a self, nome: &'a str) -> impl Iterator<Item = &'a No> + 'a {
        self.filhos.iter().filter(move |f| f.nome == nome)
    }

    pub fn caminho(&self, partes: &[&str]) -> Option<&No> {
        partes.iter().try_fold(self, |no, parte| no.filho(parte))
    }

    /// Texto do nó no caminho, sem espaços nas pontas; `None` se não existe ou está vazio.
    pub fn texto_em(&self, partes: &[&str]) -> Option<&str> {
        self.caminho(partes)
            .map(|n| n.texto.trim())
            .filter(|t| !t.is_empty())
    }

    pub fn atributo(&self, nome: &str) -> Option<&str> {
        self.atributos
            .iter()
            .find(|(k, _)| k == nome)
            .map(|(_, v)| v.as_str())
    }
}

fn nome_local(bruto: &str) -> String {
    match bruto.rsplit_once(':') {
        Some((_, local)) => local.to_string(),
        None => bruto.to_string(),
    }
}

fn entidade(nome: &str) -> Result<char, ErroXml> {
    match nome {
        "amp" => Ok('&'),
        "lt" => Ok('<'),
        "gt" => Ok('>'),
        "quot" => Ok('"'),
        "apos" => Ok('\''),
        _ => {
            let numero = nome
                .strip_prefix('#')
                .ok_or_else(|| ErroXml::EntidadeDesconhecida(nome.to_string()))?;
            let codigo = match numero
                .strip_prefix('x')
                .or_else(|| numero.strip_prefix('X'))
            {
                Some(hex) => u32::from_str_radix(hex, 16),
                None => numero.parse::<u32>(),
            }
            .map_err(|_| ErroXml::EntidadeDesconhecida(nome.to_string()))?;
            char::from_u32(codigo).ok_or_else(|| ErroXml::EntidadeDesconhecida(nome.to_string()))
        }
    }
}

/// Troca `&amp;` e companhia dentro de um texto (usado nos atributos).
fn desescapar(texto: &str) -> Result<String, ErroXml> {
    let mut saida = String::with_capacity(texto.len());
    let mut resto = texto;
    while let Some(i) = resto.find('&') {
        saida.push_str(&resto[..i]);
        let depois = &resto[i + 1..];
        let fim = depois
            .find(';')
            .ok_or_else(|| ErroXml::Malformado("entidade sem ';'".into()))?;
        saida.push(entidade(&depois[..fim])?);
        resto = &depois[fim + 1..];
    }
    saida.push_str(resto);
    Ok(saida)
}

pub fn arvore(xml: &str) -> Result<No, ErroXml> {
    if xml.len() > TAMANHO_MAXIMO {
        return Err(ErroXml::MuitoGrande);
    }
    let xml = xml.trim_start_matches('\u{feff}');
    let mut leitor = Reader::from_str(xml);
    leitor.config_mut().trim_text(false);

    let mut pilha: Vec<No> = Vec::new();
    let mut raiz: Option<No> = None;
    let mut nos = 0usize;
    let malformado = |e: &dyn std::fmt::Display| ErroXml::Malformado(e.to_string());

    loop {
        let evento = leitor.read_event().map_err(|e| malformado(&e))?;
        match evento {
            Event::DocType(_) => return Err(ErroXml::ComDoctype),
            Event::Start(e) | Event::Empty(e) if raiz.is_some() => {
                let _ = e;
                return Err(ErroXml::Malformado(
                    "conteúdo depois do elemento raiz".into(),
                ));
            }
            Event::Start(e) => {
                nos += 1;
                if nos > NOS_MAXIMOS {
                    return Err(ErroXml::MuitosNos);
                }
                if pilha.len() >= PROFUNDIDADE_MAXIMA {
                    return Err(ErroXml::MuitoProfundo);
                }
                pilha.push(no_de(&e)?);
            }
            Event::Empty(e) => {
                nos += 1;
                let no = no_de(&e)?;
                match pilha.last_mut() {
                    Some(pai) => pai.filhos.push(no),
                    None => raiz = Some(no),
                }
            }
            Event::End(_) => {
                let no = pilha
                    .pop()
                    .ok_or_else(|| ErroXml::Malformado("tag fechada sem abrir".into()))?;
                match pilha.last_mut() {
                    Some(pai) => pai.filhos.push(no),
                    None => raiz = Some(no),
                }
            }
            Event::Text(t) => {
                if let Some(atual) = pilha.last_mut() {
                    atual.texto.push_str(&t);
                }
            }
            Event::CData(c) => {
                if let Some(atual) = pilha.last_mut() {
                    atual.texto.push_str(&c);
                }
            }
            Event::GeneralRef(r) => {
                if let Some(atual) = pilha.last_mut() {
                    atual.texto.push(entidade(&r)?);
                }
            }
            Event::Eof => break,
            Event::Decl(_) | Event::PI(_) | Event::Comment(_) => {}
        }
    }
    if !pilha.is_empty() {
        return Err(ErroXml::Malformado(
            "o arquivo terminou com tag aberta".into(),
        ));
    }
    raiz.ok_or(ErroXml::Vazio)
}

fn no_de(e: &quick_xml::events::BytesStart<'_>) -> Result<No, ErroXml> {
    let mut atributos = Vec::new();
    for a in e.attributes() {
        let a = a.map_err(|e| ErroXml::Malformado(e.to_string()))?;
        let valor = desescapar(&a.value)?;
        atributos.push((nome_local(a.key.as_ref()), valor));
    }
    Ok(No {
        nome: nome_local(e.name().as_ref()),
        atributos,
        filhos: Vec::new(),
        texto: String::new(),
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn monta_arvore_com_namespace_e_entidades() {
        let no = arvore(
            r#"<?xml version="1.0"?><a xmlns="urn:x"><b id="1 &amp; 2">P&amp;G &#233;</b><c/></a>"#,
        )
        .expect("ok");
        assert_eq!(no.nome, "a");
        assert_eq!(no.texto_em(&["b"]), Some("P&G é"));
        assert_eq!(no.filho("b").and_then(|b| b.atributo("id")), Some("1 & 2"));
        assert!(no.filho("c").is_some());
    }

    #[test]
    fn recusa_doctype_xxe() {
        let ataque = r#"<?xml version="1.0"?><!DOCTYPE a [<!ENTITY x SYSTEM "file:///etc/passwd">]><a>&x;</a>"#;
        assert_eq!(arvore(ataque).unwrap_err(), ErroXml::ComDoctype);
    }

    #[test]
    fn recusa_entidade_inventada() {
        assert_eq!(
            arvore("<a>&lol;</a>").unwrap_err(),
            ErroXml::EntidadeDesconhecida("lol".into())
        );
    }

    #[test]
    fn recusa_aninhamento_absurdo() {
        let xml = format!("{}{}", "<a>".repeat(40), "</a>".repeat(40));
        assert_eq!(arvore(&xml).unwrap_err(), ErroXml::MuitoProfundo);
    }

    #[test]
    fn recusa_arquivo_gigante_e_vazio() {
        let grande = format!("<a>{}</a>", "x".repeat(TAMANHO_MAXIMO));
        assert_eq!(arvore(&grande).unwrap_err(), ErroXml::MuitoGrande);
        assert_eq!(arvore("   ").unwrap_err(), ErroXml::Vazio);
    }

    #[test]
    fn recusa_tag_sem_fechar() {
        assert!(matches!(arvore("<a><b></a>"), Err(ErroXml::Malformado(_))));
        assert!(matches!(arvore("<a></a><b/>"), Err(ErroXml::Malformado(_))));
    }
}
