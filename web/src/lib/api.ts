/**
 * Chamadas à API feitas pelo navegador.
 *
 * Sempre para o próprio site (/api/...): o Next.js repassa para a API em Rust.
 * Todo pedido que altera algo leva o token anti-CSRF no cabeçalho
 * X-XSRF-TOKEN, copiado do cookie CC_XSRF. Um site malicioso não consegue ler
 * esse cookie, então não consegue forjar pedidos em nome de quem entrou.
 */

export class ApiError extends Error {
  constructor(
    public status: number,
    message: string,
    public codigo = "",
  ) {
    super(message);
  }
}

const COOKIE_CSRF = "CC_XSRF";

function lerCookie(nome: string) {
  const achado = document.cookie.split("; ").find((c) => c.startsWith(`${nome}=`));
  return achado ? decodeURIComponent(achado.slice(nome.length + 1)) : null;
}

async function tokenCsrf(novo = false) {
  const atual = novo ? null : lerCookie(COOKIE_CSRF);
  if (atual) return atual;
  await fetch("/api/csrf", { credentials: "same-origin" });
  return lerCookie(COOKIE_CSRF) ?? "";
}

/** Evento disparado depois de toda gravação que deu certo (o menu atualiza os contadores). */
export const GRAVOU = "credito-certo:gravou";

export async function api<T>(caminho: string, init: RequestInit = {}, tokenNovo = false): Promise<T> {
  const metodo = (init.method ?? "GET").toUpperCase();
  const headers = new Headers(init.headers);
  headers.set("Accept", "application/json");
  if (metodo !== "GET") headers.set("X-XSRF-TOKEN", await tokenCsrf(tokenNovo));

  let resposta: Response;
  try {
    resposta = await fetch(caminho, { ...init, method: metodo, headers, credentials: "same-origin", cache: "no-store" });
  } catch {
    throw new ApiError(0, "Sem conexão com o servidor. Confira se a API está rodando.");
  }

  if (!resposta.ok) {
    let detalhe = resposta.status === 401 ? "Sua sessão terminou. Entre de novo." : "Algo deu errado. Tente de novo.";
    let codigo = "";
    try {
      const corpo = await resposta.json();
      detalhe = corpo.erro ?? detalhe;
      codigo = corpo.codigo ?? "";
    } catch {
      // resposta sem corpo JSON (a API fora do ar, por exemplo)
      if (resposta.status >= 500) detalhe = "A API não respondeu. Ela está rodando na porta 8094?";
    }
    // Token CSRF vencido (a sessão mudou em outra aba): pega um novo e tenta mais uma vez.
    if (resposta.status === 403 && codigo === "csrf" && !tokenNovo) return api<T>(caminho, init, true);
    throw new ApiError(resposta.status, detalhe, codigo);
  }

  if (metodo !== "GET" && typeof window !== "undefined") window.dispatchEvent(new Event(GRAVOU));

  if (resposta.status === 204) return undefined as T;
  const texto = await resposta.text();
  return (texto ? JSON.parse(texto) : undefined) as T;
}

function comCorpo(metodo: string) {
  return <T>(caminho: string, corpo?: unknown) =>
    api<T>(caminho, {
      method: metodo,
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(corpo ?? {}),
    });
}

export const post = comCorpo("POST");
export const put = comCorpo("PUT");

/** Envia arquivos (XML ou ZIP) num formulário multipart. */
export function enviarArquivos<T>(caminho: string, arquivos: File[]) {
  const form = new FormData();
  for (const a of arquivos) form.append("arquivos", a, a.name);
  return api<T>(caminho, { method: "POST", body: form });
}

export function mensagem(e: unknown) {
  return e instanceof Error ? e.message : "Algo deu errado.";
}
