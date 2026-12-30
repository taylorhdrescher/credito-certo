"use client";

import { Cartao, Carregando, ErroCarga, Selo, Titulo } from "@/components/ui";
import { data, pct, somar } from "@/lib/formato";
import type { Regras } from "@/lib/tipos";
import { useApi } from "@/lib/use-api";

export default function RegrasPage() {
  const { dados, erro, recarregar } = useApi<Regras>("/api/regras");
  if (erro && !dados) return <ErroCarga mensagem={erro} tentar={recarregar} />;
  if (!dados) return <Carregando linhas={4} />;

  return (
    <>
      <Titulo sobre="Como o Crédito Certo confere" titulo="Regras" />

      <h2 className="mb-3 font-display text-xl font-semibold">Alíquotas por vigência</h2>
      <p className="mb-4 max-w-2xl text-sm text-tinta-2">
        A nota é conferida com a tabela da data de emissão. Quando a lei mudar, muda uma linha da tabela, com data de início, e as notas antigas
        continuam conferidas pela regra da época delas.
      </p>
      <div className="grid gap-4 md:grid-cols-2">
        {dados.vigencias.map((v) => (
          <Cartao key={v.inicio} className="p-5">
            <div className="flex items-center justify-between">
              <p className="font-mono text-sm">
                {data(v.inicio)} → {v.fim ? data(v.fim) : "sem fim"}
              </p>
              {v.gera_credito ? <Selo tom="credito">gera crédito</Selo> : <Selo>só teste</Selo>}
            </div>
            <p className="mt-2 text-sm text-tinta-2">{v.descricao}</p>
            <dl className="mt-4 grid grid-cols-4 gap-2 text-center">
              {(
                [
                  ["CBS", v.cbs],
                  ["IBS UF", v.ibs_uf],
                  ["IBS Mun.", v.ibs_mun],
                  ["Total", somar([v.cbs, v.ibs_uf, v.ibs_mun])],
                ] as const
              ).map(([nome, valor]) => (
                <div key={nome} className="rounded-lg bg-papel/70 py-2">
                  <dt className="text-[11px] text-tinta-3">{nome}</dt>
                  <dd className="font-mono text-sm font-semibold">{pct(valor)}</dd>
                </div>
              ))}
            </dl>
            <p className="mt-3 text-xs text-tinta-3">Fonte: {v.fonte}</p>
          </Cartao>
        ))}
      </div>

      <h2 className="mt-12 mb-3 font-display text-xl font-semibold">As {dados.codigos.length} conferências</h2>
      <p className="mb-4 max-w-2xl text-sm text-tinta-2">
        <b className="text-trava">Trava</b> segura o crédito até o fornecedor corrigir. <b className="text-alerta">Alerta</b> não segura, mas vale olhar.
      </p>
      <div className="grid gap-3 md:grid-cols-2">
        {dados.codigos.map((c) => (
          <Cartao key={c.codigo} className="p-4">
            <div className="flex items-start justify-between gap-3">
              <p className="font-medium">{c.titulo}</p>
              <div className="flex shrink-0 gap-1">
                <Selo tom={c.gravidade === "trava" ? "trava" : "alerta"}>{c.gravidade}</Selo>
                <Selo>{c.nota_inteira ? "nota toda" : "por item"}</Selo>
              </div>
            </div>
            <p className="mt-1 text-sm text-tinta-2">{c.explicacao}</p>
            <p className="mt-2 text-xs text-tinta-3">
              <b>Pedido ao fornecedor:</b> {c.pedido}
            </p>
          </Cartao>
        ))}
      </div>
    </>
  );
}
