"use client";

import { useRouter } from "next/navigation";
import { useState } from "react";
import { mensagem, post } from "@/lib/api";
import { PAPEIS } from "@/lib/rotulos";
import type { Papel } from "@/lib/tipos";
import { useAviso } from "./ui";

/** Entra na padaria de demonstração com um dos três papéis, sem senha. */
export function EscolherPapel({ compacto = false }: { compacto?: boolean }) {
  const router = useRouter();
  const avisar = useAviso();
  const [entrando, setEntrando] = useState<Papel | null>(null);

  async function entrar(papel: Papel) {
    setEntrando(papel);
    try {
      await post("/api/demo/entrar", { papel });
      router.push("/app");
    } catch (e) {
      avisar(mensagem(e), "erro");
      setEntrando(null);
    }
  }

  return (
    <div className={`grid gap-2 ${compacto ? "" : "sm:grid-cols-3"}`}>
      {(Object.keys(PAPEIS) as Papel[]).map((papel) => {
        const p = PAPEIS[papel];
        return (
          <button
            key={papel}
            onClick={() => entrar(papel)}
            disabled={entrando !== null}
            className="group relative rounded-xl bg-cartao px-4 py-3 text-left ring-1 ring-linha transition hover:-translate-y-0.5 hover:ring-tinta/30 hover:shadow-[0_14px_30px_-20px_rgb(20_33_27/0.5)] disabled:opacity-60"
          >
            <span className="flex items-center justify-between">
              <span className="font-medium">{p.nome}</span>
              <span className="text-tinta-3 transition group-hover:translate-x-0.5 group-hover:text-tinta" aria-hidden="true">
                {entrando === papel ? "…" : "→"}
              </span>
            </span>
            <span className="mt-0.5 block text-xs text-tinta-3">
              {p.quem} · {p.faz}
            </span>
          </button>
        );
      })}
    </div>
  );
}
