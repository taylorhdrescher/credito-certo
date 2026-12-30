"use client";

import { AnimatePresence, motion } from "motion/react";
import { useEffect, useId, useState } from "react";
import { api, mensagem } from "@/lib/api";
import { brl, pct } from "@/lib/formato";
import type { Simulacao } from "@/lib/tipos";

/**
 * Simples × Simples híbrido, para quem vende para empresas. Os controles
 * mudam a pergunta; a conta é da API (o mesmo domínio em Rust testado).
 */
interface Campo {
  chave: "faturamento" | "b2b" | "das" | "parcela" | "compras";
  nome: string;
  ajuda: string;
  min: number;
  max: number;
  passo: number;
  formato: (v: number) => string;
}

const reais = (v: number) => brl(String(v), 0);
const porcento = (v: number) => pct(String(v), 1);

const CAMPOS: Campo[] = [
  { chave: "faturamento", nome: "Faturamento por mês", ajuda: "o que você vende num mês", min: 10000, max: 400000, passo: 5000, formato: reais },
  { chave: "b2b", nome: "Vendas para empresas", ajuda: "a parte que vai para clientes que tomam crédito", min: 0, max: 100, passo: 5, formato: porcento },
  { chave: "das", nome: "Alíquota efetiva do DAS", ajuda: "quanto do faturamento vai no DAS hoje", min: 4, max: 19, passo: 0.1, formato: porcento },
  { chave: "parcela", nome: "Parte da CBS dentro do DAS", ajuda: "Anexo I, faixa 1: 15,5% (era PIS + Cofins)", min: 5, max: 30, passo: 0.5, formato: porcento },
  { chave: "compras", nome: "Compras que dão crédito cheio", ajuda: "no híbrido, você abate o crédito delas", min: 0, max: 300000, passo: 5000, formato: reais },
];

const RECOMENDACAO = {
  hibrido_pode_compensar: { titulo: "O híbrido pode compensar", tom: "text-credito", fundo: "bg-credito-suave" },
  empate: { titulo: "Fica praticamente empatado", tom: "text-alerta", fundo: "bg-alerta-suave" },
  ficar_no_simples: { titulo: "Melhor ficar no Simples", tom: "text-tinta", fundo: "bg-papel-2" },
};

export function Simulador() {
  const [valores, setValores] = useState({ faturamento: 100000, b2b: 90, das: 7.3, parcela: 15.5, compras: 60000 });
  const [r, setR] = useState<Simulacao | null>(null);
  const [erro, setErro] = useState("");
  const base = useId();

  useEffect(() => {
    const t = setTimeout(() => {
      const q = new URLSearchParams(Object.fromEntries(Object.entries(valores).map(([k, v]) => [k, String(v)])));
      api<Simulacao>(`/api/simulador?${q}`)
        .then((s) => {
          setR(s);
          setErro("");
        })
        .catch((e) => setErro(mensagem(e)));
    }, 160);
    return () => clearTimeout(t);
  }, [valores]);

  const rec = r ? RECOMENDACAO[r.recomendacao] : null;
  const maiorTributo = r ? Math.max(Number(r.simples.tributos_do_mes), Number(r.hibrido.tributos_do_mes), 1) : 1;

  return (
    <div className="grid gap-6 lg:grid-cols-[minmax(0,1fr)_minmax(0,1.15fr)]">
      <div className="space-y-5 rounded-2xl bg-cartao p-6 ring-1 ring-linha">
        {CAMPOS.map((c) => (
          <div key={c.chave}>
            <label htmlFor={base + c.chave} className="flex items-baseline justify-between gap-3">
              <span className="text-sm font-medium">{c.nome}</span>
              <span className="num font-mono text-sm">{c.formato(valores[c.chave])}</span>
            </label>
            <input
              id={base + c.chave}
              type="range"
              min={c.min}
              max={c.chave === "compras" ? Math.max(valores.faturamento, c.passo) : c.max}
              step={c.passo}
              value={valores[c.chave]}
              onChange={(e) => setValores((v) => ({ ...v, [c.chave]: Number(e.target.value) }))}
              className="mt-2 w-full"
            />
            <p className="text-xs text-tinta-3">{c.ajuda}</p>
          </div>
        ))}
        <p className="border-t border-linha pt-4 text-xs leading-relaxed text-tinta-3">
          Simulação simplificada para começar a conversa com o contador. Usa a alíquota cheia de hoje
          {r ? ` (${pct(r.aliquota_cheia)})` : ""} e ignora a folha, o ICMS e o ISS.
        </p>
      </div>

      <div className="space-y-4">
        {erro && <p className="rounded-xl bg-trava-suave px-4 py-3 text-sm text-trava">{erro}</p>}
        {r && rec && (
          <>
            <AnimatePresence mode="wait">
              <motion.div
                key={r.recomendacao}
                initial={{ opacity: 0, y: 8 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: -8 }}
                className={`rounded-2xl p-6 ${rec.fundo}`}
              >
                <p className={`font-display text-3xl font-semibold tracking-tight ${rec.tom}`}>{rec.titulo}</p>
                <p className="mt-2 text-sm leading-relaxed text-tinta-2">
                  No híbrido você paga <b className="num text-tinta">{brl(r.custo_extra)}</b> a mais por mês, e seus clientes empresa levam{" "}
                  <b className="num text-tinta">{brl(r.ganho_dos_clientes)}</b> a mais de crédito.{" "}
                  {Number(r.saldo) > 0 ? (
                    <>
                      Sobram <b className="num text-credito">{brl(r.saldo)}</b>: dá para dar até <b className="text-credito">{pct(r.desconto_possivel)}</b> de desconto
                      e ainda ficar igual.
                    </>
                  ) : (
                    <>O crédito a mais não paga o custo a mais.</>
                  )}
                </p>
              </motion.div>
            </AnimatePresence>

            <div className="grid gap-4 sm:grid-cols-2">
              {(
                [
                  ["simples", "Simples puro"],
                  ["hibrido", "Simples híbrido"],
                ] as const
              ).map(([k, nome]) => {
                const cen = r[k];
                return (
                  <div key={k} className="rounded-2xl bg-cartao p-5 ring-1 ring-linha">
                    <p className="text-xs uppercase tracking-[0.18em] text-tinta-3">{nome}</p>
                    <p className="mt-3 text-sm text-tinta-2">Seu cliente leva, a cada R$ 100</p>
                    <p className="num font-display text-3xl font-semibold text-credito">{brl(cen.credito_a_cada_100)}</p>
                    <p className="mt-3 text-sm text-tinta-2">Crédito dos clientes no mês</p>
                    <p className="num font-mono font-semibold">{brl(cen.credito_dos_clientes)}</p>
                    <p className="mt-3 text-sm text-tinta-2">Seus tributos no mês</p>
                    <p className="num font-mono font-semibold">{brl(cen.tributos_do_mes)}</p>
                    <div className="mt-2 h-1.5 overflow-hidden rounded-full bg-papel-2" aria-hidden="true">
                      <motion.div
                        className="h-full rounded-full bg-tinta/70"
                        animate={{ width: `${(Number(cen.tributos_do_mes) / maiorTributo) * 100}%` }}
                        transition={{ type: "spring", stiffness: 200, damping: 30 }}
                      />
                    </div>
                  </div>
                );
              })}
            </div>
          </>
        )}
      </div>
    </div>
  );
}
