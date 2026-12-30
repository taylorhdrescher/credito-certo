"use client";

import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useEffect, useState } from "react";
import { Carimbo } from "./ui";

/**
 * A nota de compra sendo lida, item por item: o leitor passa, cada linha
 * ganha o crédito (verde) ou a trava (vermelho), e no fim vem o carimbo.
 * É só ilustração, com números fixos da padaria de demonstração.
 */
const ITENS = [
  { descricao: "Açúcar refinado 1 kg", qtd: "60 KG", valor: "R$ 267,00", credito: "R$ 28,03", ok: true },
  { descricao: "Óleo de soja 900 ml", qtd: "30 UN", valor: "R$ 243,00", credito: "sem CBS/IBS", ok: false },
  { descricao: "Fermento seco 500 g", qtd: "12 PC", valor: "R$ 178,80", credito: "R$ 18,78", ok: true },
];

export function NotaViva() {
  const reduzir = useReducedMotion();
  const [passo, setPasso] = useState(reduzir ? ITENS.length + 1 : 0);

  useEffect(() => {
    if (reduzir) return;
    const t = setTimeout(() => setPasso((p) => (p > ITENS.length + 2 ? 0 : p + 1)), passo === 0 ? 900 : passo > ITENS.length ? 2600 : 850);
    return () => clearTimeout(t);
  }, [passo, reduzir]);

  const fim = passo > ITENS.length;

  return (
    <div className="relative mx-auto w-full max-w-md" aria-label="Exemplo: uma nota de compra com dois itens que dão crédito e um que trava">
      <div className="absolute -inset-6 -z-10 rounded-[2rem] bg-gradient-to-br from-credito/10 via-transparent to-trava/10 blur-2xl" />
      <div className="serrilha relative overflow-hidden rounded-t-2xl bg-cartao pb-6 ring-1 ring-linha shadow-[0_30px_60px_-30px_rgb(20_33_27/0.45)] rotate-[1.2deg]">
        {passo > 0 && !fim && (
          <div className="pointer-events-none absolute inset-x-0 top-0 h-10 bg-gradient-to-b from-transparent via-credito/25 to-transparent animate-varrer" />
        )}
        <div className="border-b border-dashed border-linha-forte px-6 pt-5 pb-4">
          <div className="flex items-start justify-between gap-4">
            <div>
              <p className="text-[10px] uppercase tracking-[0.2em] text-tinta-3">DANFE · NF-e nº 50.997</p>
              <p className="mt-1 font-display text-lg font-semibold leading-tight">Atacadão Bom Preço Ltda</p>
              <p className="font-mono text-[11px] text-tinta-3">BO.MPR.ECO/0001-·· · SP</p>
            </div>
            <span className="rounded-md bg-papel-2 px-2 py-1 font-mono text-[10px] text-tinta-2">24/03/2027</span>
          </div>
        </div>

        <ul className="px-6 pt-3 font-mono text-[12.5px]">
          {ITENS.map((item, i) => {
            const lido = passo > i;
            return (
              <li key={item.descricao} className="relative grid grid-cols-[1fr_auto] gap-x-4 py-2.5 border-b border-linha last:border-0">
                <span className="truncate text-tinta">{item.descricao}</span>
                <span className="num text-right text-tinta-2">{item.valor}</span>
                <span className="text-[11px] text-tinta-3">{item.qtd}</span>
                <AnimatePresence>
                  {lido ? (
                    <motion.span
                      key="r"
                      initial={{ opacity: 0, x: 8 }}
                      animate={{ opacity: 1, x: 0 }}
                      className={`num text-right text-[11px] font-semibold ${item.ok ? "text-credito" : "text-trava"}`}
                    >
                      {item.ok ? `+ ${item.credito}` : `✕ ${item.credito}`}
                    </motion.span>
                  ) : (
                    <span className="h-3 w-16 justify-self-end self-center rounded bg-papel-2" />
                  )}
                </AnimatePresence>
                {lido && !item.ok && <motion.span layoutId={`trava-${i}`} className="hachura absolute inset-y-1 -inset-x-3 -z-0 rounded-md opacity-70" />}
              </li>
            );
          })}
        </ul>

        <div className="mx-6 mt-3 grid grid-cols-2 gap-3 rounded-xl bg-papel/70 p-3 text-xs">
          <div>
            <p className="text-tinta-3">Crédito que entra</p>
            <p className="num mt-0.5 font-mono text-base font-semibold text-credito">{passo >= 3 ? "R$ 46,81" : passo >= 1 ? "R$ 28,03" : "R$ 0,00"}</p>
          </div>
          <div>
            <p className="text-tinta-3">Travado até corrigir</p>
            <p className="num mt-0.5 font-mono text-base font-semibold text-trava">{passo >= 2 ? "R$ 25,51" : "R$ 0,00"}</p>
          </div>
        </div>

        <AnimatePresence>
          {fim && (
            <motion.div
              initial={{ opacity: 0, scale: 1.8, rotate: -20 }}
              animate={{ opacity: 1, scale: 1, rotate: -9 }}
              exit={{ opacity: 0 }}
              transition={{ type: "spring", stiffness: 380, damping: 18 }}
              className="absolute right-5 top-16"
            >
              <span className="block scale-150 origin-top-right">
                <Carimbo tom="trava">1 item travado</Carimbo>
              </span>
            </motion.div>
          )}
        </AnimatePresence>
      </div>

      <AnimatePresence>
        {fim && (
          <motion.div
            initial={{ opacity: 0, y: 12 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0 }}
            transition={{ delay: 0.25 }}
            className="relative -mt-2 ml-auto mr-2 w-[88%] -rotate-[1.5deg] rounded-xl bg-tinta px-4 py-3 text-[13px] text-cartao shadow-xl"
          >
            <p className="text-[10px] uppercase tracking-[0.18em] text-cartao/60">O que pedir ao fornecedor</p>
            <p className="mt-1 leading-snug">“O óleo de soja saiu sem o grupo de CBS/IBS. Por favor, emitam uma nota de substituição referenciando a nº 50.997.”</p>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
