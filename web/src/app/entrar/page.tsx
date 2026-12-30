"use client";

import Link from "next/link";
import { useRouter } from "next/navigation";
import { useState } from "react";
import { EscolherPapel } from "@/components/botao-demo";
import { Marca } from "@/components/logo";
import { Botao } from "@/components/ui";
import { mensagem, post } from "@/lib/api";

export default function Entrar() {
  const router = useRouter();
  const [email, setEmail] = useState("");
  const [senha, setSenha] = useState("");
  const [erro, setErro] = useState("");
  const [enviando, setEnviando] = useState(false);

  async function entrar(e: React.FormEvent) {
    e.preventDefault();
    setErro("");
    setEnviando(true);
    try {
      await post("/api/entrar", { email, senha });
      router.push("/app");
    } catch (falha) {
      setErro(mensagem(falha));
      setEnviando(false);
    }
  }

  return (
    <main className="mx-auto grid min-h-screen max-w-5xl items-center gap-12 px-5 py-10 lg:grid-cols-2">
      <div>
        <Link href="/" aria-label="Voltar para o início">
          <Marca />
        </Link>
        <h1 className="mt-10 font-display text-4xl font-semibold tracking-tight">Entrar</h1>
        <form onSubmit={entrar} className="mt-6 space-y-4" noValidate>
          <label className="block">
            <span className="text-sm text-tinta-2">E-mail</span>
            <input
              type="email"
              autoComplete="username"
              required
              value={email}
              onChange={(e) => setEmail(e.target.value)}
              className="mt-1 h-11 w-full rounded-lg bg-cartao px-3 ring-1 ring-linha-forte outline-none focus:ring-2 focus:ring-azul"
            />
          </label>
          <label className="block">
            <span className="text-sm text-tinta-2">Senha</span>
            <input
              type="password"
              autoComplete="current-password"
              required
              value={senha}
              onChange={(e) => setSenha(e.target.value)}
              className="mt-1 h-11 w-full rounded-lg bg-cartao px-3 ring-1 ring-linha-forte outline-none focus:ring-2 focus:ring-azul"
            />
          </label>
          {erro && (
            <p role="alert" className="rounded-lg bg-trava-suave px-3 py-2 text-sm text-trava">
              {erro}
            </p>
          )}
          <Botao type="submit" disabled={enviando || !email || !senha} className="w-full h-11">
            {enviando ? "Entrando…" : "Entrar"}
          </Botao>
          <p className="text-xs text-tinta-3">Depois de 5 senhas erradas, o e-mail fica bloqueado por 15 minutos.</p>
        </form>
      </div>

      <div className="rounded-3xl bg-papel-2/70 p-6 ring-1 ring-linha sm:p-8">
        <p className="text-xs uppercase tracking-[0.18em] text-tinta-3">Demonstração</p>
        <h2 className="mt-2 font-display text-2xl font-semibold tracking-tight">Padaria Trigo Bom, abril de 2027</h2>
        <p className="mt-2 text-sm leading-relaxed text-tinta-2">
          Quatro meses de notas de 9 fornecedores fictícios, com crédito travado, cobrança atrasada e fornecedor do Simples que parece barato. Cada papel
          vê e pode fazer coisas diferentes.
        </p>
        <div className="mt-6">
          <EscolherPapel compacto />
        </div>
        <p className="mt-4 text-xs text-tinta-3">
          Também dá para entrar com senha: <span className="font-mono">rita@trigobom.example</span> / <span className="font-mono">demo-credito-certo</span>
        </p>
      </div>
    </main>
  );
}
