//! [`NotaFiscal`] -> XML (nfeProc). Usado pela demonstração e pelos testes.
//!
//! Escreve só os campos que o Crédito Certo lê. Não é um emissor de NF-e:
//! falta assinatura digital, ICMS e dezenas de campos obrigatórios do leiaute.

use std::fmt::Write;

use dominio::nota::{IbsCbs, Item, NotaFiscal, Parcela};
use rust_decimal::Decimal;

fn esc(texto: &str) -> String {
    texto
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn d2(v: Decimal) -> String {
    format!("{:.2}", v)
}

fn d4(v: Decimal) -> String {
    format!("{:.4}", v)
}

fn tag(saida: &mut String, nome: &str, valor: &str) {
    let _ = write!(saida, "<{nome}>{}</{nome}>", esc(valor));
}

fn parcela(saida: &mut String, grupo: &str, aliquota: &str, valor: &str, p: &Parcela) {
    let _ = write!(saida, "<{grupo}>");
    tag(saida, aliquota, &d4(p.aliquota.valor()));
    if let Some(r) = p.reducao {
        let _ = write!(saida, "<gRed>");
        tag(saida, "pRedAliq", &d4(r.valor()));
        tag(saida, "pAliqEfet", &d4(p.aliquota_efetiva().valor()));
        let _ = write!(saida, "</gRed>");
    }
    tag(saida, valor, &d2(p.valor.valor()));
    let _ = write!(saida, "</{grupo}>");
}

fn ibs_cbs(saida: &mut String, t: &IbsCbs) {
    saida.push_str("<IBSCBS>");
    tag(saida, "CST", &t.cst);
    tag(saida, "cClassTrib", &t.class_trib);
    if t.cbs.is_some() || t.ibs_uf.is_some() || t.ibs_mun.is_some() {
        saida.push_str("<gIBSCBS>");
        tag(saida, "vBC", &d2(t.base.valor()));
        if let Some(p) = &t.ibs_uf {
            parcela(saida, "gIBSUF", "pIBSUF", "vIBSUF", p);
        }
        if let Some(p) = &t.ibs_mun {
            parcela(saida, "gIBSMun", "pIBSMun", "vIBSMun", p);
        }
        tag(saida, "vIBS", &d2(t.valor_ibs().valor()));
        if let Some(p) = &t.cbs {
            parcela(saida, "gCBS", "pCBS", "vCBS", p);
        }
        saida.push_str("</gIBSCBS>");
    }
    saida.push_str("</IBSCBS>");
}

fn item(saida: &mut String, i: &Item) {
    let _ = write!(saida, "<det nItem=\"{}\"><prod>", i.numero);
    tag(saida, "cProd", &i.codigo);
    tag(saida, "xProd", &i.descricao);
    tag(saida, "NCM", &i.ncm);
    tag(saida, "CFOP", &i.cfop);
    tag(saida, "uCom", &i.unidade);
    tag(saida, "qCom", &d4(i.quantidade));
    tag(saida, "vUnCom", &d4(i.valor_unitario));
    tag(saida, "vProd", &d2(i.valor_produto.valor()));
    for (nome, v) in [
        ("vFrete", i.frete),
        ("vDesc", i.desconto),
        ("vOutro", i.outros),
    ] {
        if !v.eh_zero() {
            tag(saida, nome, &d2(v.valor()));
        }
    }
    saida.push_str("</prod><imposto>");
    if let Some(t) = &i.tributos {
        ibs_cbs(saida, t);
    }
    saida.push_str("</imposto></det>");
}

pub fn escrever(n: &NotaFiscal) -> String {
    let mut s = String::with_capacity(4096);
    s.push_str(r#"<?xml version="1.0" encoding="UTF-8"?>"#);
    // Com protocolo sai o XML de distribuição (nfeProc); sem, só a NFe.
    if n.protocolo.is_some() {
        s.push_str(r#"<nfeProc xmlns="http://www.portalfiscal.inf.br/nfe" versao="4.00"><NFe>"#);
    } else {
        s.push_str(r#"<NFe xmlns="http://www.portalfiscal.inf.br/nfe">"#);
    }
    s.push_str(r#"<infNFe versao="4.00" "#);
    let _ = write!(s, "Id=\"NFe{}\"><ide>", esc(&n.chave));
    tag(&mut s, "mod", &n.modelo);
    tag(&mut s, "serie", &n.serie.to_string());
    tag(&mut s, "nNF", &n.numero.to_string());
    tag(
        &mut s,
        "dhEmi",
        &n.emitida_em.format("%Y-%m-%dT%H:%M:%S%:z").to_string(),
    );
    for r in &n.referencias {
        s.push_str("<NFref>");
        tag(&mut s, "refNFe", r);
        s.push_str("</NFref>");
    }
    s.push_str("</ide><emit>");
    tag(&mut s, "CNPJ", &n.emitente.cnpj);
    tag(&mut s, "xNome", &n.emitente.nome);
    s.push_str("<enderEmit>");
    tag(&mut s, "UF", &n.emitente.uf);
    s.push_str("</enderEmit>");
    tag(&mut s, "CRT", n.regime.crt());
    s.push_str("</emit><dest>");
    tag(&mut s, "CNPJ", &n.destinatario.cnpj);
    tag(&mut s, "xNome", &n.destinatario.nome);
    s.push_str("<enderDest>");
    tag(&mut s, "UF", &n.destinatario.uf);
    s.push_str("</enderDest></dest>");
    for i in &n.itens {
        item(&mut s, i);
    }
    s.push_str("<total><ICMSTot>");
    tag(&mut s, "vProd", &d2(n.totais.valor_produtos.valor()));
    tag(&mut s, "vNF", &d2(n.totais.valor_nota.valor()));
    s.push_str("</ICMSTot>");
    if let Some(t) = &n.totais.ibs_cbs {
        s.push_str("<IBSCBSTot>");
        tag(&mut s, "vBCIBSCBS", &d2(t.base.valor()));
        s.push_str("<gIBS>");
        tag(&mut s, "vIBS", &d2(t.ibs.valor()));
        s.push_str("</gIBS><gCBS>");
        tag(&mut s, "vCBS", &d2(t.cbs.valor()));
        s.push_str("</gCBS></IBSCBSTot>");
    }
    s.push_str("</total></infNFe></NFe>");
    if let Some(p) = &n.protocolo {
        s.push_str(r#"<protNFe versao="4.00"><infProt>"#);
        tag(&mut s, "chNFe", &n.chave);
        tag(&mut s, "cStat", &p.status.to_string());
        tag(&mut s, "xMotivo", &p.motivo);
        tag(&mut s, "nProt", &p.numero);
        s.push_str("</infProt></protNFe></nfeProc>");
    }
    s
}
