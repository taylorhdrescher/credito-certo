"use client";

import Link from "next/link";
import { LayoutGroup, motion } from "motion/react";
import { Carregando, ErroCarga, Selo, Titulo } from "@/components/ui";
import { brl, data, dias, somar, zero } from "@/lib/formato";
import { ESTADOS } from "@/lib/rotulos";
import type { CasoResumo, EstadoCaso } from "@/lib/tipos";
import { useApi } from "@/lib/use-api";

const COLUNAS: EstadoCaso[] = ["aberta", "cobrada", "resolvida", "descartada"];

const BORDA: Record<EstadoCaso, string> = {
  aberta: "before:bg-trava",
  cobrada: "before:bg-alerta",
  resolvida: "before:bg-credito",
  descartada: "before:bg-tinta-3",
};

export default function Pendencias() {
  const { dados, erro, recarregar } = useApi<CasoResumo[]>("/api/pendencias");

  if (erro && !dados) return <ErroCarga mensagem={erro} tentar={recarregar} />;
  if (!dados) return <Carregando linhas={4} />;

  const porEstado = (e: EstadoCaso) =>
    dados.filter((c) => c.estado === e).sort((a, b) => Number(b.atrasado) - Number(a.atrasado) || Number(b.em_risco) - Number(a.em_risco));
  const emRisco = somar(
    dados.filter((c) => c.estado === "aberta" || c.estado === "cobrada").map((c) => c.em_risco),
    2,
  );

  return (
    <>
      <Titulo sobre="Notas que travaram o crédito" titulo="Pendências">
        <p className="text-sm text-tinta-2">
          <span className="num font-mono font-semibold text-trava">{brl(emRisco)}</span> esperando o fornecedor
        </p>
      </Titulo>
      <p className="-mt-3 mb-6 max-w-2xl text-sm text-tinta-2">
        Cada nota com problema vira uma pendência com a carta pronta para o fornecedor. Quando a nota corrigida (com a referência à original) é
        importada, a pendência se resolve sozinha. Cobrada há mais de 7 dias sem resposta fica marcada como atrasada.
      </p>

      <LayoutGroup>
        <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-4">
          {COLUNAS.map((estado) => {
            const lista = porEstado(estado);
            return (
              <section key={estado} className="rounded-2xl bg-papel-2/60 p-3 ring-1 ring-linha">
                <header className="mb-3 flex items-center justify-between px-1">
                  <h2 className="flex items-center gap-2 text-sm font-medium">
                    <Selo tom={ESTADOS[estado].tom}>{ESTADOS[estado].nome}</Selo>
                    <span className="font-mono text-xs text-tinta-3">{lista.length}</span>
                  </h2>
                </header>
                <ul className="space-y-2">
                  {lista.length === 0 && <li className="px-1 py-6 text-center text-xs text-tinta-3">nada aqui</li>}
                  {lista.map((c) => (
                    <motion.li layout layoutId={c.id} key={c.id}>
                      <Link
                        href={`/app/pendencias/${c.id}`}
                        className={`relative block overflow-hidden rounded-xl bg-cartao p-3 pl-4 ring-1 ring-linha transition before:absolute before:inset-y-0 before:left-0 before:w-1 hover:-translate-y-0.5 hover:shadow-[0_12px_24px_-16px_rgb(20_33_27/0.5)] ${BORDA[estado]}`}
                      >
                        <div className="flex items-start justify-between gap-2">
                          <p className="text-sm font-medium leading-snug">{c.fornecedor.nome}</p>
                          {c.atrasado && <Selo tom="trava">atrasada</Selo>}
                        </div>
                        <p className="mt-0.5 font-mono text-[11px] text-tinta-3">
                          NF {c.numero} · {data(c.emitida_em)}
                        </p>
                        <p className="mt-2 line-clamp-2 text-xs text-tinta-2">{c.problemas.join(" · ")}</p>
                        <div className="mt-3 flex items-end justify-between gap-3">
                          <span className="text-[11px] text-tinta-3">
                            {estado === "aberta" || estado === "cobrada"
                              ? `${dias(c.dias_aberto)} · ${c.cobrancas} cobrança(s)`
                              : estado === "descartada"
                                ? "perdido"
                                : "recuperado"}
                          </span>
                          <span
                            className={`num font-mono text-sm font-semibold ${estado === "resolvida" ? "text-credito" : estado === "descartada" ? "text-tinta-3 line-through" : "text-trava"}`}
                          >
                            {brl(estado === "resolvida" && !zero(c.recuperado) ? c.recuperado : c.em_risco)}
                          </span>
                        </div>
                      </Link>
                    </motion.li>
                  ))}
                </ul>
              </section>
            );
          })}
        </div>
      </LayoutGroup>
    </>
  );
}
