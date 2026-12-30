import { describe, expect, it } from "vitest";
import { arredondar, brl, chave, cnpj, data, mesCurto, mesLongo, pct, qtd, zero } from "./formato";

describe("dinheiro sem float", () => {
  it("formata em real", () => {
    expect(brl("1234.5")).toBe("R$ 1.234,50");
    expect(brl("0")).toBe("R$ 0,00");
    expect(brl("1234567.891")).toBe("R$ 1.234.567,89");
    expect(brl("-42.24")).toBe("−R$ 42,24");
    expect(brl(null)).toBe("—");
  });

  it("arredonda metade para longe do zero, como o domínio em Rust", () => {
    expect(brl("0.005")).toBe("R$ 0,01");
    expect(brl("2.675")).toBe("R$ 2,68"); // em float daria 2,67
    expect(brl("9.995")).toBe("R$ 10,00");
    expect(brl("-0.004")).toBe("R$ 0,00");
    expect(arredondar("999.999", 2)).toEqual({ negativo: false, inteira: "1000", decimal: "00" });
  });

  it("mostra percentual sem zeros sobrando", () => {
    expect(pct("10.4")).toBe("10,4%");
    expect(pct("5.5122")).toBe("5,51%");
    expect(pct("10.0000")).toBe("10%");
    expect(qtd("20.0000")).toBe("20");
    expect(qtd("2.50")).toBe("2,5");
  });

  it("reconhece zero em qualquer escrita", () => {
    expect(zero("0")).toBe(true);
    expect(zero("0.00")).toBe(true);
    expect(zero("-0.0")).toBe(true);
    expect(zero("0.01")).toBe(false);
  });
});

describe("documentos e datas", () => {
  it("formata o CNPJ alfanumérico", () => {
    expect(cnpj("TRIGOBOM000177")).toBe("TR.IGO.BOM/0001-77");
    expect(cnpj("12ABC34501DE35")).toBe("12.ABC.345/01DE-35");
    expect(cnpj("123")).toBe("123");
  });

  it("separa a chave de acesso em blocos", () => {
    expect(chave("35270312345678000195550010000000011000000011")).toBe(
      "3527 0312 3456 7800 0195 5500 1000 0000 0110 0000 0011",
    );
  });

  it("escreve o mês e a data", () => {
    expect(mesLongo("2027-03")).toBe("março de 2027");
    expect(mesCurto("2026-12")).toBe("dez/26");
    expect(data("2027-03-12T07:50:00-03:00")).toBe("12/03/2027");
  });
});

describe("soma exata", () => {
  it("não sofre do 0,1 + 0,2 do float", async () => {
    const { somar } = await import("./formato");
    expect(somar(["0.1", "0.2"])).toBe("0.3000");
    expect(somar(["10.4", "0.05", "0.05"], 2)).toBe("10.50");
    expect(somar(["-1.25", "0.5", null], 2)).toBe("-0.75");
  });
});
