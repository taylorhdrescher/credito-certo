//! Testes de ponta a ponta da API: o app inteiro, com banco de verdade.
//!
//! No computador o banco é um SQLite descartável. Com `CC_TESTES_PG` definido
//! (o CI faz isso), cada teste ganha um schema próprio no PostgreSQL.

use std::collections::HashMap;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use chrono::{DateTime, Duration, Utc};
use dominio::relogio::{Relogio, RelogioManual};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use servidor::plataforma::{Config, Estado, banco};
use servidor::{demo, rotas};
use tower::ServiceExt;

struct App {
    rotas: Router,
    relogio: Arc<RelogioManual>,
    estado: Estado,
    cookies: HashMap<String, String>,
}

struct Resposta {
    status: StatusCode,
    tipo: String,
    corpo: Vec<u8>,
}

impl Resposta {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.corpo).unwrap_or(Value::Null)
    }
}

async fn url_do_banco() -> String {
    match std::env::var("CC_TESTES_PG") {
        Ok(base) => {
            let schema = format!("t_{}", uuid_simples());
            let admin = banco::conectar(&base).await.expect("conecta no PostgreSQL");
            sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema}")))
                .execute(&admin)
                .await
                .expect("cria schema");
            admin.close().await;
            let separador = if base.contains('?') { '&' } else { '?' };
            format!("{base}{separador}options=-c%20search_path%3D{schema}")
        }
        Err(_) => {
            let pasta = std::env::temp_dir().join("credito-certo-testes");
            std::fs::create_dir_all(&pasta).expect("pasta temporária");
            let arquivo = pasta.join(format!("{}.db", uuid_simples()));
            // "sqlite:C:/..." e não "sqlite://C:/...": com as duas barras, a letra do
            // disco viraria o "host" da URL.
            format!(
                "sqlite:{}?mode=rwc",
                arquivo.display().to_string().replace('\\', "/")
            )
        }
    }
}

fn uuid_simples() -> String {
    banco::novo_id().replace('-', "")
}

fn hoje() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2027-04-06T15:00:00Z")
        .expect("data")
        .with_timezone(&Utc)
}

async fn app() -> App {
    let url = url_do_banco().await;
    let pool = banco::conectar(&url).await.expect("conecta");
    banco::migrar(&pool).await.expect("migra");
    let relogio = Arc::new(RelogioManual::em(hoje()));
    let dyn_relogio: Arc<dyn Relogio> = relogio.clone();
    let estado = Estado::novo(pool, dyn_relogio, Config::de_teste(url));
    assert!(demo::semear(&estado).await.expect("semeia"));
    App {
        rotas: rotas(estado.clone()),
        relogio,
        estado,
        cookies: HashMap::new(),
    }
}

impl App {
    async fn mandar(
        &mut self,
        metodo: Method,
        caminho: &str,
        tipo: Option<String>,
        corpo: Body,
    ) -> Resposta {
        let mut req = Request::builder().method(metodo.clone()).uri(caminho);
        if !self.cookies.is_empty() {
            let cookies: Vec<String> = self
                .cookies
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect();
            req = req.header(header::COOKIE, cookies.join("; "));
        }
        if metodo != Method::GET
            && let Some(x) = self.cookies.get("CC_XSRF")
        {
            req = req.header("x-xsrf-token", x);
        }
        if let Some(t) = tipo {
            req = req.header(header::CONTENT_TYPE, t);
        }
        let resposta = self
            .rotas
            .clone()
            .oneshot(req.body(corpo).expect("req"))
            .await
            .expect("responde");
        for c in resposta.headers().get_all(header::SET_COOKIE) {
            let texto = c.to_str().expect("cookie ascii");
            let (par, resto) = texto.split_once(';').unwrap_or((texto, ""));
            let (nome, valor) = par.split_once('=').expect("nome=valor");
            if resto.contains("Max-Age=0") {
                self.cookies.remove(nome);
            } else {
                self.cookies.insert(nome.to_string(), valor.to_string());
            }
        }
        let status = resposta.status();
        let tipo = resposta
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let corpo = resposta
            .into_body()
            .collect()
            .await
            .expect("corpo")
            .to_bytes()
            .to_vec();
        Resposta {
            status,
            tipo,
            corpo,
        }
    }

    async fn get(&mut self, caminho: &str) -> Resposta {
        self.mandar(Method::GET, caminho, None, Body::empty()).await
    }

    async fn json(&mut self, metodo: Method, caminho: &str, corpo: Value) -> Resposta {
        self.mandar(
            metodo,
            caminho,
            Some("application/json".into()),
            Body::from(corpo.to_string()),
        )
        .await
    }

    async fn csrf(&mut self) {
        let r = self.get("/api/csrf").await;
        assert_eq!(r.status, StatusCode::OK);
        assert!(self.cookies.contains_key("CC_XSRF"));
    }

    async fn entrar_demo(&mut self, papel: &str) {
        self.csrf().await;
        let r = self
            .json(Method::POST, "/api/demo/entrar", json!({ "papel": papel }))
            .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.json());
        assert!(self.cookies.contains_key("CC_SESSAO"));
    }

    async fn enviar(&mut self, arquivos: &[(&str, Vec<u8>)]) -> Resposta {
        let fronteira = "----credito-certo-teste";
        let mut corpo = Vec::new();
        for (nome, conteudo) in arquivos {
            corpo.extend_from_slice(
                format!("--{fronteira}\r\nContent-Disposition: form-data; name=\"arquivos\"; filename=\"{nome}\"\r\nContent-Type: application/octet-stream\r\n\r\n")
                    .as_bytes(),
            );
            corpo.extend_from_slice(conteudo);
            corpo.extend_from_slice(b"\r\n");
        }
        corpo.extend_from_slice(format!("--{fronteira}--\r\n").as_bytes());
        self.mandar(
            Method::POST,
            "/api/notas",
            Some(format!("multipart/form-data; boundary={fronteira}")),
            Body::from(corpo),
        )
        .await
    }

    async fn pendencia_de(&mut self, fornecedor: &str, estado: &str) -> Value {
        let lista = self.get("/api/pendencias").await.json();
        lista
            .as_array()
            .expect("lista")
            .iter()
            .find(|c| {
                c["fornecedor"]["nome"]
                    .as_str()
                    .is_some_and(|n| n.contains(fornecedor))
                    && c["estado"] == estado
            })
            .cloned()
            .unwrap_or_else(|| panic!("sem pendência {estado} de {fornecedor}"))
    }
}

#[tokio::test]
async fn demonstracao_conta_a_historia_certa() {
    let mut app = app().await;
    app.entrar_demo("dono").await;

    let eu = app.get("/api/eu").await.json();
    assert_eq!(eu["empresa"]["nome"], "Padaria Trigo Bom Ltda");
    assert_eq!(eu["hoje"], "2027-04-06");

    let p = app.get("/api/painel").await.json();
    assert_eq!(p["mes"], "2027-03", "abre no último mês com notas");
    assert_eq!(
        p["meses"],
        json!(["2026-12", "2027-01", "2027-02", "2027-03"])
    );
    let pend = &p["pendencias"];
    assert_eq!(pend["abertas"], 3, "{pend}");
    assert_eq!(pend["cobradas"], 1);
    assert_eq!(
        pend["atrasadas"], 1,
        "Vale Verde foi cobrado em 20/03 e não respondeu"
    );
    assert_eq!(pend["resolvidas"], 1);
    assert_eq!(pend["descartadas"], 1);
    assert_ne!(pend["recuperado"], "0");

    // Dezembro de 2026 é ano de teste: compra sem crédito.
    let dez = app.get("/api/painel?mes=2026-12").await.json();
    assert_eq!(dez["totais"]["apropriavel"], "0");
    assert_ne!(dez["totais"]["sem_direito"], "0");

    let destaque = &p["destaque"];
    assert_eq!(destaque["etiqueta"], "Distribuidora Grão Fino Ltda");
    assert_eq!(destaque["de_verdade"], "Moinho Serra Azul S.A.");

    let c = app.get("/api/comparador").await.json();
    assert_eq!(c["invertidos"], 2, "farinha e saco de papel");
}

#[tokio::test]
async fn sem_sessao_e_401_e_sem_token_csrf_e_403() {
    let mut app = app().await;
    assert_eq!(
        app.get("/api/painel").await.status,
        StatusCode::UNAUTHORIZED
    );
    // POST sem o cabeçalho anti-CSRF
    let r = app.json(Method::POST, "/api/demo/entrar", json!({})).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(r.json()["codigo"], "csrf");
    // Origem de outro site também não passa, mesmo com o token.
    app.csrf().await;
    let x = app.cookies["CC_XSRF"].clone();
    let req = Request::builder()
        .method(Method::POST)
        .uri("/api/demo/entrar")
        .header(header::COOKIE, format!("CC_XSRF={x}"))
        .header("x-xsrf-token", &x)
        .header(header::ORIGIN, "https://site-malicioso.example")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("{}"))
        .expect("req");
    let r = app.rotas.clone().oneshot(req).await.expect("resp");
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        app.get("/api/nao-existe").await.status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn login_com_senha_e_bloqueio_depois_de_cinco_erros() {
    let mut app = app().await;
    app.csrf().await;
    for _ in 0..5 {
        let r = app
            .json(
                Method::POST,
                "/api/entrar",
                json!({ "email": "rita@trigobom.example", "senha": "chute" }),
            )
            .await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    }
    let r = app
        .json(
            Method::POST,
            "/api/entrar",
            json!({ "email": "rita@trigobom.example", "senha": demo::SENHA }),
        )
        .await;
    assert_eq!(
        r.status,
        StatusCode::TOO_MANY_REQUESTS,
        "bloqueado mesmo com a senha certa"
    );

    // Outro e-mail não foi afetado, e e-mail com maiúscula e espaço é o mesmo.
    let r = app
        .json(
            Method::POST,
            "/api/entrar",
            json!({ "email": "  Caio@TrigoBom.example ", "senha": demo::SENHA }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(app.get("/api/eu").await.json()["papel"], "compras");

    // 15 minutos depois a Rita entra.
    app.relogio.avancar(Duration::minutes(16));
    let r = app
        .json(
            Method::POST,
            "/api/entrar",
            json!({ "email": "rita@trigobom.example", "senha": demo::SENHA }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);

    // E sair apaga a sessão.
    assert_eq!(
        app.json(Method::POST, "/api/sair", json!({})).await.status,
        StatusCode::OK
    );
    assert_eq!(app.get("/api/eu").await.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn nota_corrigida_fecha_a_pendencia_e_reimportar_nao_duplica() {
    let mut app = app().await;
    app.entrar_demo("compras").await;
    let antes = app.pendencia_de("Atacadão", "aberta").await;
    assert!(
        antes["problemas"][0]
            .as_str()
            .is_some_and(|p| p.contains("sem CBS/IBS"))
    );

    let xml = app.get("/api/exemplos/nota-corrigida-atacadao.xml").await;
    assert_eq!(xml.status, StatusCode::OK);
    let r = app.enviar(&[("corrigida.xml", xml.corpo.clone())]).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.json());
    let resultado = &r.json()[0];
    assert_eq!(resultado["situacao"], "importada");
    assert_eq!(resultado["resolveu"], "NF-e nº 50997");

    let caso = app
        .get(&format!(
            "/api/pendencias/{}",
            antes["id"].as_str().expect("id")
        ))
        .await
        .json();
    assert_eq!(caso["estado"], "resolvida");
    assert_ne!(caso["recuperado"], "0");
    assert!(
        caso["eventos"]
            .as_array()
            .expect("eventos")
            .iter()
            .any(|e| e["tipo"] == "caso_resolvido")
    );

    // A original passa a ser "substituída" e não conta mais.
    let original = app
        .get(&format!(
            "/api/notas/{}",
            antes["nota_id"].as_str().expect("id")
        ))
        .await
        .json();
    assert_eq!(original["situacao"], "substituida");
    assert_eq!(original["travado"], "0");

    let de_novo = app.enviar(&[("de-novo.xml", xml.corpo)]).await.json();
    assert_eq!(de_novo[0]["situacao"], "duplicada");
}

#[tokio::test]
async fn zip_do_contador_importa_cada_nota_separada() {
    let mut app = app().await;
    app.entrar_demo("compras").await;
    let zip = app.get("/api/exemplos/lote-do-contador.zip").await;
    assert_eq!(zip.tipo, "application/zip");
    let r = app.enviar(&[("lote.zip", zip.corpo)]).await.json();
    let lista = r.as_array().expect("lista");
    assert_eq!(lista.len(), 3);
    assert!(lista.iter().all(|x| x["situacao"] == "importada"));
    let com_erro = lista
        .iter()
        .find(|x| {
            x["arquivo"]
                .as_str()
                .is_some_and(|a| a.contains("grao-fino"))
        })
        .expect("achou");
    assert_eq!(com_erro["travas"], 1);
    assert!(lista.iter().any(|x| !x["resolveu"].is_null()));
}

#[tokio::test]
async fn arquivo_ruim_e_recusado_sem_derrubar_o_lote() {
    let mut app = app().await;
    app.entrar_demo("compras").await;
    let xxe = br#"<?xml version="1.0"?><!DOCTYPE nfeProc [<!ENTITY x SYSTEM "file:///etc/passwd">]><nfeProc>&x;</nfeProc>"#.to_vec();
    let boa = app.get("/api/exemplos/nota-certa-moinho.xml").await.corpo;
    let r = app
        .enviar(&[
            ("ataque.xml", xxe),
            ("planilha.xml", b"isto nao e xml".to_vec()),
            ("latin1.xml", vec![0xC7, 0xE3]),
            ("boa.xml", boa),
        ])
        .await
        .json();
    let lista = r.as_array().expect("lista");
    assert_eq!(lista[0]["situacao"], "recusada");
    assert!(
        lista[0]["mensagem"]
            .as_str()
            .is_some_and(|m| m.contains("DOCTYPE"))
    );
    assert_eq!(lista[1]["situacao"], "recusada");
    assert!(
        lista[2]["mensagem"]
            .as_str()
            .is_some_and(|m| m.contains("UTF-8"))
    );
    assert_eq!(lista[3]["situacao"], "importada");
    assert_eq!(lista[3]["travas"], 0);
}

#[tokio::test]
async fn contador_ve_e_exporta_mas_nao_importa() {
    let mut app = app().await;
    app.entrar_demo("contador").await;
    let r = app.enviar(&[("x.xml", b"<a/>".to_vec())]).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let csv = app.get("/api/relatorios/creditos.csv?mes=2027-03").await;
    assert_eq!(csv.status, StatusCode::OK);
    assert!(csv.tipo.starts_with("text/csv"));
    let texto = String::from_utf8(csv.corpo).expect("utf8");
    assert!(texto.starts_with('\u{feff}'));
    assert!(texto.contains("Moinho Serra Azul S.A.;"));
    assert!(texto.contains("Apropriável"));
    assert!(texto.contains("Travado"));
    assert_eq!(
        app.get("/api/relatorios/creditos.csv?mes=marco")
            .await
            .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[tokio::test]
async fn cobrar_tem_intervalo_e_descartar_e_so_do_dono_com_motivo() {
    let mut app = app().await;
    app.entrar_demo("compras").await;
    let caso = app.pendencia_de("Chama Gás", "aberta").await;
    let id = caso["id"].as_str().expect("id").to_string();

    let r = app
        .json(
            Method::POST,
            &format!("/api/pendencias/{id}/cobrar"),
            json!({}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let detalhe = r.json();
    assert_eq!(detalhe["estado"], "cobrada");
    assert!(
        detalhe["carta"]
            .as_str()
            .is_some_and(|c| c.contains("Nota emitida para outro CNPJ"))
    );
    assert_eq!(detalhe["pode_descartar"], false);

    let r = app
        .json(
            Method::POST,
            &format!("/api/pendencias/{id}/cobrar"),
            json!({}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    app.relogio.avancar(Duration::hours(25));
    // A sessão dura 8 horas: entra de novo no dia seguinte.
    app.entrar_demo("compras").await;
    let r = app
        .json(
            Method::POST,
            &format!("/api/pendencias/{id}/cobrar"),
            json!({}),
        )
        .await;
    assert_eq!(r.json()["cobrancas"], 2);

    let r = app
        .json(
            Method::POST,
            &format!("/api/pendencias/{id}/descartar"),
            json!({ "motivo": "Não vale a pena cobrar" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);

    app.entrar_demo("dono").await;
    let r = app
        .json(
            Method::POST,
            &format!("/api/pendencias/{id}/descartar"),
            json!({ "motivo": "ok" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let r = app
        .json(
            Method::POST,
            &format!("/api/pendencias/{id}/descartar"),
            json!({ "motivo": "Filial fechou; o crédito ficou com ela" }),
        )
        .await;
    assert_eq!(r.json()["estado"], "descartada");
    let r = app
        .json(
            Method::POST,
            &format!("/api/pendencias/{id}/cobrar"),
            json!({}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "caso encerrado não volta");
}

#[tokio::test]
async fn sessao_expira_em_oito_horas() {
    let mut app = app().await;
    app.entrar_demo("dono").await;
    app.relogio.avancar(Duration::hours(7));
    assert_eq!(app.get("/api/eu").await.status, StatusCode::OK);
    app.relogio
        .avancar(Duration::hours(1) + Duration::seconds(1));
    assert_eq!(app.get("/api/eu").await.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn uma_empresa_nao_ve_a_nota_da_outra() {
    let mut app = app().await;
    app.entrar_demo("dono").await;
    let notas = app.get("/api/notas").await.json();
    let uma = notas[0]["id"].as_str().expect("id").to_string();

    // Outra empresa, com outro usuário.
    let agora = banco::instante(hoje());
    let hash = servidor::contas::hash_senha("outra-senha-boa").expect("hash");
    let b = &app.estado.banco;
    sqlx::query("INSERT INTO empresas (id, nome, cnpj, criada_em) VALUES ($1, $2, $3, $4)")
        .bind("emp-b")
        .bind("Mercado Outro Ltda")
        .bind(
            dominio::documento::Cnpj::com_digitos("OUTRAEMP0001")
                .expect("ok")
                .como_str(),
        )
        .bind(&agora)
        .execute(b)
        .await
        .expect("empresa");
    sqlx::query("INSERT INTO usuarios (id, empresa_id, nome, email, senha_hash, papel, criado_em) VALUES ($1, $2, $3, $4, $5, $6, $7)")
        .bind("usr-b")
        .bind("emp-b")
        .bind("Bia")
        .bind("bia@mercadooutro.example")
        .bind(&hash)
        .bind("dono")
        .bind(&agora)
        .execute(b)
        .await
        .expect("usuário");

    let mut outra = App {
        rotas: app.rotas.clone(),
        relogio: app.relogio.clone(),
        estado: app.estado.clone(),
        cookies: HashMap::new(),
    };
    outra.csrf().await;
    let r = outra
        .json(
            Method::POST,
            "/api/entrar",
            json!({ "email": "bia@mercadooutro.example", "senha": "outra-senha-boa" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(outra.get("/api/notas").await.json(), json!([]));
    assert_eq!(
        outra.get(&format!("/api/notas/{uma}")).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        outra.get(&format!("/api/notas/{uma}/xml")).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(outra.get("/api/pendencias").await.json(), json!([]));
}

#[tokio::test]
async fn marcar_uso_pessoal_tira_o_credito_na_hora() {
    let mut app = app().await;
    app.entrar_demo("compras").await;
    let notas = app
        .get("/api/notas?mes=2027-03&fornecedor=MOINHOSA")
        .await
        .json();
    let id = notas[0]["id"].as_str().expect("id").to_string();
    assert_ne!(notas[0]["apropriavel"], "0");

    let r = app
        .json(
            Method::PUT,
            &format!("/api/notas/{id}/itens/1/categoria"),
            json!({ "categoria": "uso_pessoal" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let n = r.json();
    assert_eq!(n["apropriavel"], "0");
    assert_eq!(
        n["credito"]["itens"][0]["situacao"]["motivo"],
        "uso_pessoal"
    );

    let r = app
        .json(
            Method::PUT,
            &format!("/api/notas/{id}/itens/1/categoria"),
            json!({ "categoria": "insumo" }),
        )
        .await;
    assert_ne!(r.json()["apropriavel"], "0");
    let r = app
        .json(
            Method::PUT,
            &format!("/api/notas/{id}/itens/9/categoria"),
            json!({ "categoria": "insumo" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn simulador_e_regras_sao_publicos() {
    let mut app = app().await;
    let r = app
        .get("/api/simulador?faturamento=100000&b2b=90&das=7,3&parcela=15.5&compras=60000")
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.json());
    let s = r.json();
    assert_eq!(s["aliquota_cheia"], "10.5");
    assert_eq!(s["recomendacao"], "hibrido_pode_compensar");
    assert_eq!(
        app.get("/api/simulador?faturamento=abc&b2b=1&das=1")
            .await
            .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    let regras = app.get("/api/regras").await.json();
    assert_eq!(regras["codigos"].as_array().expect("lista").len(), 16);
    assert_eq!(regras["vigencias"][1]["cbs"], "10.4");
}
