"use client";

import Link from "next/link";
import { useMemo, useState } from "react";
import { useEu } from "@/components/casca";
import { Importar } from "@/components/importar";
import { Carregando, ErroCarga, Selo, Titulo, Vazio } from "@/components/ui";
import { brl, data, mesCurto, zero } from "@/lib/formato";
import { ESTADOS, SITUACOES_NOTA, pode } from "@/lib/rotulos";
import type { NotaResumo, SituacaoNota } from "@/lib/tipos";
import { useApi } from "@/lib/use-api";

const FILTROS: { valor: SituacaoNota | ""; nome: string }[] = [
  { valor: "", nome: "Todas" },
  { valor: "travada", nome: "Travadas" },
  { valor: "ok", nome: "Crédito ok" },
  { valor: "sem_direito", nome: "Sem crédito" },
  { valor: "substituida", nome: "Substituídas" },
];

export default function Notas() {
  const eu = useEu();
  const [mes, setMes] = useState("");
  const [situacao, setSituacao] = useState<SituacaoNota | "">("");
  const [busca, setBusca] = useState("");
  const url = `/api/notas?${new URLSearchParams({ ...(mes && { mes }), ...(situacao && { situacao }) })}`;
  const { dados, erro, recarregar } = useApi<NotaResumo[]>(url);
  const { dados: todas, recarregar: recarregarTodas } = useApi<NotaResumo[]>("/api/notas");

  const meses = useMemo(() => [...new Set((todas ?? []).map((n) => n.competencia))].sort().reverse(), [todas]);
  const lista = useMemo(() => {
    const termo = busca.trim().toLowerCase();
    return (dados ?? []).filter((n) => !termo || n.fornecedor.nome.toLowerCase().includes(termo) || String(n.numero).includes(termo));
  }, [dados, busca]);

  return (
    <>
      <Titulo sobre="Notas de compra" titulo="Notas">
        {pode(eu.papel, "exportar") && mes && (
          <a href={`/api/relatorios/creditos.csv?mes=${mes}`} className="text-sm text-tinta-2 underline underline-offset-4 hover:text-tinta">
            Baixar CSV de {mesCurto(mes)}
          </a>
        )}
      </Titulo>

      {pode(eu.papel, "importar") && (
        <div className="mb-8">
          <Importar
            aoImportar={() => {
              recarregar();
              recarregarTodas();
            }}
          />
        </div>
      )}

      <div className="mb-4 flex flex-wrap items-center gap-2">
        <div className="flex flex-wrap rounded-xl bg-papel-2 p-1 text-sm">
          {FILTROS.map((f) => (
            <button
              key={f.valor}
              onClick={() => setSituacao(f.valor)}
              aria-pressed={situacao === f.valor}
              className={`rounded-lg px-3 py-1.5 transition ${situacao === f.valor ? "bg-cartao text-tinta shadow-sm ring-1 ring-linha" : "text-tinta-3 hover:text-tinta"}`}
            >
              {f.nome}
            </button>
          ))}
        </div>
        <select
          value={mes}
          onChange={(e) => setMes(e.target.value)}
          aria-label="Mês"
          className="h-9 rounded-lg bg-cartao px-3 text-sm ring-1 ring-linha-forte"
        >
          <option value="">Todos os meses</option>
          {meses.map((m) => (
            <option key={m} value={m}>
              {mesCurto(m)}
            </option>
          ))}
        </select>
        <input
          type="search"
          placeholder="Fornecedor ou número"
          value={busca}
          onChange={(e) => setBusca(e.target.value)}
          className="h-9 min-w-48 flex-1 rounded-lg bg-cartao px-3 text-sm ring-1 ring-linha-forte outline-none focus:ring-2 focus:ring-azul sm:flex-none"
        />
      </div>

      {erro && <ErroCarga mensagem={erro} tentar={recarregar} />}
      {!dados && !erro && <Carregando linhas={6} />}
      {dados && lista.length === 0 && <Vazio titulo="Nenhuma nota aqui">Mude os filtros ou importe XML acima.</Vazio>}

      {lista.length > 0 && (
        <div className="overflow-x-auto rounded-2xl bg-cartao ring-1 ring-linha">
          <table className="w-full min-w-[760px] text-sm">
            <thead className="border-b border-linha text-left text-xs text-tinta-3">
              <tr>
                <th className="px-4 py-3 font-normal">Emissão</th>
                <th className="px-4 py-3 font-normal">Fornecedor</th>
                <th className="px-4 py-3 text-right font-normal">Valor</th>
                <th className="px-4 py-3 text-right font-normal">Crédito</th>
                <th className="px-4 py-3 text-right font-normal">Travado</th>
                <th className="px-4 py-3 font-normal">Situação</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-linha">
              {lista.map((n) => (
                <tr key={n.id} className="group relative hover:bg-papel/60">
                  <td className="px-4 py-3 font-mono text-xs text-tinta-2">{data(n.emitida_em)}</td>
                  <td className="px-4 py-3">
                    <Link href={`/app/notas/${n.id}`} className="font-medium after:absolute after:inset-0">
                      {n.fornecedor.nome}
                    </Link>
                    <p className="text-xs text-tinta-3">
                      NF {n.numero} · {n.fornecedor.regime}
                    </p>
                  </td>
                  <td className="num px-4 py-3 text-right font-mono">{brl(n.valor_nota)}</td>
                  <td className={`num px-4 py-3 text-right font-mono ${zero(n.apropriavel) ? "text-tinta-3" : "text-credito"}`}>{brl(n.apropriavel)}</td>
                  <td className={`num px-4 py-3 text-right font-mono ${zero(n.travado) ? "text-tinta-3" : "text-trava"}`}>{zero(n.travado) ? "—" : brl(n.travado)}</td>
                  <td className="px-4 py-3">
                    <div className="flex flex-wrap gap-1">
                      <Selo tom={SITUACOES_NOTA[n.situacao].tom}>{SITUACOES_NOTA[n.situacao].nome}</Selo>
                      {n.caso && n.situacao === "travada" && <Selo tom={ESTADOS[n.caso].tom}>{ESTADOS[n.caso].nome}</Selo>}
                      {n.alertas > 0 && <Selo tom="alerta">{n.alertas} alerta(s)</Selo>}
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}
