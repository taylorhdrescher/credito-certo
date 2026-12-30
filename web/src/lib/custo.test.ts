import { describe, expect, it } from "vitest";
import { calcular, centavos, inverte, ordenar, type Proposta } from "./custo";

const moinho: Proposta = { id: "m", nome: "Moinho", regime: "Regime normal", preco: 9950, aliquotaCredito: 1050 };
const graoFino: Proposta = { id: "g", nome: "Grão Fino", regime: "Simples", preco: 9350, aliquotaCredito: 54 };

describe("custo efetivo", () => {
  it("desconta o crédito do preço", () => {
    const m = calcular(moinho);
    expect(m.credito).toBe(1045); // 99,50 × 10,5% = 10,4475 → 10,45
    expect(m.custoEfetivo).toBe(8905);
    expect(calcular(graoFino).custoEfetivo).toBe(9300);
  });

  it("o mais barato na etiqueta sai mais caro de verdade", () => {
    expect(ordenar([moinho, graoFino], "etiqueta")[0].id).toBe("g");
    expect(ordenar([moinho, graoFino], "efetivo")[0].id).toBe("m");
    expect(inverte([moinho, graoFino])).toBe(true);
  });

  it("com desconto grande o Simples volta a ganhar", () => {
    expect(inverte([moinho, { ...graoFino, preco: 8500 }])).toBe(false);
  });

  it("formata centavos", () => {
    expect(centavos(8905)).toBe("R$ 89,05");
    expect(centavos(123456789)).toBe("R$ 1.234.567,89");
    expect(centavos(-5)).toBe("−R$ 0,05");
  });
});
