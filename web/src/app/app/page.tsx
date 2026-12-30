"use client";

import Link from "next/link";
import { useState } from "react";
import { useEu } from "@/components/casca";
import { GraficoMeses } from "@/components/grafico-meses";
import { NumeroAnimado } from "@/components/numero-animado";
import { Cartao, Carregando, ErroCarga, Selo, Titulo, classesBotao } from "@/components/ui";
import { brl, dias, mesCurto, mesLongo, pct, plural, zero } from "@/lib/formato";
import { ESTADOS, pode } from "@/lib/rotulos";
import type { Painel } from "@/lib/tipos";
import { useApi } from "@/lib/use-api";

export default function PainelPage() {
  const eu = useEu();
  const [mes, setMes] = useState<string | null>(null);
  const { dados: p, erro, recarregar } = useApi<Painel>(`/api/painel${mes ? `?mes=${mes}` : ""}`);

  if (erro && !p) return <ErroCarga mensagem={erro} tentar={recarregar} />;
  if (!p) return <Carregando linhas={4} />;
  const t = p.totais;

  return (
    <>
      <Titulo sobre={`Olá, ${eu.nome.split(" ")[0]}`} titulo={`Crédito de ${mesLongo(p.mes)}`}>
        <div role="radiogroup" aria-label="Mês" className="flex rounded-xl bg-papel-2 p-1">
          {p.meses.map((m) => (
            <button
              key={m}
              role="radio"
              aria-checked={m === p.mes}
              onClick={() => setMes(m)}
              className={`rounded-lg px-3 py-1.5 font-mono text-xs transition ${m === p.mes ? "bg-cartao text-tinta shadow-sm ring-1 ring-linha" : "text-tinta-3 hover:text-tinta"}`}
            >
              {mesCurto(m)}
            </button>
          ))}
        </div>
        {pode(eu.papel, "exportar") && (
          <a href={`/api/relatorios/creditos.csv?mes=${p.mes}`} className={classesBotao("secundario")}>
            Baixar CSV do mês
          </a>
        )}
      </Titulo>

      {p.mes < "2027-01" && (
        <p className="mb-4 rounded-xl bg-azul-suave px-4 py-3 text-sm text-azul">
          Em 2026 a CBS e o IBS são só um teste (0,9% e 0,1%) e <b>não geram crédito</b>. O crédito de verdade começa nas notas de janeiro de 2027.
        </p>
      )}

      <div className="grid gap-4 md:grid-cols-[minmax(0,1.4fr)_minmax(0,1fr)_minmax(0,1fr)]">
        <Cartao className="relative overflow-hidden p-6">
          <p className="text-sm text-tinta-2">Crédito que entra no caixa</p>
          <NumeroAnimado valor={t.apropriavel} className="mt-2 block whitespace-nowrap font-display text-4xl xl:text-5xl font-semibold tracking-tight text-credito" />
          <p className="mt-3 text-sm text-tinta-2">
            {pct(t.taxa_credito)} de {brl(t.compras)} em compras · {plural(t.notas, "nota", "notas")}
          </p>
          <svg viewBox="0 0 100 100" className="absolute -right-6 -bottom-8 h-36 w-36 text-credito/10" aria-hidden="true">
            <path d="m20 52 20 20 42-44" fill="none" stroke="currentColor" strokeWidth="14" strokeLinecap="round" strokeLinejoin="round" />
          </svg>
        </Cartao>
        <Cartao className="p-6">
          <p className="text-sm text-tinta-2">Travado até o fornecedor corrigir</p>
          <NumeroAnimado valor={t.travado} className={`mt-2 block whitespace-nowrap font-display text-3xl xl:text-4xl font-semibold tracking-tight ${zero(t.travado) ? "text-tinta-3" : "text-trava"}`} />
          <p className="mt-3 text-sm text-tinta-2">{plural(t.notas_travadas, "nota com problema", "notas com problema")}</p>
          {!zero(t.travado) && <div className="hachura mt-4 h-2 rounded-full" />}
        </Cartao>
        <Cartao className="p-6">
          <p className="text-sm text-tinta-2">Perdido (pendência descartada)</p>
          <NumeroAnimado valor={t.perdido} className="mt-2 block whitespace-nowrap font-display text-3xl xl:text-4xl font-semibold tracking-tight text-tinta-2" />
          <p className="mt-3 text-sm text-tinta-2">
            Sem direito a crédito: <span className="num">{brl(t.sem_direito)}</span>
          </p>
        </Cartao>
      </div>

      <div className="mt-4 grid gap-4 xl:grid-cols-[minmax(0,1.5fr)_minmax(0,1fr)]">
        <Cartao className="p-6">
          <div className="mb-4 flex items-baseline justify-between">
            <h2 className="font-display text-xl font-semibold">Mês a mês</h2>
            <span className="text-xs text-tinta-3">clique numa barra para ver o mês</span>
          </div>
          <GraficoMeses serie={p.serie} mes={p.mes} escolher={setMes} />
        </Cartao>

        <Cartao className="p-6">
          <div className="flex items-baseline justify-between">
            <h2 className="font-display text-xl font-semibold">Cobrar primeiro</h2>
            <Link href="/app/pendencias" className="text-xs text-tinta-3 hover:text-tinta">
              ver todas →
            </Link>
          </div>
          <p className="mt-1 text-sm text-tinta-2">
            <span className="num font-medium text-trava">{brl(p.pendencias.em_risco)}</span> em risco em{" "}
            {plural(p.pendencias.abertas + p.pendencias.cobradas, "pendência", "pendências")}
            {p.pendencias.atrasadas > 0 && <>, {p.pendencias.atrasadas} sem resposta há mais de 7 dias</>}.
          </p>
          <ul className="mt-4 space-y-2">
            {p.fila.length === 0 && <li className="text-sm text-tinta-3">Nenhuma pendência aberta. 🎉</li>}
            {p.fila.map((f) => (
              <li key={f.caso_id}>
                <Link
                  href={`/app/pendencias/${f.caso_id}`}
                  className={`block rounded-xl px-3 py-2.5 ring-1 transition hover:-translate-y-px hover:shadow-sm ${f.atrasado ? "bg-trava-suave ring-trava/25" : "bg-papel/60 ring-linha"}`}
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="truncate text-sm font-medium">{f.fornecedor}</span>
                    <span className="num font-mono text-sm text-trava">{brl(f.em_risco)}</span>
                  </div>
                  <div className="mt-0.5 flex items-center justify-between gap-2 text-xs text-tinta-3">
                    <span className="truncate">
                      NF {f.numero} · {f.problema}
                    </span>
                    {f.atrasado ? <Selo tom="trava">atrasada · {dias(f.dias_aberto)}</Selo> : <Selo tom={ESTADOS[f.estado].tom}>{ESTADOS[f.estado].nome}</Selo>}
                  </div>
                </Link>
              </li>
            ))}
          </ul>
          <div className="mt-4 grid grid-cols-2 gap-2 text-xs">
            <div className="rounded-lg bg-credito-suave px-3 py-2 text-credito">
              Recuperado <b className="num block text-sm">{brl(p.pendencias.recuperado)}</b>
            </div>
            <div className="rounded-lg bg-papel-2 px-3 py-2 text-tinta-2">
              Descartado <b className="num block text-sm">{brl(p.pendencias.perdido)}</b>
            </div>
          </div>
        </Cartao>
      </div>

      <div className="mt-4 grid gap-4 md:grid-cols-2">
        {p.destaque && (
          <Cartao className="p-6">
            <p className="text-xs uppercase tracking-[0.18em] text-tinta-3">O preço da etiqueta mente</p>
            <h2 className="mt-2 font-display text-xl font-semibold leading-snug">
              {p.destaque.descricao}: a <span className="text-trava">{p.destaque.etiqueta}</span> parece mais barata, mas o{" "}
              <span className="text-credito">{p.destaque.de_verdade}</span> sai {brl(p.destaque.diferenca_unitaria)} mais barato por unidade.
            </h2>
            <p className="mt-2 text-sm text-tinta-2">
              Comprando tudo do mais barato de verdade, a padaria teria economizado <b className="num text-tinta">{brl(p.economia_total)}</b> nestes meses.
            </p>
            <Link href="/app/fornecedores" className={classesBotao("secundario", "mt-4")}>
              Abrir o comparador
            </Link>
          </Cartao>
        )}
        <Cartao className="p-6">
          <h2 className="font-display text-xl font-semibold">Fornecedores que mais travam</h2>
          <ul className="mt-3 divide-y divide-linha">
            {p.fornecedores_problema.length === 0 && <li className="py-2 text-sm text-tinta-3">Nenhum fornecedor com nota travada.</li>}
            {p.fornecedores_problema.map((f) => (
              <li key={f.nome} className="flex items-center justify-between gap-3 py-2.5">
                <div className="min-w-0">
                  <p className="truncate text-sm font-medium">{f.nome}</p>
                  <p className="text-xs text-tinta-3">
                    {f.notas_com_trava} de {plural(f.notas, "nota", "notas")} com trava
                  </p>
                </div>
                <div className="flex w-28 items-center gap-2">
                  <div className="h-1.5 flex-1 overflow-hidden rounded-full bg-papel-2">
                    <div className="h-full rounded-full bg-trava" style={{ width: `${(f.notas_com_trava / f.notas) * 100}%` }} />
                  </div>
                  <span className="font-mono text-xs text-tinta-2">{Math.round((f.notas_com_trava / f.notas) * 100)}%</span>
                </div>
              </li>
            ))}
          </ul>
        </Cartao>
      </div>
    </>
  );
}
