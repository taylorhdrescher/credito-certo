"use client";

import Link from "next/link";
import { AnimatePresence, motion } from "motion/react";
import { useRef, useState } from "react";
import { enviarArquivos, mensagem } from "@/lib/api";
import { brl, zero } from "@/lib/formato";
import type { Exemplo, ResultadoArquivo } from "@/lib/tipos";
import { useApi } from "@/lib/use-api";
import { Botao, useAviso } from "./ui";

const LIMITE = 80 * 1024 * 1024;

/**
 * Área para soltar XML e ZIP. Cada arquivo volta com o resultado dele
 * (importada, repetida ou recusada) e um arquivo ruim não derruba o lote.
 */
export function Importar({ aoImportar }: { aoImportar: () => void }) {
  const avisar = useAviso();
  const entrada = useRef<HTMLInputElement>(null);
  const [arrastando, setArrastando] = useState(false);
  const [enviando, setEnviando] = useState<number | null>(null);
  const [resultados, setResultados] = useState<ResultadoArquivo[]>([]);
  const { dados: exemplos } = useApi<Exemplo[]>("/api/exemplos");

  async function enviar(lista: File[]) {
    const arquivos = lista.filter((a) => /\.(xml|zip)$/i.test(a.name));
    if (arquivos.length === 0) {
      avisar("Mande arquivos .xml ou .zip.", "erro");
      return;
    }
    if (arquivos.reduce((s, a) => s + a.size, 0) > LIMITE) {
      avisar("Passou de 80 MB. Mande em lotes menores.", "erro");
      return;
    }
    setEnviando(arquivos.length);
    try {
      const r = await enviarArquivos<ResultadoArquivo[]>("/api/notas", arquivos);
      setResultados(r);
      const novas = r.filter((x) => x.situacao === "importada").length;
      avisar(novas ? `${novas} nota(s) importada(s).` : "Nenhuma nota nova.");
      aoImportar();
    } catch (e) {
      avisar(mensagem(e), "erro");
    } finally {
      setEnviando(null);
    }
  }

  return (
    <div>
      <div
        onDragOver={(e) => {
          e.preventDefault();
          setArrastando(true);
        }}
        onDragLeave={() => setArrastando(false)}
        onDrop={(e) => {
          e.preventDefault();
          setArrastando(false);
          enviar(Array.from(e.dataTransfer.files));
        }}
        className={`relative overflow-hidden rounded-2xl border-2 border-dashed px-6 py-8 text-center transition-colors ${arrastando ? "border-credito bg-credito-suave" : "border-linha-forte bg-cartao/60"}`}
      >
        <motion.div animate={{ y: arrastando ? -4 : 0, rotate: arrastando ? -3 : 0 }} className="mx-auto mb-3 h-12 w-10">
          <svg viewBox="0 0 40 48" className="h-full w-full" aria-hidden="true">
            <path d="M4 2h22l10 10v34H4z" fill="var(--color-cartao)" stroke="var(--color-tinta)" strokeWidth="2.5" strokeLinejoin="round" />
            <path d="M26 2v10h10" fill="none" stroke="var(--color-tinta)" strokeWidth="2.5" strokeLinejoin="round" />
            <text x="20" y="35" textAnchor="middle" className="fill-credito font-mono text-[10px] font-bold">
              XML
            </text>
          </svg>
        </motion.div>
        <p className="font-medium">{enviando ? `Lendo ${enviando} arquivo(s)…` : "Solte aqui os XML das notas de compra (ou o ZIP do contador)"}</p>
        <p className="mt-1 text-sm text-tinta-3">Até 500 arquivos por vez. Nota repetida é reconhecida e não conta duas vezes.</p>
        <Botao variante="secundario" className="mt-4" disabled={enviando !== null} onClick={() => entrada.current?.click()}>
          Escolher arquivos
        </Botao>
        <input
          ref={entrada}
          type="file"
          multiple
          accept=".xml,.zip,application/xml,text/xml,application/zip"
          className="sr-only"
          onChange={(e) => {
            enviar(Array.from(e.target.files ?? []));
            e.target.value = "";
          }}
        />
        {enviando !== null && <div className="absolute inset-x-0 bottom-0 h-1 bg-credito animate-pulsar" />}
      </div>

      {exemplos && exemplos.length > 0 && (
        <div className="mt-3 rounded-xl bg-alerta-suave px-4 py-3 text-sm text-tinta-2">
          <b className="text-alerta">Sem XML à mão?</b> Baixe um exemplo e solte aqui:{" "}
          {exemplos.map((ex, i) => (
            <span key={ex.nome}>
              {i > 0 && " · "}
              <a href={`/api/exemplos/${ex.nome}`} title={ex.descricao} className="font-mono text-xs text-tinta underline underline-offset-4 hover:text-credito">
                {ex.nome}
              </a>
            </span>
          ))}
        </div>
      )}

      <AnimatePresence>
        {resultados.length > 0 && (
          <motion.ul initial={{ opacity: 0, height: 0 }} animate={{ opacity: 1, height: "auto" }} exit={{ opacity: 0, height: 0 }} className="mt-4 space-y-2">
            {resultados.map((r, i) => (
              <motion.li
                key={r.arquivo + i}
                initial={{ opacity: 0, x: -12 }}
                animate={{ opacity: 1, x: 0 }}
                transition={{ delay: i * 0.05 }}
                className="flex flex-wrap items-center gap-x-4 gap-y-1 rounded-xl bg-cartao px-4 py-3 ring-1 ring-linha"
              >
                <span
                  className={`grid h-7 w-7 place-items-center rounded-full text-sm font-bold ${r.situacao === "recusada" ? "bg-trava-suave text-trava" : r.situacao === "duplicada" ? "bg-papel-2 text-tinta-3" : r.travas ? "bg-alerta-suave text-alerta" : "bg-credito-suave text-credito"}`}
                  aria-hidden="true"
                >
                  {r.situacao === "recusada" ? "✕" : r.situacao === "duplicada" ? "=" : r.travas ? "!" : "✓"}
                </span>
                <div className="min-w-0 flex-1">
                  <p className="truncate text-sm font-medium">
                    {r.fornecedor ? `${r.fornecedor} · NF ${r.numero}` : r.arquivo}
                  </p>
                  <p className="text-xs text-tinta-2">
                    {r.mensagem}
                    {r.aviso && <span className="text-alerta"> {r.aviso}</span>}
                  </p>
                </div>
                {r.situacao === "importada" && (
                  <div className="text-right font-mono text-xs">
                    <p className="text-credito">+ {brl(r.apropriavel)}</p>
                    {!zero(r.travado) && <p className="text-trava">travado {brl(r.travado)}</p>}
                  </div>
                )}
                {r.nota_id && (
                  <Link href={`/app/notas/${r.nota_id}`} className="text-xs text-tinta-3 hover:text-tinta">
                    abrir →
                  </Link>
                )}
              </motion.li>
            ))}
          </motion.ul>
        )}
      </AnimatePresence>
    </div>
  );
}
