import Link from "next/link";
import { EscolherPapel } from "@/components/botao-demo";
import { ComparadorVivo } from "@/components/comparador-vivo";
import { Marca } from "@/components/logo";
import { NotaViva } from "@/components/nota-viva";
import { FONTES, LEITURAS } from "@/lib/fontes";

const PASSOS = [
  {
    n: "01",
    titulo: "Solte os XML",
    texto: "Arraste as notas de compra, uma a uma ou no ZIP que o contador manda. A mesma nota duas vezes não conta duas vezes.",
  },
  {
    n: "02",
    titulo: "16 conferências por nota",
    texto: "Protocolo, chave, CNPJ, alíquota de 2026 esquecida, valor que não fecha com a base… Cada item sai apropriável, travado ou sem direito.",
  },
  {
    n: "03",
    titulo: "Cobre com a carta pronta",
    texto: "Para cada nota travada vem o texto do pedido ao fornecedor. Quando a nota corrigida chega, a pendência fecha sozinha.",
  },
];

export default function Inicio() {
  return (
    <div className="overflow-x-clip">
      <header className="mx-auto flex max-w-6xl items-center justify-between px-5 py-5">
        <Marca />
        <nav className="flex items-center gap-1 text-sm">
          <Link href="/simulador" className="rounded-lg px-3 py-2 text-tinta-2 hover:bg-papel-2 hover:text-tinta">
            Simulador do Simples
          </Link>
          <Link href="/entrar" className="rounded-lg bg-tinta px-4 py-2 font-medium text-cartao hover:bg-noite">
            Entrar
          </Link>
        </nav>
      </header>

      <main>
        <section className="mx-auto grid max-w-6xl items-center gap-14 px-5 pt-10 pb-24 lg:grid-cols-[1.1fr_1fr] lg:pt-16">
          <div>
            <p className="inline-flex items-center gap-2 rounded-full bg-cartao px-3 py-1 text-xs ring-1 ring-linha">
              <span className="h-1.5 w-1.5 rounded-full bg-trava animate-pulsar" />
              A CBS começa em 1º de janeiro de 2027
            </p>
            <h1 className="mt-6 font-display text-5xl font-semibold leading-[1.02] tracking-tight sm:text-6xl lg:text-[4.4rem]">
              Cada nota de compra vira <span className="text-credito">crédito</span>.{" "}
              <span className="relative whitespace-nowrap">
                Ou vira <span className="text-trava">prejuízo</span>
                <svg viewBox="0 0 300 20" className="absolute -bottom-2 left-0 w-full" aria-hidden="true">
                  <path d="M4 14C60 4 140 2 296 10" fill="none" stroke="var(--color-trava)" strokeWidth="3" strokeLinecap="round" opacity=".55" />
                </svg>
              </span>
              .
            </h1>
            <p className="mt-6 max-w-xl text-lg leading-relaxed text-tinta-2">
              O Crédito Certo lê os XML das suas notas de compra, calcula o crédito de CBS e IBS item por item, avisa qual nota vai travar e já escreve o
              pedido de correção ao fornecedor.
            </p>
            <div className="mt-8 max-w-xl">
              <p className="mb-2 text-xs uppercase tracking-[0.18em] text-tinta-3">Entre na padaria de demonstração como</p>
              <EscolherPapel />
            </div>
          </div>
          <NotaViva />
        </section>

        <section className="border-y border-linha bg-cartao/60">
          <div className="mx-auto grid max-w-6xl gap-px px-5 sm:grid-cols-3">
            {FONTES.map((f) => (
              <a key={f.url} href={f.url} target="_blank" rel="noreferrer" className="group py-8 sm:px-6 first:sm:pl-0">
                <p className="font-display text-4xl font-semibold tracking-tight">{f.numero}</p>
                <p className="mt-2 text-sm leading-relaxed text-tinta-2">{f.texto}</p>
                <p className="mt-3 text-xs text-tinta-3 underline decoration-linha-forte underline-offset-4 group-hover:text-tinta">{f.titulo} ↗</p>
              </a>
            ))}
          </div>
        </section>

        <section className="mx-auto max-w-6xl px-5 py-24">
          <p className="text-xs uppercase tracking-[0.18em] text-tinta-3">O preço da etiqueta mente</p>
          <h2 className="mt-2 max-w-3xl font-display text-4xl font-semibold tracking-tight">
            Qual farinha sai mais barata? Mexa no preço e veja a ordem mudar.
          </h2>
          <p className="mt-3 max-w-2xl text-tinta-2">
            A partir de 2027 o que importa é o <b className="text-tinta">custo efetivo</b>: o preço menos o crédito que a nota devolve. Fornecedor do Simples
            destaca pouco tributo, e o desconto dele pode sumir.
          </p>
          <div className="mt-10 rounded-3xl bg-papel-2/60 p-5 ring-1 ring-linha sm:p-8">
            <ComparadorVivo />
          </div>
        </section>

        <section className="mx-auto max-w-6xl px-5 pb-24">
          <div className="grid gap-4 md:grid-cols-3">
            {PASSOS.map((p) => (
              <article key={p.n} className="pauta rounded-2xl bg-cartao p-6 ring-1 ring-linha">
                <p className="font-mono text-xs text-tinta-3">{p.n}</p>
                <h3 className="mt-6 font-display text-2xl font-semibold tracking-tight">{p.titulo}</h3>
                <p className="mt-2 text-[15px] leading-relaxed text-tinta-2">{p.texto}</p>
              </article>
            ))}
          </div>
        </section>

        <section className="bg-noite text-cartao">
          <div className="mx-auto grid max-w-6xl gap-10 px-5 py-20 lg:grid-cols-2">
            <div>
              <h2 className="font-display text-4xl font-semibold tracking-tight">Vende para empresas e está no Simples?</h2>
              <p className="mt-4 text-cartao/70 leading-relaxed">
                Seu cliente leva pouco crédito comprando de você. O simulador compara o Simples com o Simples híbrido e mostra quanto sobra para negociar
                preço.
              </p>
              <Link href="/simulador" className="mt-6 inline-flex h-11 items-center rounded-lg bg-cartao px-5 font-medium text-tinta hover:bg-papel">
                Abrir o simulador →
              </Link>
            </div>
            <ul className="space-y-4">
              {LEITURAS.map((l) => (
                <li key={l.url} className="border-l-2 border-credito-2 pl-4">
                  <p className="text-[15px] leading-relaxed">{l.texto}</p>
                  <a href={l.url} target="_blank" rel="noreferrer" className="mt-1 inline-block text-xs text-cartao/60 underline underline-offset-4 hover:text-cartao">
                    {l.titulo} ↗
                  </a>
                </li>
              ))}
            </ul>
          </div>
        </section>
      </main>

      <footer className="mx-auto max-w-6xl px-5 py-10 text-xs leading-relaxed text-tinta-3">
        <p>
          Projeto de portfólio. É uma simulação baseada nas regras publicadas até dezembro de 2026 e <b>não substitui o contador</b>. Todas as empresas,
          pessoas, CNPJs e e-mails da demonstração são fictícios.
        </p>
      </footer>
    </div>
  );
}
