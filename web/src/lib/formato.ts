/**
 * Formatação para a tela, em português do Brasil.
 *
 * Dinheiro chega da API como texto decimal ("1234.5") e é formatado mexendo
 * nos dígitos do texto, sem passar por float: "0.1 + 0.2" nunca aparece aqui.
 */

/** Separa "−1234.565" em sinal, parte inteira e parte decimal. */
function partes(valor: string) {
  const texto = valor.trim();
  const negativo = texto.startsWith("-");
  const [inteira = "0", decimal = ""] = texto.replace(/^[-+]/, "").split(".");
  return { negativo, inteira: inteira.replace(/^0+(?=\d)/, "") || "0", decimal };
}

/** Arredonda o texto decimal para `casas` casas (metade para longe do zero, como o domínio). */
export function arredondar(valor: string, casas: number) {
  const { negativo, inteira, decimal } = partes(valor);
  const completo = (decimal + "0".repeat(casas + 1)).slice(0, casas + 1);
  let digitos = (inteira + completo.slice(0, casas)).split("").map(Number);
  if (Number(completo[casas]) >= 5) {
    let i = digitos.length - 1;
    while (i >= 0) {
      if (digitos[i] < 9) {
        digitos[i] += 1;
        break;
      }
      digitos[i] = 0;
      i -= 1;
    }
    if (i < 0) digitos = [1, ...digitos];
  }
  const texto = digitos.join("");
  const corte = texto.length - casas;
  const int = texto.slice(0, corte).replace(/^0+(?=\d)/, "") || "0";
  const dec = texto.slice(corte);
  const zero = /^0+$/.test(int + dec);
  return { negativo: negativo && !zero, inteira: int, decimal: dec };
}

function agrupar(inteira: string) {
  return inteira.replace(/\B(?=(\d{3})+(?!\d))/g, ".");
}

/** "1234.5" → "R$ 1.234,50" */
export function brl(valor: string | null | undefined, casas = 2) {
  if (valor == null || valor === "") return "—";
  const { negativo, inteira, decimal } = arredondar(valor, casas);
  return `${negativo ? "−" : ""}R$ ${agrupar(inteira)}${casas ? "," + decimal : ""}`;
}

/** Igual a `brl`, sem o "R$". */
export function numero(valor: string, casas = 2) {
  const { negativo, inteira, decimal } = arredondar(valor, casas);
  return `${negativo ? "−" : ""}${agrupar(inteira)}${casas ? "," + decimal : ""}`;
}

/** "10.4" → "10,4%"; "5.5122" → "5,51%". */
export function pct(valor: string, casas = 2) {
  const { negativo, inteira, decimal } = arredondar(valor, casas);
  const dec = decimal.replace(/0+$/, "");
  return `${negativo ? "−" : ""}${agrupar(inteira)}${dec ? "," + dec : ""}%`;
}

/** Quantidade sem zeros sobrando: "20.0000" → "20"; "2.5" → "2,5". */
export function qtd(valor: string) {
  const { inteira, decimal } = partes(valor);
  const dec = decimal.replace(/0+$/, "");
  return `${agrupar(inteira)}${dec ? "," + dec : ""}`;
}

/** É zero? (texto decimal) */
export function zero(valor: string | null | undefined) {
  return !valor || /^[-+]?0*(\.0*)?$/.test(valor.trim());
}

/** "TRIGOBOM000177" → "TR.IGO.BOM/0001-77" (vale para o CNPJ alfanumérico). */
export function cnpj(valor: string) {
  const v = valor.replace(/[^0-9A-Za-z]/g, "").toUpperCase();
  if (v.length !== 14) return valor;
  return `${v.slice(0, 2)}.${v.slice(2, 5)}.${v.slice(5, 8)}/${v.slice(8, 12)}-${v.slice(12)}`;
}

/** Chave de acesso em blocos de 4, como na DANFE. */
export function chave(valor: string) {
  return valor.replace(/(.{4})(?=.)/g, "$1 ");
}

const MESES = ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"];

/** "2027-03" → "março de 2027" */
export function mesLongo(mes: string) {
  const [ano, m] = mes.split("-");
  return `${MESES[Number(m) - 1] ?? m} de ${ano}`;
}

/** "2027-03" → "mar/27" */
export function mesCurto(mes: string) {
  const [ano, m] = mes.split("-");
  return `${(MESES[Number(m) - 1] ?? m).slice(0, 3)}/${ano.slice(2)}`;
}

/** Data de emissão (já vem no fuso de quem emitiu): "2027-03-12T07:50:00-03:00" → "12/03/2027". */
export function data(valor: string) {
  const [a, m, d] = valor.slice(0, 10).split("-");
  return `${d}/${m}/${a}`;
}

const fusoBrasilia = new Intl.DateTimeFormat("pt-BR", {
  timeZone: "America/Sao_Paulo",
  day: "2-digit",
  month: "2-digit",
  year: "numeric",
  hour: "2-digit",
  minute: "2-digit",
});

/** Instante em UTC mostrado no horário de Brasília: "12/03/2027, 10:00". */
export function quando(valor: string) {
  return fusoBrasilia.format(new Date(valor));
}

/** "1 dia", "3 dias" */
export function dias(n: number) {
  return `${n} ${n === 1 ? "dia" : "dias"}`;
}

/** "1 nota", "3 notas" */
export function plural(n: number, um: string, varios: string) {
  return `${n} ${n === 1 ? um : varios}`;
}

/**
 * Soma textos decimais sem float: escala tudo para inteiro (BigInt) com
 * `casas` casas, soma e volta para texto. "0.1" + "0.2" dá "0.3" mesmo.
 */
export function somar(valores: (string | null | undefined)[], casas = 4) {
  const escala = BigInt(10) ** BigInt(casas);
  let total = BigInt(0);
  for (const v of valores) {
    if (!v) continue;
    const { negativo, inteira, decimal } = arredondar(v, casas);
    const n = BigInt(inteira) * escala + BigInt(decimal || "0");
    total += negativo ? -n : n;
  }
  const negativo = total < BigInt(0);
  const abs = negativo ? -total : total;
  const dec = (abs % escala).toString().padStart(casas, "0");
  return `${negativo ? "-" : ""}${abs / escala}${casas ? "." + dec : ""}`;
}
