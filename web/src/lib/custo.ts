/**
 * A conta do comparador da página inicial, feita no navegador e em centavos
 * (números inteiros), para a pessoa mexer no controle e ver a ordem mudar.
 *
 * custo efetivo = preço − crédito que a nota dá
 *
 * É a mesma regra do comparador da API (lá em decimal exato, com as notas de
 * verdade); aqui é só a demonstração com dois fornecedores.
 */

export interface Proposta {
  id: string;
  nome: string;
  regime: string;
  /** Preço por unidade, em centavos. */
  preco: number;
  /** Quanto de CBS + IBS a nota destaca, em pontos-base (1040 = 10,40%). */
  aliquotaCredito: number;
}

export interface Calculo extends Proposta {
  credito: number;
  custoEfetivo: number;
}

/** Arredonda a divisão inteira metade para longe do zero. */
function dividirArredondando(a: number, b: number) {
  const q = Math.trunc(a / b);
  const resto = a - q * b;
  return Math.abs(resto) * 2 >= Math.abs(b) ? q + Math.sign(a) * Math.sign(b) : q;
}

export function calcular(p: Proposta): Calculo {
  const credito = dividirArredondando(p.preco * p.aliquotaCredito, 10_000);
  return { ...p, credito, custoEfetivo: p.preco - credito };
}

export type Ordem = "etiqueta" | "efetivo";

/** Ordena pela etiqueta (preço) ou pelo custo efetivo; empate fica com o nome. */
export function ordenar(propostas: Proposta[], ordem: Ordem): Calculo[] {
  const chave = (c: Calculo) => (ordem === "etiqueta" ? c.preco : c.custoEfetivo);
  return propostas.map(calcular).sort((a, b) => chave(a) - chave(b) || a.nome.localeCompare(b.nome));
}

/** A ordem muda quando se olha o crédito? */
export function inverte(propostas: Proposta[]) {
  const etiqueta = ordenar(propostas, "etiqueta")[0]?.id;
  const efetivo = ordenar(propostas, "efetivo")[0]?.id;
  return etiqueta !== efetivo;
}

/** Centavos → "R$ 1.234,56". */
export function centavos(valor: number) {
  const negativo = valor < 0;
  const abs = Math.abs(valor);
  const inteira = Math.trunc(abs / 100)
    .toString()
    .replace(/\B(?=(\d{3})+(?!\d))/g, ".");
  const dec = (abs % 100).toString().padStart(2, "0");
  return `${negativo ? "−" : ""}R$ ${inteira},${dec}`;
}
