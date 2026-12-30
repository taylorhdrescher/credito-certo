# Crédito Certo · cada nota de compra vira crédito. Ou vira prejuízo.

A CBS começa em **1º de janeiro de 2027**, e cada nota de compra passa a valer crédito para a
empresa. O Crédito Certo lê os **XML das notas de compra** (um a um ou no ZIP do contador), calcula o
crédito de CBS e IBS **item por item**, avisa qual nota vai **travar** o crédito, escreve a **carta de
correção** para o fornecedor e mostra quem vende mais barato **de verdade**, descontando o crédito
que cada nota devolve.

Feito em **Rust** (API: domínio puro, leitor de NF-e e servidor HTTP) e **Next.js 16 + React 19**
(site).

![Página inicial: a nota sendo conferida, com um item travado e a carta ao fornecedor](docs/telas/01-inicio.jpg)

## A dor que ele resolve

- O Senado fixou a alíquota de referência da CBS em **10,5%** para 2027 (Resolução 61/2026). Na
  nota fiscal ela sai com **10,4%**, porque o IBS fica com 0,1% em 2027 e 2028
  ([COAD](https://www.coad.com.br/home/noticias-detalhe/141039/senado-federal-fixa-a-aliquota-de-referencia-da-cbs-em-105-para-o-ano-de-2027),
  [Reforma Tributária: tabela de 10,4%](https://www.reformatributaria.com/documentos-fiscais/tabela-aliquota-cbs-2027-nota-fiscal/)).
- **PIS e Cofins acabam** em janeiro de 2027
  ([BPMoney](https://bpmoney.com.br/economia/reforma-tributaria-o-que-muda-para-as-pequenas-empresas-ja-em-janeiro-de-2027/)).
- **Nota com erro ou informação incompleta pode impedir o uso do crédito**
  ([Monitor Mercantil](https://monitormercantil.com.br/empresas-tem-dificuldade-para-aproveitar-creditos-tributarios/)).
- **Fornecedor do Simples transfere menos crédito**; quem está no regime regular ou no Simples
  híbrido transfere o crédito cheio
  ([Fenacon](https://fenacon.org.br/reforma-tributaria/da-guia-unica-ao-credito-tributario-a-encruzilhada-dos-pequenos-negocios-na-reforma-tributaria/),
  [Agência Sebrae](https://agenciasebrae.com.br/economia-e-politica/reforma-tributaria-pode-afetar-relacao-dos-pequenos-negocios-com-fornecedores-da-industria-e-do-comercio/)).
  Por isso o fornecedor que gera mais crédito pode ganhar a venda **mesmo cobrando mais caro**
  ([CNN Brasil](https://www.cnnbrasil.com.br/economia/negocios/como-a-reforma-tributaria-impacta-a-competitividade-dos-pequenos-negocios/)).

Na pequena empresa ninguém confere a nota de compra item por item. Em 2027, o erro que passar
batido é dinheiro que não volta.

## Como funciona

A demonstração é a **Padaria Trigo Bom** (fictícia), em 06/04/2027, com quatro meses de notas de
nove fornecedores. Cada fornecedor está ali para mostrar uma situação: crédito cheio, Simples que
parece barato, Simples híbrido, valor de CBS errado cobrado e sem resposta, alíquota de teste de
2026 esquecida no sistema, nota emitida para a filial, XML sem protocolo, MEI com alíquota zero e
fornecedor que fechou.

| Tela | O que faz |
|------|-----------|
| **Painel** | Crédito do mês, o que está travado e o que foi perdido; gráfico mês a mês; a fila de quem cobrar primeiro (atrasados na frente); o insumo em que a etiqueta engana |
| **Notas** | Arraste XML ou ZIP. Cada arquivo volta com o resultado dele; nota repetida não conta duas vezes; arquivo ruim não derruba o lote |
| **Nota** | Vista no estilo DANFE: crédito por item (apropriável, travado ou sem direito), o que está errado e o uso de cada item (insumo, revenda ou uso pessoal) |
| **Pendências** | Quadro por estado (aberta, cobrada, resolvida, descartada), carta pronta para copiar, histórico de quem fez o quê |
| **Fornecedores** | Comparador por insumo (mesmo NCM e unidade): troque a régua entre etiqueta e custo efetivo e veja a ordem mudar |
| **Simulador** | Para quem vende: Simples puro ou Simples híbrido? Também está aberto, sem login |
| **Regras** | A tabela de alíquotas por vigência e as 16 conferências |

![Painel do mês](docs/telas/03-painel.jpg)

### As 16 conferências

Cada nota passa por todas. **Trava** segura o crédito até o fornecedor corrigir; **alerta** só
avisa.

- **Da nota inteira:** XML sem protocolo de autorização, nota não autorizada, chave de acesso
  inválida ou que não bate com a nota, CNPJ do fornecedor inválido, nota emitida para outro CNPJ (a
  filial, por exemplo) e total de CBS/IBS diferente da soma dos itens.
- **De cada item:** item sem CBS/IBS destacados, alíquota de teste de 2026 numa nota de 2027,
  alíquota diferente da vigente, valor do tributo que não fecha com a base, redução sem o
  percentual, base maior que o valor do item, CST desconhecido, NCM inválido e data sem alíquota
  conhecida.

![Uma nota travada: o óleo saiu sem CBS/IBS](docs/telas/04-nota.jpg)

### A pendência fecha sozinha

Nota com trava abre uma pendência com a **carta pronta** ("recebemos a NF-e nº..., encontramos...,
pedimos..."). Quem cuida das compras registra a cobrança (no máximo uma a cada 24 horas). Cobrada
há mais de 7 dias sem resposta, fica **atrasada** e sobe na fila. Quando o fornecedor manda a nota
corrigida, com a referência à original (`refNFe`), basta importar: o sistema confere se veio do
mesmo fornecedor e sem trava, fecha a pendência e passa a contar o crédito só na nota nova. Só a
dona pode **desistir** de um crédito, e com motivo escrito.

![Pendências por estado](docs/telas/05-pendencias.jpg)

![A carta para o fornecedor](docs/telas/06-carta.jpg)

### O preço da etiqueta mente

**Custo efetivo = preço − crédito que a nota devolve.** Na padaria, a farinha da Grão Fino (Simples)
custa menos na etiqueta, mas destaca 0,54% de tributo; a do Moinho (regime normal) destaca 10,5% e
sai mais barata de verdade. O comparador agrupa por NCM e unidade, só com compras de 2027 (antes não
havia crédito), e mostra quanto teria sido economizado comprando sempre do primeiro.

![Comparador de fornecedores](docs/telas/07-fornecedores.jpg)

![Simulador: Simples ou híbrido](docs/telas/08-simulador.jpg)

### Três papéis

| Papel | Pode |
|-------|------|
| **Dona** | tudo, inclusive desistir de um crédito |
| **Compras** | importar notas, marcar o uso dos itens, cobrar fornecedores |
| **Contador** | ver tudo e baixar o CSV do mês (separador `;` e vírgula decimal, abre direto no Excel) |

Quem decide é a API (`Papel::pode` no domínio); o site só esconde os botões.

## Rodar no seu computador

Precisa de [Rust](https://rustup.rs) e [Node.js 24](https://nodejs.org).

```bash
# 1. API (porta 8094). Cria o SQLite em api/data e a padaria de demonstração.
cd api
cargo run -p servidor

# 2. Site (porta 3104), em outro terminal
cd web
npm ci
npm run dev
```

Abra <http://localhost:3104> e entre como **Dona**, **Compras** ou **Contador**. Também dá para
entrar com senha: `rita@trigobom.example` / `demo-credito-certo`.

Sem XML à mão? Na tela **Notas** há arquivos de exemplo para baixar e soltar, entre eles a nota
corrigida que fecha uma das pendências. Também dá para gravá-los numa pasta:
`cargo run -p servidor -- exemplos ./exemplos`.

| Variável | Padrão | Para quê |
|----------|--------|----------|
| `CC_PORTA` | `8094` | porta da API |
| `CC_BANCO` | `sqlite://data/credito-certo.db?mode=rwc` | SQLite no PC, `postgres://...` em produção |
| `CC_DEMO` | ligado no SQLite | cria a padaria de demonstração |
| `CC_HOJE` | `2027-04-06` na demo | "hoje" da demonstração (`real` = relógio do PC) |
| `CC_COOKIE_SEGURO` | `0` | `1` em produção (cookie só por HTTPS) |
| `CC_ORIGEM_WEB` | `http://localhost:3104` | único site que pode mandar formulários |
| `API_URL` (site) | `http://localhost:8094` | para onde o Next.js repassa `/api` |

## Arquitetura

Monólito modular, em três crates Rust e um site:

```
api/crates/
  dominio/    regras puras, sem banco, sem HTTP e sem relógio do sistema
    dinheiro.rs      Dinheiro e Percentual em decimal exato, arredondamento por item
    documento.rs     CNPJ alfanumérico (2026) e chave de acesso, com dígitos verificadores
    tabela.rs        alíquotas com data de vigência
    verificacao.rs   as 16 conferências
    credito.rs       crédito por item: apropriável, travado ou sem direito (e por quê)
    caso.rs          a pendência e suas regras (cobrar, resolver, descartar, atraso)
    carta.rs         o texto da carta ao fornecedor
    fornecedor.rs    resumo por fornecedor
    comparador.rs    custo efetivo por insumo
    simulador.rs     Simples × Simples híbrido
    papel.rs         quem pode o quê
    relogio.rs       relógio injetado (o "hoje" da demo e dos testes)
  nfe/        lê e escreve o XML da NF-e (grupo IBSCBS da NT 2025.002)
  servidor/   API HTTP (axum) + banco (sqlx), um módulo por área
    plataforma/   config, banco, migrações, sessão, CSRF, erros
    notas.rs      importação XML/ZIP e telas de nota
    casos.rs      pendências
    painel.rs, fornecedores.rs, regras.rs, relatorios.rs, contas.rs, demo.rs
web/src/      Next.js: páginas em app/, peças em components/, formato e API em lib/
```

O domínio não sabe que existe banco nem HTTP: recebe dados e devolve decisões. O servidor carrega,
chama o domínio e grava. Por isso as regras fiscais são testadas sem subir nada.

### Destaques técnicos

- **Dinheiro em decimal exato** (`rust_decimal`), nunca `f64`. O arredondamento é por item e por
  parcela (CBS, IBS da UF, IBS do município), metade para longe do zero, como na nota. No site, o
  dinheiro chega como texto e é formatado mexendo nos dígitos; as somas usam `BigInt`.
- **Regras com vigência:** a nota é conferida com a tabela da data de emissão. Mudou a lei, muda uma
  linha da tabela; notas antigas continuam conferidas pela regra da época. 2026 é ano de teste e não
  gera crédito.
- **CNPJ alfanumérico** (IN RFB 2.229/2024), com o dígito verificador calculado em módulo 11 sobre o
  valor ASCII − 48 de cada caractere. Os CNPJs da demonstração formam palavras (`TR.IGO.BOM/0001-18`)
  para ninguém confundir com empresa de verdade.
- **Importação idempotente:** a mesma chave de acesso não entra duas vezes na mesma empresa
  (`UNIQUE` no banco, além da checagem antes).
- **Um SQL para dois bancos:** o driver `Any` do sqlx manda o mesmo texto para SQLite (no PC) e
  PostgreSQL (produção). Para funcionar nos dois, só `TEXT` e `BIGINT`, parâmetros `$1, $2...` e
  somas no Rust.
- **Relógio injetado:** o domínio nunca chama `Utc::now()`. Os testes avançam o tempo de mentira
  (sessão de 8 horas, intervalo de 24 horas entre cobranças, 7 dias para atrasar, 15 minutos de
  bloqueio no login) sem esperar.

### Segurança

- **XML hostil:** `DOCTYPE` é recusado (sem XXE nem "billion laughs"), só as 5 entidades padrão,
  limite de 5 MB por arquivo, 32 níveis de profundidade e quantidade de nós.
- **ZIP hostil:** no máximo 1.000 arquivos, 5 MB por XML descompactado e 60 MB no total (contra
  "zip bomb"); caminhos esquisitos dentro do ZIP não viram arquivo no disco.
- **Senha com Argon2id**, com um hash falso conferido quando o e-mail não existe (o tempo de resposta
  não entrega quem tem conta) e bloqueio de 15 minutos depois de 5 erros por e-mail.
- **Sessão em cookie `HttpOnly` + `SameSite=Lax`** (`CC_SESSAO`), com 8 horas de validade; o banco
  guarda só o SHA-256 do token.
- **CSRF:** todo pedido que altera algo precisa do token do cookie `CC_XSRF` repetido no cabeçalho
  `X-XSRF-TOKEN` e da origem certa.
- **Isolamento por empresa:** toda consulta filtra pela empresa da sessão; nota de outra empresa dá
  404, não 403 (nem confirma que existe).
- **CSV sem fórmula:** campo que começa com `=`, `+`, `-` ou `@` ganha um apóstrofo, para o Excel não
  executar nada.

## Testes

```bash
cd api && cargo test --workspace      # 89 testes Rust
cd web && npm test                    # 12 testes do site
```

- **Domínio (63):** dinheiro e arredondamento, CNPJ alfanumérico (com o exemplo oficial
  `12.ABC.345/01DE-35`), chave de acesso, cada uma das 16 conferências, crédito por item, regras da
  pendência, carta, comparador, simulador e papéis.
- **NF-e (13):** XML escrito e lido de volta, XML escrito à mão com prefixo, campo faltando com o
  caminho exato do erro, vírgula decimal recusada, ataque XXE recusado.
- **API de ponta a ponta (12):** a história da demonstração, 401 sem sessão e 403 sem token CSRF ou
  com origem de outro site, bloqueio depois de 5 senhas erradas, nota corrigida fechando a
  pendência, ZIP do contador, arquivos ruins no meio do lote, contador sem permissão de importar,
  intervalo entre cobranças, descarte só da dona e com motivo, sessão expirando, uma empresa sem
  ver a nota da outra e reclassificação de item.
- **Site (12):** formatação de dinheiro sem float, arredondamento igual ao do Rust, soma exata e a
  conta do comparador da página inicial.

No CI (GitHub Actions) os testes da API rodam duas vezes: no SQLite e num **PostgreSQL 17** de
verdade, cada teste no próprio schema. Também rodam `cargo fmt`, `clippy` com aviso virando erro,
lint, checagem de tipos e build do site.

## Números

- ~3.400 linhas no domínio, ~940 no leitor de NF-e, ~4.600 no servidor e ~3.600 no site
- 89 testes Rust + 12 do site
- 16 conferências por nota, 3 papéis, 9 fornecedores na demonstração

## Aviso

É um **projeto de portfólio** e uma **simulação**, baseada nas regras publicadas até dezembro de
2026 (Resolução do Senado 61/2026, LC 214/2025 e o leiaute simplificado do grupo IBSCBS). Regra
tributária muda e cada sistema arredonda de um jeito: **não substitui o contador**. Todas as
empresas, pessoas, CNPJs e e-mails da demonstração são fictícios, e os e-mails usam o domínio
reservado `.example`.

## Licença

[MIT](LICENSE)
