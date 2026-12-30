"use client";

import { LayoutGroup, motion } from "motion/react";
import { useId, useMemo, useState } from "react";
import { centavos, inverte, ordenar, type Ordem, type Proposta } from "@/lib/custo";

/**
 * "Qual farinha sai mais barata?" — a pessoa mexe no preço do fornecedor do
 * Simples e troca a régua entre etiqueta e custo efetivo. Os cartões se
 * reordenam sozinhos (animação de layout) quando a resposta muda.
 */
const BASE: Proposta[] = [
  { id: "moinho", nome: "Moinho Serra Azul", regime: "Regime normal · destaca 10,5%", preco: 9950, aliquotaCredito: 1050 },
  { id: "grao", nome: "Distribuidora Grão Fino", regime: "Simples Nacional · destaca 0,54%", preco: 9350, aliquotaCredito: 54 },
  { id: "papel", nome: "Cerealista do Vale", regime: "Simples híbrido · destaca 10,5%", preco: 10200, aliquotaCredito: 1050 },
];

export function ComparadorVivo() {
  const [precoSimples, setPrecoSimples] = useState(9350);
  const [ordem, setOrdem] = useState<Ordem>("efetivo");
  const idControle = useId();

  const propostas = useMemo(() => BASE.map((p) => (p.id === "grao" ? { ...p, preco: precoSimples } : p)), [precoSimples]);
  const lista = ordenar(propostas, ordem);
  const vira = inverte(propostas);
  const maior = Math.max(...propostas.map((p) => p.preco));

  return (
    <div className="grid gap-8 lg:grid-cols-[minmax(0,1fr)_minmax(0,1.25fr)] items-start">
      <div className="space-y-6">
        <div>
          <label htmlFor={idControle} className="flex items-baseline justify-between text-sm">
            <span className="text-tinta-2">Preço da Grão Fino (Simples), saco de 25 kg</span>
            <span className="num font-mono text-lg font-semibold">{centavos(precoSimples)}</span>
          </label>
          <input
            id={idControle}
            type="range"
            min={8000}
            max={10000}
            step={10}
            value={precoSimples}
            onChange={(e) => setPrecoSimples(Number(e.target.value))}
            className="mt-3 w-full"
          />
          <div className="mt-1 flex justify-between font-mono text-[11px] text-tinta-3">
            <span>R$ 80,00</span>
            <span>R$ 100,00</span>
          </div>
        </div>

        <div role="radiogroup" aria-label="Ordenar por" className="inline-flex rounded-xl bg-papel-2 p-1 text-sm">
          {(
            [
              ["etiqueta", "Preço da etiqueta"],
              ["efetivo", "Custo efetivo"],
            ] as const
          ).map(([valor, nome]) => (
            <button
              key={valor}
              role="radio"
              aria-checked={ordem === valor}
              onClick={() => setOrdem(valor)}
              className="relative rounded-lg px-4 py-2 font-medium transition-colors"
            >
              {ordem === valor && <motion.span layoutId="regua" className="absolute inset-0 rounded-lg bg-cartao shadow-sm ring-1 ring-linha" />}
              <span className={`relative ${ordem === valor ? "text-tinta" : "text-tinta-3"}`}>{nome}</span>
            </button>
          ))}
        </div>

        <motion.p key={String(vira) + ordem} initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} className="text-[15px] leading-relaxed text-tinta-2">
          {vira ? (
            <>
              Na etiqueta a <b className="text-tinta">Grão Fino</b> ganha. Mas o crédito que ela transfere é quase nada, e o Moinho devolve{" "}
              <b className="text-credito">{centavos(lista.find((l) => l.id === "moinho")!.credito)}</b> por saco em crédito. <b className="text-tinta">De verdade, o Moinho sai mais barato.</b>
            </>
          ) : (
            <>Com esse desconto a Grão Fino ganha mesmo descontando o crédito. É isso que o Crédito Certo calcula com as suas notas de verdade, insumo por insumo.</>
          )}
        </motion.p>
      </div>

      <LayoutGroup>
        <ol className="space-y-3">
          {lista.map((p, posicao) => (
            <motion.li
              layout
              key={p.id}
              transition={{ type: "spring", stiffness: 420, damping: 34 }}
              className={`relative rounded-2xl bg-cartao p-4 ring-1 ${posicao === 0 ? "ring-credito/40 shadow-[0_16px_40px_-24px_rgb(17_121_90/0.6)]" : "ring-linha"}`}
            >
              <div className="flex items-start justify-between gap-3">
                <div className="flex items-center gap-3">
                  <span className={`grid h-7 w-7 place-items-center rounded-full font-mono text-xs font-semibold ${posicao === 0 ? "bg-credito text-cartao" : "bg-papel-2 text-tinta-2"}`}>
                    {posicao + 1}º
                  </span>
                  <div>
                    <p className="font-medium leading-tight">{p.nome}</p>
                    <p className="text-xs text-tinta-3">{p.regime}</p>
                  </div>
                </div>
                <div className="text-right">
                  <p className="num font-mono text-lg font-semibold">{centavos(ordem === "etiqueta" ? p.preco : p.custoEfetivo)}</p>
                  <p className="text-[11px] text-tinta-3">{ordem === "etiqueta" ? "na etiqueta" : "custo efetivo"}</p>
                </div>
              </div>
              {/* A barra: o preço inteiro, com o crédito destacado no fim. */}
              <div className="mt-3 flex h-2.5 overflow-hidden rounded-full bg-papel-2" aria-hidden="true">
                <motion.div layout className="h-full bg-tinta/80" style={{ width: `${(p.custoEfetivo / maior) * 100}%` }} />
                <motion.div layout className="h-full bg-credito-2" style={{ width: `${(p.credito / maior) * 100}%` }} />
              </div>
              <div className="mt-1.5 flex justify-between font-mono text-[11px] text-tinta-3">
                <span>etiqueta {centavos(p.preco)}</span>
                <span className="text-credito">− crédito {centavos(p.credito)}</span>
              </div>
            </motion.li>
          ))}
        </ol>
      </LayoutGroup>
    </div>
  );
}
