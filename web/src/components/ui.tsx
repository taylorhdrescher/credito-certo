"use client";

import Link from "next/link";
import { AnimatePresence, motion } from "motion/react";
import { createContext, useCallback, useContext, useMemo, useState } from "react";
import { TONS, type Tom } from "@/lib/rotulos";

type Variante = "primario" | "secundario" | "fantasma" | "perigo";

const VARIANTES: Record<Variante, string> = {
  primario: "bg-tinta text-cartao hover:bg-noite shadow-[0_1px_0_rgb(255_255_255/0.15)_inset,0_6px_18px_-8px_rgb(20_33_27/0.6)]",
  secundario: "bg-cartao text-tinta ring-1 ring-linha-forte hover:ring-tinta/40",
  fantasma: "text-tinta-2 hover:text-tinta hover:bg-papel-2",
  perigo: "bg-trava text-cartao hover:bg-trava-2",
};

export function classesBotao(variante: Variante = "primario", extra = "") {
  return `inline-flex items-center justify-center gap-2 rounded-lg px-4 h-10 text-sm font-medium transition active:translate-y-px disabled:opacity-50 disabled:pointer-events-none ${VARIANTES[variante]} ${extra}`;
}

export function Botao({
  variante = "primario",
  className = "",
  ...props
}: React.ButtonHTMLAttributes<HTMLButtonElement> & { variante?: Variante }) {
  return <button {...props} className={classesBotao(variante, className)} />;
}

export function BotaoLink({ variante = "primario", className = "", ...props }: React.ComponentProps<typeof Link> & { variante?: Variante }) {
  return <Link {...props} className={classesBotao(variante, className)} />;
}

export function Selo({ tom = "neutro", children, className = "" }: { tom?: Tom; children: React.ReactNode; className?: string }) {
  return (
    <span className={`inline-flex items-center gap-1.5 rounded-full px-2.5 py-0.5 text-xs font-medium whitespace-nowrap ${TONS[tom]} ${className}`}>
      {children}
    </span>
  );
}

/** Carimbo de borracha, levemente torto, como no papel. */
export function Carimbo({ tom, children, inclinacao = -8 }: { tom: "credito" | "trava" | "alerta"; children: React.ReactNode; inclinacao?: number }) {
  const cor = { credito: "text-credito", trava: "text-trava", alerta: "text-alerta" }[tom];
  return (
    <span className={`carimbo inline-block px-2 py-0.5 text-[11px] ${cor}`} style={{ transform: `rotate(${inclinacao}deg)` }}>
      {children}
    </span>
  );
}

export function Cartao({ children, className = "" }: { children: React.ReactNode; className?: string }) {
  return <section className={`rounded-2xl bg-cartao ring-1 ring-linha shadow-[0_1px_2px_rgb(20_33_27/0.04),0_12px_32px_-20px_rgb(20_33_27/0.25)] ${className}`}>{children}</section>;
}

export function Titulo({ sobre, titulo, children }: { sobre?: string; titulo: string; children?: React.ReactNode }) {
  return (
    <header className="flex flex-wrap items-end justify-between gap-4 mb-6">
      <div>
        {sobre && <p className="text-xs uppercase tracking-[0.18em] text-tinta-3 mb-1">{sobre}</p>}
        <h1 className="font-display text-3xl sm:text-4xl font-semibold tracking-tight">{titulo}</h1>
      </div>
      {children && <div className="flex flex-wrap items-center gap-2">{children}</div>}
    </header>
  );
}

export function Vazio({ titulo, children }: { titulo: string; children?: React.ReactNode }) {
  return (
    <div className="rounded-2xl border border-dashed border-linha-forte px-6 py-12 text-center">
      <p className="font-display text-lg">{titulo}</p>
      {children && <div className="mt-2 text-sm text-tinta-2">{children}</div>}
    </div>
  );
}

export function Carregando({ linhas = 3 }: { linhas?: number }) {
  return (
    <div className="space-y-3" aria-busy="true" aria-label="Carregando">
      {Array.from({ length: linhas }, (_, i) => (
        <div key={i} className="h-16 rounded-xl bg-papel-2 animate-pulsar" style={{ animationDelay: `${i * 120}ms` }} />
      ))}
    </div>
  );
}

export function ErroCarga({ mensagem, tentar }: { mensagem: string; tentar?: () => void }) {
  return (
    <div role="alert" className="rounded-2xl bg-trava-suave px-5 py-4 text-sm text-trava flex flex-wrap items-center justify-between gap-3">
      <span>{mensagem}</span>
      {tentar && (
        <Botao variante="secundario" onClick={tentar}>
          Tentar de novo
        </Botao>
      )}
    </div>
  );
}

/* Avisos (toasts) */

type Aviso = { id: number; texto: string; tom: "ok" | "erro" };
const ContextoAvisos = createContext<(texto: string, tom?: Aviso["tom"]) => void>(() => {});

export function useAviso() {
  return useContext(ContextoAvisos);
}

export function Avisos({ children }: { children: React.ReactNode }) {
  const [avisos, setAvisos] = useState<Aviso[]>([]);
  const avisar = useCallback((texto: string, tom: Aviso["tom"] = "ok") => {
    const id = Date.now() + Math.random();
    setAvisos((a) => [...a.slice(-2), { id, texto, tom }]);
    setTimeout(() => setAvisos((a) => a.filter((x) => x.id !== id)), 4200);
  }, []);
  const valor = useMemo(() => avisar, [avisar]);
  return (
    <ContextoAvisos.Provider value={valor}>
      {children}
      <div className="fixed bottom-5 left-1/2 -translate-x-1/2 z-50 flex flex-col items-center gap-2 pointer-events-none nao-imprime" aria-live="polite">
        <AnimatePresence>
          {avisos.map((a) => (
            <motion.div
              key={a.id}
              initial={{ opacity: 0, y: 16, scale: 0.96 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={{ opacity: 0, y: 8, scale: 0.98 }}
              className={`rounded-xl px-4 py-2.5 text-sm shadow-lg ${a.tom === "ok" ? "bg-tinta text-cartao" : "bg-trava text-cartao"}`}
            >
              {a.texto}
            </motion.div>
          ))}
        </AnimatePresence>
      </div>
    </ContextoAvisos.Provider>
  );
}
