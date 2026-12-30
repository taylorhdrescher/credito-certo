"use client";

import Link from "next/link";
import { useParams } from "next/navigation";
import { useState } from "react";
import { Linha } from "@/components/linha-do-tempo";
import { Cartao, Carimbo, Carregando, ErroCarga, Selo, useAviso } from "@/components/ui";
import { mensagem, put } from "@/lib/api";
import { brl, chave, cnpj, data, pct, qtd, somar, zero } from "@/lib/formato";
import { CATEGORIAS, ESTADOS, REGIMES, SITUACOES_NOTA, situacaoItem } from "@/lib/rotulos";
import type { Categoria, NotaDetalhe } from "@/lib/tipos";
import { useApi } from "@/lib/use-api";

export default function DetalheNota() {
  const { id } = useParams<{ id: string }>();
  const avisar = useAviso();
  const { dados: n, erro, recarregar, setDados } = useApi<NotaDetalhe>(`/api/notas/${id}`);
  const [salvando, setSalvando] = useState<number | null>(null);

  async function marcar(item: number, categoria: Categoria) {
    setSalvando(item);
    try {
      setDados(await put<NotaDetalhe>(`/api/notas/${id}/itens/${item}/categoria`, { categoria }));
      avisar(`Item ${item} agora é ${CATEGORIAS[categoria].nome.toLowerCase()}.`);
    } catch (e) {
      avisar(mensagem(e), "erro");
    } finally {
      setSalvando(null);
    }
  }

  if (erro && !n) return <ErroCarga mensagem={erro} tentar={recarregar} />;
  if (!n) return <Carregando linhas={5} />;
  const nota = n.nota;
  const travas = n.achados.filter((a) => a.gravidade === "trava");
  const alertas = n.achados.filter((a) => a.gravidade === "alerta");

  return (
    <>
      <Link href="/app/notas" className="nao-imprime text-sm text-tinta-3 hover:text-tinta">
        ← Notas
      </Link>

      {n.substituida_por && (
        <p className="mt-4 rounded-xl bg-azul-suave px-4 py-3 text-sm text-azul">
          Esta nota foi substituída pela{" "}
          <Link href={`/app/notas/${n.substituida_por.id}`} className="font-medium underline underline-offset-4">
            NF {n.substituida_por.numero}
          </Link>
          . O crédito conta só na nota nova.
        </p>
      )}
      {n.substitui.map((s) => (
        <p key={s.id} className="mt-4 rounded-xl bg-credito-suave px-4 py-3 text-sm text-credito">
          Esta é a nota corrigida da{" "}
          <Link href={`/app/notas/${s.id}`} className="font-medium underline underline-offset-4">
            NF {s.numero}
          </Link>
          , e liberou o crédito que estava travado.
        </p>
      ))}

      <div className="mt-4 grid gap-6 xl:grid-cols-[minmax(0,1fr)_320px]">
        <article className="serrilha relative bg-cartao pb-8 ring-1 ring-linha shadow-[0_20px_50px_-30px_rgb(20_33_27/0.4)]">
          <header className="grid gap-4 border-b border-dashed border-linha-forte p-6 sm:grid-cols-[1fr_auto]">
            <div>
              <p className="text-[10px] uppercase tracking-[0.2em] text-tinta-3">
                DANFE · NF-e nº {nota.numero} · série {nota.serie}
              </p>
              <h1 className="mt-1 font-display text-2xl font-semibold leading-tight">{nota.emitente.nome}</h1>
              <p className="font-mono text-xs text-tinta-3">
                {cnpj(nota.emitente.cnpj)} · {nota.emitente.uf} · {REGIMES[nota.regime]}
              </p>
            </div>
            <div className="flex flex-col items-start gap-2 sm:items-end">
              <span className="rounded-md bg-papel-2 px-2 py-1 font-mono text-xs">{data(nota.emitida_em)}</span>
              <Selo tom={SITUACOES_NOTA[n.situacao].tom}>{SITUACOES_NOTA[n.situacao].nome}</Selo>
              <span className="mt-2 hidden sm:block">
                {travas.length > 0 && !n.substituida_por ? (
                  <Carimbo tom="trava">crédito travado</Carimbo>
                ) : n.situacao === "ok" ? (
                  <Carimbo tom="credito" inclinacao={-6}>
                    crédito certo
                  </Carimbo>
                ) : null}
              </span>
            </div>
            <div className="sm:col-span-2 grid gap-3 text-xs sm:grid-cols-2">
              <div>
                <p className="text-tinta-3">Destinatário</p>
                <p className="font-medium">{nota.destinatario.nome}</p>
                <p className="font-mono text-tinta-3">{cnpj(nota.destinatario.cnpj)}</p>
              </div>
              <div>
                <p className="text-tinta-3">Protocolo de autorização</p>
                {nota.protocolo ? (
                  <p className="font-mono">
                    {nota.protocolo.numero} · {nota.protocolo.status}
                  </p>
                ) : (
                  <p className="font-medium text-trava">Sem protocolo no XML</p>
                )}
              </div>
              <div className="sm:col-span-2">
                <p className="text-tinta-3">Chave de acesso</p>
                <p className="font-mono tracking-tight break-all">{chave(nota.chave)}</p>
              </div>
            </div>
          </header>

          <div className="overflow-x-auto px-2">
            <table className="w-full min-w-[520px] text-sm">
              <thead className="text-left text-xs text-tinta-3">
                <tr>
                  <th className="px-4 py-3 font-normal">#</th>
                  <th className="px-2 py-3 font-normal">Item</th>
                  <th className="px-2 py-3 text-right font-normal">Valor</th>
                  <th className="px-2 py-3 text-right font-normal">CBS + IBS</th>
                  <th className="px-4 py-3 text-right font-normal">Crédito</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-linha">
                {nota.itens.map((item) => {
                  const c = n.credito.itens.find((x) => x.item === item.numero);
                  const s = c ? situacaoItem(c.situacao) : { nome: "—", tom: "neutro" as const };
                  const t = item.tributos;
                  const aliquota = t ? somar([t.cbs?.aliquota, t.ibs_uf?.aliquota, t.ibs_mun?.aliquota]) : "0";
                  const travado = c?.situacao.tipo === "travado";
                  return (
                    <tr key={item.numero} className={travado ? "hachura-leve" : ""}>
                      <td className="px-4 py-3 align-top font-mono text-xs text-tinta-3">{item.numero}</td>
                      <td className="px-2 py-3 align-top">
                        <p className="font-medium">{item.descricao}</p>
                        <p className="font-mono text-[11px] text-tinta-3">
                          {qtd(item.quantidade)} {item.unidade} × {brl(item.valor_unitario)} · NCM {item.ncm}
                          {t && ` · CST ${t.cst}`}
                        </p>
                        {/* O uso do item decide se ele dá crédito (uso pessoal não dá). */}
                        <label className="mt-2 inline-flex items-center gap-2 text-xs text-tinta-3">
                          Uso
                          {n.pode_marcar && c ? (
                            <select
                              value={c.categoria}
                              disabled={salvando === item.numero}
                              onChange={(e) => marcar(item.numero, e.target.value as Categoria)}
                              className="h-7 rounded-md bg-papel/70 px-2 text-xs text-tinta ring-1 ring-linha-forte"
                            >
                              {(Object.keys(CATEGORIAS) as Categoria[]).map((k) => (
                                <option key={k} value={k}>
                                  {CATEGORIAS[k].nome}
                                </option>
                              ))}
                            </select>
                          ) : (
                            <span className="text-tinta-2">{c ? CATEGORIAS[c.categoria].nome : "—"}</span>
                          )}
                        </label>
                      </td>
                      <td className="num px-2 py-3 text-right align-top font-mono">{brl(c?.valor_operacao ?? item.valor_produto)}</td>
                      <td className="num px-2 py-3 text-right align-top font-mono text-xs">
                        {t ? (
                          <>
                            {brl(somar([t.cbs?.valor, t.ibs_uf?.valor, t.ibs_mun?.valor], 2))}
                            <span className="block text-tinta-3">{pct(aliquota)}{t.cbs?.reducao ? ` · red. ${pct(t.cbs.reducao)}` : ""}</span>
                          </>
                        ) : (
                          <span className="text-trava">não destacado</span>
                        )}
                      </td>
                      <td className="px-4 py-3 text-right align-top">
                        <p className={`num font-mono font-semibold ${s.tom === "credito" ? "text-credito" : s.tom === "trava" ? "text-trava" : "text-tinta-3"}`}>
                          {c && !zero(c.total) ? brl(c.total) : "—"}
                        </p>
                        <Selo tom={s.tom} className="mt-1">
                          {s.nome}
                          {c?.estimado ? " · estimado" : ""}
                        </Selo>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>

          <footer className="mx-6 mt-4 grid gap-3 rounded-xl bg-papel/70 p-4 text-sm sm:grid-cols-4">
            <div>
              <p className="text-xs text-tinta-3">Valor da nota</p>
              <p className="num font-mono font-semibold">{brl(nota.totais.valor_nota)}</p>
            </div>
            <div>
              <p className="text-xs text-tinta-3">Crédito</p>
              <p className="num font-mono font-semibold text-credito">{brl(n.credito.apropriavel)}</p>
            </div>
            <div>
              <p className="text-xs text-tinta-3">Travado</p>
              <p className={`num font-mono font-semibold ${zero(n.credito.travado) ? "text-tinta-3" : "text-trava"}`}>{brl(n.credito.travado)}</p>
            </div>
            <div>
              <p className="text-xs text-tinta-3">Sem direito</p>
              <p className="num font-mono font-semibold text-tinta-2">{brl(n.credito.sem_direito)}</p>
            </div>
          </footer>

        </article>

        <aside className="space-y-4">
          {n.caso_id && n.caso && (
            <Cartao className="p-5">
              <p className="text-xs uppercase tracking-[0.18em] text-tinta-3">Pendência</p>
              <div className="mt-2 flex items-center justify-between">
                <Selo tom={ESTADOS[n.caso].tom}>{ESTADOS[n.caso].nome}</Selo>
                <Link href={`/app/pendencias/${n.caso_id}`} className="text-sm font-medium text-tinta hover:text-credito">
                  Abrir e cobrar →
                </Link>
              </div>
              <p className="mt-2 text-xs text-tinta-2">{ESTADOS[n.caso].explica}</p>
            </Cartao>
          )}

          {n.achados.length === 0 ? (
            <Cartao className="p-5">
              <p className="font-display text-lg font-semibold text-credito">Nada a corrigir</p>
              <p className="mt-1 text-sm text-tinta-2">A nota passou nas 16 conferências.</p>
            </Cartao>
          ) : (
            <Cartao className="p-5">
              <p className="font-display text-lg font-semibold">O que achamos</p>
              <ul className="mt-3 space-y-3">
                {[...travas, ...alertas].map((a, i) => (
                  <li key={i} className={`rounded-xl p-3 ${a.gravidade === "trava" ? "bg-trava-suave" : "bg-alerta-suave"}`}>
                    <p className={`text-sm font-medium ${a.gravidade === "trava" ? "text-trava" : "text-alerta"}`}>
                      {a.titulo}
                      {a.item && <span className="font-normal"> · item {a.item}</span>}
                    </p>
                    <p className="mt-1 text-xs leading-relaxed text-tinta-2">{a.detalhe || a.explicacao}</p>
                  </li>
                ))}
              </ul>
            </Cartao>
          )}

          <Cartao className="p-5">
            <p className="text-xs uppercase tracking-[0.18em] text-tinta-3">Arquivo</p>
            <p className="mt-1 truncate font-mono text-xs" title={n.arquivo}>
              {n.arquivo}
            </p>
            <a href={`/api/notas/${n.id}/xml`} className="mt-3 inline-block text-sm font-medium underline underline-offset-4 hover:text-credito">
              Baixar o XML original
            </a>
            {n.eventos.length > 0 && (
              <div className="mt-4">
                <Linha eventos={n.eventos} />
              </div>
            )}
          </Cartao>
        </aside>
      </div>
    </>
  );
}
