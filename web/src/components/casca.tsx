"use client";

import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import { motion } from "motion/react";
import { createContext, useContext, useEffect, useState } from "react";
import { api, ApiError, GRAVOU, post } from "@/lib/api";
import { cnpj, data } from "@/lib/formato";
import { PAPEIS } from "@/lib/rotulos";
import type { Eu, Painel } from "@/lib/tipos";
import { Marca } from "./logo";

const ContextoEu = createContext<Eu | null>(null);

/** Quem entrou (só existe dentro da área logada). */
export function useEu() {
  const eu = useContext(ContextoEu);
  if (!eu) throw new Error("useEu fora da casca");
  return eu;
}

const MENU = [
  { href: "/app", nome: "Painel", icone: "M3 13h8V3H3zm10 8h8V11h-8zM3 21h8v-6H3zm10-18v6h8V3z" },
  { href: "/app/notas", nome: "Notas", icone: "M6 2h9l5 5v15H6zM14 2v6h6M9 13h8M9 17h6" },
  { href: "/app/pendencias", nome: "Pendências", icone: "M12 9v4m0 4h.01M10.3 3.9 1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z" },
  { href: "/app/fornecedores", nome: "Fornecedores", icone: "M3 21V8l6-4 6 4v13M15 21V11h6v10M7 12h4M7 16h4" },
  { href: "/app/simulador", nome: "Simulador", icone: "M4 20V10m8 10V4m8 16v-7M2 20h20" },
  { href: "/app/regras", nome: "Regras", icone: "M4 4h16v16H4zM8 9h8M8 13h8M8 17h4" },
];

export function Casca({ children }: { children: React.ReactNode }) {
  const router = useRouter();
  const caminho = usePathname();
  const [eu, setEu] = useState<Eu | null>(null);
  const [pendentes, setPendentes] = useState<{ total: number; atrasadas: number } | null>(null);
  // O menu do celular lembra em que página foi aberto: mudou de página, fecha sozinho.
  const [menuEm, setMenuEm] = useState<string | null>(null);
  const menuAberto = menuEm === caminho;

  useEffect(() => {
    api<Eu>("/api/eu")
      .then(setEu)
      .catch((e) => {
        if (e instanceof ApiError && e.status === 401) router.replace("/entrar");
      });
  }, [router]);

  // O contador de pendências do menu: atualiza depois de cada gravação.
  useEffect(() => {
    if (!eu) return;
    const atualizar = () =>
      api<Painel>("/api/painel")
        .then((p) => setPendentes({ total: p.pendencias.abertas + p.pendencias.cobradas, atrasadas: p.pendencias.atrasadas }))
        .catch(() => {});
    atualizar();
    window.addEventListener(GRAVOU, atualizar);
    return () => window.removeEventListener(GRAVOU, atualizar);
  }, [eu]);

  async function sair() {
    await post("/api/sair").catch(() => {});
    router.replace("/entrar");
  }

  if (!eu) {
    return (
      <div className="grid min-h-screen place-items-center">
        <div className="h-8 w-8 animate-spin rounded-full border-2 border-linha-forte border-t-credito" aria-label="Carregando" />
      </div>
    );
  }

  const ativo = (href: string) => (href === "/app" ? caminho === "/app" : caminho.startsWith(href));

  return (
    <ContextoEu.Provider value={eu}>
      <div className="lg:grid lg:grid-cols-[248px_1fr] min-h-screen">
        <aside
          className={`nao-imprime fixed inset-y-0 left-0 z-40 w-[248px] border-r border-linha bg-papel/95 backdrop-blur transition-transform lg:sticky lg:top-0 lg:h-screen lg:translate-x-0 ${menuAberto ? "translate-x-0" : "-translate-x-full"}`}
        >
          <div className="flex h-full flex-col px-4 py-5">
            <Link href="/app" className="px-2">
              <Marca />
            </Link>
            <div className="mt-6 rounded-xl bg-cartao px-3 py-2.5 ring-1 ring-linha">
              <p className="truncate text-sm font-medium">{eu.empresa.nome}</p>
              <p className="font-mono text-[11px] text-tinta-3">{cnpj(eu.empresa.cnpj)}</p>
            </div>
            <nav className="mt-5 space-y-0.5" aria-label="Menu">
              {MENU.map((m) => (
                <Link
                  key={m.href}
                  href={m.href}
                  aria-current={ativo(m.href) ? "page" : undefined}
                  className={`relative flex items-center gap-3 rounded-lg px-3 py-2 text-sm transition-colors ${ativo(m.href) ? "text-tinta font-medium" : "text-tinta-2 hover:text-tinta hover:bg-papel-2"}`}
                >
                  {ativo(m.href) && <motion.span layoutId="menu-ativo" className="absolute inset-0 rounded-lg bg-cartao ring-1 ring-linha shadow-sm" />}
                  <svg viewBox="0 0 24 24" className="relative h-[18px] w-[18px]" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                    <path d={m.icone} />
                  </svg>
                  <span className="relative flex-1">{m.nome}</span>
                  {m.href === "/app/pendencias" && pendentes && pendentes.total > 0 && (
                    <span
                      className={`relative rounded-full px-1.5 font-mono text-[11px] ${pendentes.atrasadas ? "bg-trava text-cartao" : "bg-papel-3 text-tinta"}`}
                      title={pendentes.atrasadas ? `${pendentes.atrasadas} atrasada(s)` : undefined}
                    >
                      {pendentes.total}
                    </span>
                  )}
                </Link>
              ))}
            </nav>
            <div className="mt-auto space-y-3">
              {eu.demo && (
                <div className="rounded-xl bg-alerta-suave px-3 py-2 text-xs text-alerta">
                  <b>Demonstração.</b> Aqui hoje é {data(eu.hoje)}: a CBS já está valendo.
                </div>
              )}
              <div className="flex items-center gap-3 px-1">
                <span className="grid h-9 w-9 shrink-0 place-items-center rounded-full bg-tinta font-display text-sm text-cartao">{eu.nome.slice(0, 1)}</span>
                <div className="min-w-0 flex-1">
                  <p className="truncate text-sm font-medium">{eu.nome}</p>
                  <p className="truncate text-xs text-tinta-3">{PAPEIS[eu.papel].nome}</p>
                </div>
                <button onClick={sair} className="rounded-lg px-2 py-1 text-xs text-tinta-2 hover:bg-papel-2 hover:text-tinta">
                  Sair
                </button>
              </div>
            </div>
          </div>
        </aside>

        {menuAberto && <button aria-label="Fechar menu" className="fixed inset-0 z-30 bg-tinta/20 lg:hidden" onClick={() => setMenuEm(null)} />}

        <div className="min-w-0">
          <div className="nao-imprime sticky top-0 z-20 flex items-center justify-between border-b border-linha bg-papel/90 px-4 py-3 backdrop-blur lg:hidden">
            <Marca />
            <button onClick={() => setMenuEm(caminho)} className="rounded-lg px-3 py-1.5 text-sm ring-1 ring-linha-forte">
              Menu
            </button>
          </div>
          <main className="mx-auto max-w-6xl px-4 py-8 sm:px-8">{children}</main>
        </div>
      </div>
    </ContextoEu.Provider>
  );
}
