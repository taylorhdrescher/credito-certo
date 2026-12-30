import Link from "next/link";
import { Marca } from "@/components/logo";
import { Simulador } from "@/components/simulador";

export const metadata = { title: "Simulador do Simples" };

export default function SimuladorPublico() {
  return (
    <div className="mx-auto max-w-6xl px-5 py-6">
      <header className="mb-10 flex items-center justify-between">
        <Link href="/" aria-label="Início">
          <Marca />
        </Link>
        <Link href="/entrar" className="rounded-lg bg-tinta px-4 py-2 text-sm font-medium text-cartao hover:bg-noite">
          Entrar
        </Link>
      </header>
      <p className="text-xs uppercase tracking-[0.18em] text-tinta-3">Para o pequeno fornecedor que vende para empresas</p>
      <h1 className="mt-2 max-w-3xl font-display text-4xl font-semibold tracking-tight sm:text-5xl">Ficar no Simples ou ir para o híbrido em 2027?</h1>
      <p className="mt-3 mb-10 max-w-2xl text-tinta-2">
        No Simples o seu cliente empresa leva pouco crédito. No híbrido você recolhe a CBS e o IBS por fora, paga mais, e ele leva o crédito cheio. Mexa
        nos números do seu negócio.
      </p>
      <Simulador />
    </div>
  );
}
