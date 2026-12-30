//! Testes do leitor e do escritor de NF-e.

use chrono::DateTime;
use dominio::dinheiro::{Dinheiro, Percentual};
use dominio::documento::{ChaveAcesso, Cnpj};
use dominio::nota::*;
use nfe::{ErroLeitura, escrever, ler};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

fn parcela(aliquota: Decimal, base: Dinheiro, reducao: Option<Decimal>) -> Parcela {
    let mut p = Parcela {
        aliquota: Percentual::new(aliquota),
        reducao: reducao.map(Percentual::new),
        valor: Dinheiro::ZERO,
    };
    p.valor = base.aplicar(p.aliquota_efetiva());
    p
}

fn exemplo() -> NotaFiscal {
    let emit = Cnpj::com_digitos("MOINHOSA0001").expect("ok");
    let dest = Cnpj::com_digitos("TRIGOBOM0001").expect("ok");
    let base = Dinheiro::new(dec!(980));
    let leite = Dinheiro::new(dec!(45.6));
    let mut n = NotaFiscal {
        chave: ChaveAcesso::montar("35", "2702", &emit, 55, 1, 4821, 99),
        modelo: "55".into(),
        serie: 1,
        numero: 4821,
        emitida_em: DateTime::parse_from_rfc3339("2027-02-10T09:30:00-03:00").expect("data"),
        emitente: Participante {
            cnpj: emit.como_str().into(),
            nome: "Moinho Serra Azul S.A. & Filhos".into(),
            uf: "SP".into(),
        },
        regime: Regime::Normal,
        destinatario: Participante {
            cnpj: dest.como_str().into(),
            nome: "Padaria Trigo Bom".into(),
            uf: "SP".into(),
        },
        itens: vec![
            Item {
                numero: 1,
                codigo: "FT25".into(),
                descricao: "FARINHA DE TRIGO TIPO 1 <25 KG>".into(),
                ncm: "11010010".into(),
                cfop: "5101".into(),
                unidade: "SC".into(),
                quantidade: dec!(10),
                valor_unitario: dec!(98),
                valor_produto: base,
                desconto: Dinheiro::ZERO,
                frete: Dinheiro::ZERO,
                outros: Dinheiro::ZERO,
                tributos: Some(IbsCbs {
                    cst: "000".into(),
                    class_trib: "000001".into(),
                    base,
                    cbs: Some(parcela(dec!(10.4), base, None)),
                    ibs_uf: Some(parcela(dec!(0.05), base, None)),
                    ibs_mun: Some(parcela(dec!(0.05), base, None)),
                }),
            },
            Item {
                numero: 2,
                codigo: "LT1".into(),
                descricao: "LEITE UHT 1L".into(),
                ncm: "04012010".into(),
                cfop: "5102".into(),
                unidade: "UN".into(),
                quantidade: dec!(12),
                valor_unitario: dec!(3.8),
                valor_produto: leite,
                desconto: Dinheiro::new(dec!(0.6)),
                frete: Dinheiro::new(dec!(1.2)),
                outros: Dinheiro::ZERO,
                tributos: Some(IbsCbs {
                    cst: "200".into(),
                    class_trib: "200003".into(),
                    base: Dinheiro::new(dec!(46.2)),
                    cbs: Some(parcela(
                        dec!(10.4),
                        Dinheiro::new(dec!(46.2)),
                        Some(dec!(60)),
                    )),
                    ibs_uf: Some(parcela(
                        dec!(0.05),
                        Dinheiro::new(dec!(46.2)),
                        Some(dec!(60)),
                    )),
                    ibs_mun: Some(parcela(
                        dec!(0.05),
                        Dinheiro::new(dec!(46.2)),
                        Some(dec!(60)),
                    )),
                }),
            },
        ],
        totais: Totais {
            valor_produtos: Dinheiro::new(dec!(1025.6)),
            valor_nota: Dinheiro::new(dec!(1026.2)),
            ibs_cbs: None,
        },
        referencias: vec![],
        protocolo: Some(Protocolo {
            status: 100,
            motivo: "Autorizado o uso da NF-e".into(),
            numero: "135270000004821".into(),
        }),
    };
    n.totais.ibs_cbs = Some(TotaisIbsCbs {
        base: Dinheiro::new(dec!(1026.2)),
        ibs: n.valor_ibs_destacado(),
        cbs: n.valor_cbs_destacado(),
    });
    n
}

#[test]
fn ida_e_volta_nao_perde_nada() {
    let original = exemplo();
    let xml = escrever(&original);
    assert!(xml.contains("&amp; Filhos"), "texto escapado no XML");
    let lida = ler(&xml).expect("lê o que escreveu");
    assert_eq!(lida, original);
}

#[test]
fn ida_e_volta_sem_protocolo_e_com_referencia() {
    let mut n = exemplo();
    n.protocolo = None;
    n.referencias = vec!["35270211222333000181550010000000771000000010".into()];
    let xml = escrever(&n);
    assert!(xml.contains("<NFe xmlns") && !xml.contains("nfeProc"));
    assert_eq!(ler(&xml).expect("lê"), n);
}

#[test]
fn le_um_xml_escrito_a_mao_com_espacos_e_prefixo() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<nfe:nfeProc xmlns:nfe="http://www.portalfiscal.inf.br/nfe" versao="4.00">
  <nfe:NFe>
    <nfe:infNFe Id="NFe35270211222333000181550010000000771000000010" versao="4.00">
      <nfe:ide><nfe:mod>55</nfe:mod><nfe:serie>1</nfe:serie><nfe:nNF>77</nfe:nNF>
        <nfe:dhEmi>2027-02-03T14:05:00-03:00</nfe:dhEmi></nfe:ide>
      <nfe:emit><nfe:CNPJ>11222333000181</nfe:CNPJ><nfe:xNome>Gás Chama Ltda</nfe:xNome><nfe:CRT>3</nfe:CRT></nfe:emit>
      <nfe:dest><nfe:CPF>12345678909</nfe:CPF></nfe:dest>
      <nfe:det nItem="1"><nfe:prod><nfe:xProd>GLP P13</nfe:xProd><nfe:NCM>27111910</nfe:NCM><nfe:uCom>BJ</nfe:uCom>
        <nfe:qCom> 2.0000 </nfe:qCom><nfe:vUnCom>120.00</nfe:vUnCom><nfe:vProd>240.00</nfe:vProd></nfe:prod>
        <nfe:imposto><nfe:IBSCBS><nfe:CST>410</nfe:CST></nfe:IBSCBS></nfe:imposto></nfe:det>
      <nfe:total><nfe:ICMSTot><nfe:vProd>240.00</nfe:vProd><nfe:vNF>240.00</nfe:vNF></nfe:ICMSTot></nfe:total>
    </nfe:infNFe>
  </nfe:NFe>
  <nfe:protNFe><nfe:infProt><nfe:cStat>100</nfe:cStat><nfe:xMotivo>Autorizado</nfe:xMotivo></nfe:infProt></nfe:protNFe>
</nfe:nfeProc>"#;
    let n = ler(xml).expect("lê");
    assert_eq!(n.numero, 77);
    assert_eq!(n.destinatario.cnpj, "12345678909");
    assert_eq!(n.itens[0].quantidade, dec!(2));
    assert_eq!(
        n.itens[0].tributos.as_ref().map(|t| t.cst.as_str()),
        Some("410")
    );
    assert!(n.protocolo.as_ref().is_some_and(Protocolo::autorizada));
}

#[test]
fn diz_qual_campo_falta() {
    let xml = escrever(&exemplo()).replace("<nNF>4821</nNF>", "");
    assert_eq!(
        ler(&xml),
        Err(ErroLeitura::CampoAusente("NFe/infNFe/ide/nNF".into()))
    );
}

#[test]
fn recusa_virgula_decimal() {
    let xml = escrever(&exemplo()).replace("<vProd>980.00</vProd>", "<vProd>980,00</vProd>");
    assert_eq!(
        ler(&xml),
        Err(ErroLeitura::CampoInvalido {
            campo: "det[1]/prod/vProd".into(),
            valor: "980,00".into()
        })
    );
}

#[test]
fn recusa_o_que_nao_e_nfe() {
    assert_eq!(
        ler("<cte><x/></cte>"),
        Err(ErroLeitura::NaoENfe("cte".into()))
    );
    let sem_itens = r#"<NFe><infNFe Id="NFe1"><ide><mod>55</mod><serie>1</serie><nNF>1</nNF><dhEmi>2027-01-05T10:00:00-03:00</dhEmi></ide><emit><CNPJ>1</CNPJ><xNome>x</xNome><CRT>3</CRT></emit><dest><CNPJ>2</CNPJ></dest><total><ICMSTot><vProd>0</vProd><vNF>0</vNF></ICMSTot></total></infNFe></NFe>"#;
    assert_eq!(ler(sem_itens), Err(ErroLeitura::SemItens));
}

#[test]
fn recusa_xxe() {
    let ataque = r#"<?xml version="1.0"?><!DOCTYPE nfeProc [<!ENTITY x SYSTEM "file:///etc/passwd">]><nfeProc>&x;</nfeProc>"#;
    assert!(matches!(ler(ataque), Err(ErroLeitura::Xml(_))));
}
