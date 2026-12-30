"use client";

import { LayoutGroup, motion } from "motion/react";
import { useState } from "react";
import { Cartao, Carregando, ErroCarga, Selo, Titulo } from "@/components/ui";
import { brl, data, pct, qtd, zero } from "@/lib/formato";
import { REGIMES } from "@/lib/rotulos";
import type { Comparador, Insumo, ResumoFornecedor } from "@/lib/tipos";
import { useApi } from "@/lib/use-api";

type Regua = "etiqueta" | "efetivo";

function InsumoCartao({ insumo, regua }: { insumo: Insumo; regua: Regua }) {
  const ofertas = [...insumo.ofertas].sort((a, b) =>
    regua === "etiqueta" ? Number(a.preco_unitario) - Number(b.preco_unitario) : Number(a.custo_efetivo) - Number(b.custo_efetivo),
  );
  const maior = Math.max(...insumo.ofertas.map((o) => Number(o.preco_unitario)));
  return (
    <Cartao className="p-5">
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div>
          <p className="font-medium">{insumo.descricao}</p>
          <p className="font-mono text-[11px] text-tinta-3">
            NCM {insumo.ncm} · por {insumo.unidade}
          </p>
        </div>
        {insumo.inverte ? (
          <Selo tom="trava">a etiqueta engana</Selo>
        ) : (
          <Selo tom="credito">a etiqueta acerta</Selo>
        )}
      </div>
      <LayoutGroup id={insumo.ncm + insumo.unidade}>
        <ol className="mt-4 space-y-2">
          {ofertas.map((o, i) => (
            <motion.li layout key={o.fornecedor_raiz} transition={{ type: "spring", stiffness: 420, damping: 34 }} className="rounded-xl bg-papel/60 p-3 ring-1 ring-linha">
              <div className="flex items-center justify-between gap-3 text-sm">
                <span className="flex min-w-0 items-center gap-2">
                  <span className={`grid h-6 w-6 shrink-0 place-items-center rounded-full font-mono text-[11px] ${i === 0 ? "bg-credito text-cartao" : "bg-papel-3 text-tinta-2"}`}>{i + 1}º</span>
                  <span className="truncate font-medium">{o.fornecedor_nome}</span>
                </span>
                <span className="num font-mono font-semibold">{brl(regua === "etiqueta" ? o.preco_unitario : o.custo_efetivo)}</span>
              </div>
              <div className="mt-2 flex h-2 overflow-hidden rounded-full bg-papel-2" aria-hidden="true">
                <motion.div layout className="h-full bg-tinta/75" style={{ width: `${(Number(o.custo_efetivo) / maior) * 100}%` }} />
                <motion.div layout className="h-full bg-credito-2" style={{ width: `${(Number(o.credito_unitario) / maior) * 100}%` }} />
              </div>
              <p className="mt-1.5 flex flex-wrap justify-between gap-x-3 font-mono text-[11px] text-tinta-3">
                <span>
                  {REGIMES[o.regime]} · {qtd(o.quantidade)} comprados
                </span>
                <span>
                  etiqueta {brl(o.preco_unitario)} <span className="text-credito">− crédito {brl(o.credito_unitario)}</span>
                </span>
              </p>
              {o.custo_se_corrigir !== o.custo_efetivo && (
                <p className="mt-1 text-[11px] text-alerta">Se corrigir as notas travadas: {brl(o.custo_se_corrigir)} por {insumo.unidade}</p>
              )}
            </motion.li>
          ))}
        </ol>
      </LayoutGroup>
      {!zero(insumo.economia_possivel) && (
        <p className="mt-3 text-sm text-tinta-2">
          Comprando tudo do 1º em custo efetivo: <b className="num text-credito">{brl(insumo.economia_possivel)}</b> a menos.
        </p>
      )}
    </Cartao>
  );
}

export default function Fornecedores() {
  const [regua, setRegua] = useState<Regua>("efetivo");
  const comparador = useApi<Comparador>("/api/comparador");
  const fornecedores = useApi<ResumoFornecedor[]>("/api/fornecedores");

  const erro = comparador.erro || fornecedores.erro;
  if (erro && !comparador.dados) return <ErroCarga mensagem={erro} tentar={comparador.recarregar} />;
  if (!comparador.dados || !fornecedores.dados) return <Carregando linhas={4} />;
  const c = comparador.dados;

  return (
    <>
      <Titulo sobre="Quem vende mais barato de verdade" titulo="Fornecedores">
        <div role="radiogroup" aria-label="Comparar por" className="inline-flex rounded-xl bg-papel-2 p-1 text-sm">
          {(
            [
              ["etiqueta", "Preço da etiqueta"],
              ["efetivo", "Custo efetivo"],
            ] as const
          ).map(([valor, nome]) => (
            <button key={valor} role="radio" aria-checked={regua === valor} onClick={() => setRegua(valor)} className="relative rounded-lg px-4 py-2 font-medium">
              {regua === valor && <motion.span layoutId="regua-fornecedores" className="absolute inset-0 rounded-lg bg-cartao shadow-sm ring-1 ring-linha" />}
              <span className={`relative ${regua === valor ? "text-tinta" : "text-tinta-3"}`}>{nome}</span>
            </button>
          ))}
        </div>
      </Titulo>

      <p className="-mt-3 mb-6 max-w-2xl text-sm text-tinta-2">
        Custo efetivo = preço − crédito de CBS/IBS que a nota dá. Em {c.invertidos} {c.invertidos === 1 ? "insumo" : "insumos"} o mais barato na etiqueta é o mais
        caro de verdade
        {!zero(c.economia_total) && (
          <>
            , e a diferença nestes meses foi de <b className="num text-tinta">{brl(c.economia_total)}</b>
          </>
        )}
        . Troque a régua acima e veja a ordem mudar.
      </p>

      <div className="grid gap-4 lg:grid-cols-2">
        {c.insumos.map((i) => (
          <InsumoCartao key={i.ncm + i.unidade} insumo={i} regua={regua} />
        ))}
      </div>

      <h2 className="mt-12 mb-4 font-display text-2xl font-semibold">Todos os fornecedores</h2>
      <div className="overflow-x-auto rounded-2xl bg-cartao ring-1 ring-linha">
        <table className="w-full min-w-[760px] text-sm">
          <thead className="border-b border-linha text-left text-xs text-tinta-3">
            <tr>
              <th className="px-4 py-3 font-normal">Fornecedor</th>
              <th className="px-4 py-3 text-right font-normal">Compras</th>
              <th className="px-4 py-3 text-right font-normal">Crédito</th>
              <th className="px-4 py-3 text-right font-normal">Crédito / compras</th>
              <th className="px-4 py-3 font-normal">Notas com trava</th>
              <th className="px-4 py-3 font-normal">Última compra</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-linha">
            {fornecedores.dados.map((f) => (
              <tr key={f.raiz}>
                <td className="px-4 py-3">
                  <p className="font-medium">{f.nome}</p>
                  <p className="text-xs text-tinta-3">{REGIMES[f.regime]}</p>
                </td>
                <td className="num px-4 py-3 text-right font-mono">{brl(f.compras)}</td>
                <td className="num px-4 py-3 text-right font-mono text-credito">{brl(f.apropriavel)}</td>
                <td className="px-4 py-3 text-right">
                  <span className="inline-flex items-center gap-2">
                    <span className="h-1.5 w-16 overflow-hidden rounded-full bg-papel-2">
                      <span className="block h-full rounded-full bg-credito" style={{ width: `${Math.min(Number(f.taxa_credito) / 10.5, 1) * 100}%` }} />
                    </span>
                    <span className="w-12 font-mono text-xs">{pct(f.taxa_credito)}</span>
                  </span>
                </td>
                <td className="px-4 py-3">
                  {f.notas_com_trava ? (
                    <Selo tom="trava">
                      {f.notas_com_trava} de {f.notas} · {brl(f.travado)}
                    </Selo>
                  ) : (
                    <span className="text-xs text-tinta-3">nenhuma de {f.notas}</span>
                  )}
                </td>
                <td className="px-4 py-3 font-mono text-xs text-tinta-2">{data(f.ultima_compra)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </>
  );
}
