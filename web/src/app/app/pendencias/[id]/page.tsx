"use client";

import Link from "next/link";
import { useParams } from "next/navigation";
import { AnimatePresence, motion } from "motion/react";
import { useState } from "react";
import { Linha } from "@/components/linha-do-tempo";
import { Botao, Cartao, Carimbo, Carregando, ErroCarga, Selo, useAviso } from "@/components/ui";
import { mensagem, post } from "@/lib/api";
import { brl, cnpj, data, dias, quando } from "@/lib/formato";
import { ESTADOS } from "@/lib/rotulos";
import type { CasoDetalhe } from "@/lib/tipos";
import { useApi } from "@/lib/use-api";

export default function Caso() {
  const { id } = useParams<{ id: string }>();
  const avisar = useAviso();
  const { dados: c, erro, recarregar, setDados } = useApi<CasoDetalhe>(`/api/pendencias/${id}`);
  const [descartando, setDescartando] = useState(false);
  const [motivo, setMotivo] = useState("");
  const [enviando, setEnviando] = useState(false);

  async function acao(caminho: string, corpo: unknown, ok: string) {
    setEnviando(true);
    try {
      setDados(await post<CasoDetalhe>(caminho, corpo));
      avisar(ok);
      setDescartando(false);
    } catch (e) {
      avisar(mensagem(e), "erro");
    } finally {
      setEnviando(false);
    }
  }

  async function copiar() {
    if (!c) return;
    try {
      await navigator.clipboard.writeText(c.carta);
      avisar("Carta copiada. Cole no e-mail ou no WhatsApp do fornecedor.");
    } catch {
      avisar("Não deu para copiar. Selecione o texto e copie.", "erro");
    }
  }

  if (erro && !c) return <ErroCarga mensagem={erro} tentar={recarregar} />;
  if (!c) return <Carregando linhas={4} />;
  const aberto = c.estado === "aberta" || c.estado === "cobrada";
  const motivoOk = motivo.replace(/[^0-9A-Za-zÀ-ÿ]/g, "").length >= 10;

  return (
    <>
      <Link href="/app/pendencias" className="text-sm text-tinta-3 hover:text-tinta">
        ← Pendências
      </Link>

      <header className="mt-4 mb-6 flex flex-wrap items-start justify-between gap-4">
        <div>
          <div className="flex flex-wrap items-center gap-2">
            <Selo tom={ESTADOS[c.estado].tom}>{ESTADOS[c.estado].nome}</Selo>
            {c.atrasado && <Selo tom="trava">sem resposta há mais de 7 dias</Selo>}
          </div>
          <h1 className="mt-2 font-display text-3xl font-semibold tracking-tight">{c.fornecedor.nome}</h1>
          <p className="font-mono text-xs text-tinta-3">
            {cnpj(c.fornecedor.cnpj)} · {c.fornecedor.regime} ·{" "}
            <Link href={`/app/notas/${c.nota_id}`} className="underline underline-offset-4 hover:text-tinta">
              NF {c.numero} de {data(c.emitida_em)}
            </Link>
          </p>
        </div>
        <div className="text-right">
          <p className="text-xs text-tinta-3">{c.estado === "resolvida" ? "Crédito recuperado" : c.estado === "descartada" ? "Crédito perdido" : "Crédito em risco"}</p>
          <p className={`num font-display text-4xl font-semibold ${c.estado === "resolvida" ? "text-credito" : c.estado === "descartada" ? "text-tinta-3" : "text-trava"}`}>
            {brl(c.estado === "resolvida" ? c.recuperado : c.em_risco)}
          </p>
          <p className="text-xs text-tinta-3">
            aberta há {dias(c.dias_aberto)} · {c.cobrancas} cobrança(s)
          </p>
        </div>
      </header>

      <div className="grid gap-6 xl:grid-cols-[minmax(0,1fr)_340px]">
        <div className="space-y-4">
          <Cartao className="relative overflow-hidden">
            <div className="flex items-center justify-between border-b border-linha px-5 py-3">
              <p className="text-sm font-medium">Carta para o fornecedor</p>
              <Botao variante="secundario" onClick={copiar} className="h-8 px-3 text-xs">
                Copiar texto
              </Botao>
            </div>
            <pre className="pauta max-h-[460px] overflow-auto px-5 py-4 font-sans text-[14px] leading-8 whitespace-pre-wrap text-tinta rolagem-fina">{c.carta}</pre>
            <AnimatePresence>
              {c.estado === "resolvida" && (
                <motion.div initial={{ opacity: 0, scale: 1.6 }} animate={{ opacity: 1, scale: 1 }} className="pointer-events-none absolute right-8 top-16">
                  <span className="block scale-[1.8] origin-top-right">
                    <Carimbo tom="credito">resolvida</Carimbo>
                  </span>
                </motion.div>
              )}
            </AnimatePresence>
          </Cartao>

          <Cartao className="p-5">
            <p className="font-display text-lg font-semibold">O que está errado na nota</p>
            <ul className="mt-3 space-y-3">
              {c.achados.map((a, i) => (
                <li key={i} className={`rounded-xl p-3 ${a.gravidade === "trava" ? "bg-trava-suave" : "bg-alerta-suave"}`}>
                  <p className={`text-sm font-medium ${a.gravidade === "trava" ? "text-trava" : "text-alerta"}`}>
                    {a.titulo}
                    {a.item && <span className="font-normal"> · item {a.item}</span>}
                  </p>
                  <p className="mt-1 text-xs leading-relaxed text-tinta-2">{a.detalhe || a.explicacao}</p>
                  <p className="mt-2 text-xs text-tinta">
                    <b>O que pedir:</b> {a.pedido}
                  </p>
                </li>
              ))}
            </ul>
          </Cartao>
        </div>

        <aside className="space-y-4">
          <Cartao className="p-5">
            <p className="font-display text-lg font-semibold">{aberto ? "Próximo passo" : "Encerrada"}</p>
            {aberto ? (
              <>
                <p className="mt-1 text-sm text-tinta-2">
                  {c.ultima_cobranca
                    ? `Última cobrança em ${quando(c.ultima_cobranca)}. Dá para cobrar de novo a cada 24 horas.`
                    : "Copie a carta, mande para o fornecedor e registre a cobrança aqui."}
                </p>
                <div className="mt-4 flex flex-col gap-2">
                  {c.pode_cobrar && (
                    <Botao disabled={enviando} onClick={() => acao(`/api/pendencias/${c.id}/cobrar`, {}, "Cobrança registrada.")}>
                      {c.cobrancas ? "Registrar nova cobrança" : "Registrar que cobrei"}
                    </Botao>
                  )}
                  {c.pode_descartar && !descartando && (
                    <Botao variante="fantasma" onClick={() => setDescartando(true)}>
                      Desistir deste crédito…
                    </Botao>
                  )}
                  {!c.pode_cobrar && !c.pode_descartar && <p className="text-xs text-tinta-3">Seu papel só acompanha esta pendência.</p>}
                </div>
                <AnimatePresence>
                  {descartando && (
                    <motion.form
                      initial={{ opacity: 0, height: 0 }}
                      animate={{ opacity: 1, height: "auto" }}
                      exit={{ opacity: 0, height: 0 }}
                      className="overflow-hidden"
                      onSubmit={(e) => {
                        e.preventDefault();
                        acao(`/api/pendencias/${c.id}/descartar`, { motivo }, "Pendência descartada.");
                      }}
                    >
                      <label className="mt-4 block text-sm">
                        <span className="text-tinta-2">Por que desistir? Fica registrado no histórico.</span>
                        <textarea
                          value={motivo}
                          onChange={(e) => setMotivo(e.target.value)}
                          rows={3}
                          className="mt-1 w-full rounded-lg bg-papel/60 p-2 text-sm ring-1 ring-linha-forte outline-none focus:ring-2 focus:ring-azul"
                          placeholder="Ex.: o fornecedor fechou e não emite mais nota."
                        />
                      </label>
                      <div className="mt-2 flex gap-2">
                        <Botao type="submit" variante="perigo" disabled={!motivoOk || enviando} className="flex-1">
                          Descartar {brl(c.em_risco)}
                        </Botao>
                        <Botao type="button" variante="secundario" onClick={() => setDescartando(false)}>
                          Voltar
                        </Botao>
                      </div>
                      {!motivoOk && motivo && <p className="mt-1 text-xs text-tinta-3">Escreva um motivo um pouco maior.</p>}
                    </motion.form>
                  )}
                </AnimatePresence>
              </>
            ) : (
              <p className="mt-1 text-sm text-tinta-2">
                {c.estado === "resolvida" ? (
                  <>
                    A nota corrigida chegou
                    {c.substituta_id && (
                      <>
                        {" "}
                        (
                        <Link href={`/app/notas/${c.substituta_id}`} className="underline underline-offset-4">
                          abrir
                        </Link>
                        )
                      </>
                    )}{" "}
                    e o crédito entrou.
                  </>
                ) : (
                  <>Motivo: {c.motivo_descarte}</>
                )}
              </p>
            )}
          </Cartao>

          <Cartao className="p-5">
            <p className="mb-4 font-display text-lg font-semibold">Histórico</p>
            <Linha eventos={c.eventos} />
          </Cartao>
        </aside>
      </div>
    </>
  );
}
