import type { Categoria, EstadoCaso, Papel, Regime, SituacaoItem, SituacaoNota } from "./tipos";

export const PAPEIS: Record<Papel, { nome: string; quem: string; faz: string }> = {
  dono: { nome: "Dona", quem: "Rita Albuquerque", faz: "vê tudo e decide o que descartar" },
  compras: { nome: "Compras", quem: "Caio Menezes", faz: "importa as notas e cobra os fornecedores" },
  contador: { nome: "Contador", quem: "Balanço Contabilidade", faz: "confere e exporta o crédito do mês" },
};

export const REGIMES: Record<Regime, string> = {
  simples_nacional: "Simples Nacional",
  simples_excesso_sublimite: "Simples (excesso de sublimite)",
  normal: "Regime normal",
  mei: "MEI",
};

export const SITUACOES_NOTA: Record<SituacaoNota, { nome: string; tom: Tom }> = {
  ok: { nome: "Crédito ok", tom: "credito" },
  travada: { nome: "Travada", tom: "trava" },
  sem_direito: { nome: "Sem crédito", tom: "neutro" },
  substituida: { nome: "Substituída", tom: "azul" },
};

export const ESTADOS: Record<EstadoCaso, { nome: string; tom: Tom; explica: string }> = {
  aberta: { nome: "Aberta", tom: "trava", explica: "Ninguém cobrou o fornecedor ainda." },
  cobrada: { nome: "Cobrada", tom: "alerta", explica: "Pedimos a correção e estamos esperando." },
  resolvida: { nome: "Resolvida", tom: "credito", explica: "A nota corrigida chegou e liberou o crédito." },
  descartada: { nome: "Descartada", tom: "neutro", explica: "A empresa decidiu não cobrar mais." },
};

export const CATEGORIAS: Record<Categoria, { nome: string; explica: string }> = {
  insumo: { nome: "Insumo", explica: "usado para produzir ou vender: dá crédito" },
  revenda: { nome: "Revenda", explica: "comprado para revender: dá crédito" },
  uso_pessoal: { nome: "Uso pessoal", explica: "não é da empresa: não dá crédito" },
};

export function situacaoItem(s: SituacaoItem): { nome: string; tom: Tom } {
  if (s.tipo === "apropriavel") return { nome: "Apropriável", tom: "credito" };
  if (s.tipo === "travado") return { nome: "Travado", tom: "trava" };
  const motivos = {
    antes_da_vigencia: "Antes de 2027",
    uso_pessoal: "Uso pessoal",
    sem_tributo: "Sem tributo",
    substituida: "Nota substituída",
  } as const;
  return { nome: motivos[s.motivo], tom: "neutro" };
}

export const EVENTOS: Record<string, string> = {
  nota_importada: "Nota importada",
  caso_aberto: "Pendência aberta",
  caso_cobrado: "Fornecedor cobrado",
  caso_resolvido: "Resolvida pela nota corrigida",
  caso_descartado: "Pendência descartada",
  item_marcado: "Item reclassificado",
};

export type Tom = "credito" | "trava" | "alerta" | "azul" | "neutro";

export const TONS: Record<Tom, string> = {
  credito: "bg-credito-suave text-credito",
  trava: "bg-trava-suave text-trava",
  alerta: "bg-alerta-suave text-alerta",
  azul: "bg-azul-suave text-azul",
  neutro: "bg-papel-2 text-tinta-2",
};

/** O mesmo que `Papel::pode` no domínio: só esconde botões; quem decide é a API. */
export type Acao = "importar" | "marcar" | "cobrar" | "descartar" | "exportar";

export function pode(papel: import("./tipos").Papel, acao: Acao) {
  if (papel === "dono") return true;
  if (papel === "compras") return acao !== "descartar";
  return acao === "exportar";
}
