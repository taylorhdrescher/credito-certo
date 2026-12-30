"use client";

import { useState } from "react";
import { brl, mesCurto, mesLongo } from "@/lib/formato";
import type { Totais } from "@/lib/tipos";

/**
 * Barras empilhadas por mês: crédito que entrou (verde), travado (vermelho
 * com hachura, para quem não distingue cor) e perdido (cinza). Passar o
 * mouse ou o foco numa barra mostra os valores; a tabela abaixo tem tudo.
 * Os valores chegam em texto e só viram número aqui, para desenhar.
 */
type Ponto = Totais & { mes: string };

const SERIES = [
  { chave: "apropriavel", nome: "Crédito", cor: "var(--color-credito)" },
  { chave: "travado", nome: "Travado", cor: "var(--color-trava)", hachura: true },
  { chave: "perdido", nome: "Perdido", cor: "#9aa29b" },
] as const;

export function GraficoMeses({ serie, mes, escolher }: { serie: Ponto[]; mes: string; escolher: (m: string) => void }) {
  const [foco, setFoco] = useState<string | null>(null);
  const L = 640;
  const A = 220;
  const margem = { topo: 12, base: 28, esq: 8 };
  const totalDe = (p: Ponto) => SERIES.reduce((s, x) => s + Number(p[x.chave]), 0);
  const maximo = Math.max(1, ...serie.map(totalDe));
  const passo = Math.pow(10, Math.floor(Math.log10(maximo)));
  const teto = Math.ceil(maximo / passo) * passo;
  const altura = A - margem.topo - margem.base;
  const largura = (L - margem.esq) / Math.max(serie.length, 1);
  const barra = Math.min(56, largura * 0.5);
  const y = (v: number) => (v / teto) * altura;
  const destaque = serie.find((p) => p.mes === (foco ?? mes));

  return (
    <figure>
      <div className="mb-3 flex flex-wrap items-center gap-4 text-xs text-tinta-2">
        {SERIES.map((s) => (
          <span key={s.chave} className="inline-flex items-center gap-1.5">
            <span className={`h-2.5 w-2.5 rounded-sm ${"hachura" in s ? "hachura" : ""}`} style={{ background: "hachura" in s ? undefined : s.cor, outline: "hachura" in s ? `1.5px solid ${s.cor}` : undefined }} />
            {s.nome}
          </span>
        ))}
        {destaque && (
          <span className="ml-auto font-mono text-tinta" aria-live="polite">
            {mesCurto(destaque.mes)} · {brl(destaque.apropriavel)} de crédito
            {Number(destaque.travado) > 0 && <span className="text-trava"> · {brl(destaque.travado)} travado</span>}
          </span>
        )}
      </div>
      <svg viewBox={`0 0 ${L} ${A}`} className="w-full overflow-visible" role="img" aria-label="Crédito por mês">
        <defs>
          <pattern id="hachura-trava" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
            <rect width="6" height="6" fill="var(--color-trava)" opacity="0.28" />
            <rect width="2.5" height="6" fill="var(--color-trava)" />
          </pattern>
        </defs>
        {[0.5, 1].map((f) => (
          <g key={f}>
            <line x1={margem.esq} x2={L} y1={margem.topo + altura - y(teto * f)} y2={margem.topo + altura - y(teto * f)} stroke="var(--color-linha)" strokeDasharray="3 4" />
            <text x={L} y={margem.topo + altura - y(teto * f) - 4} textAnchor="end" className="fill-tinta-3 font-mono text-[10px]">
              {brl(String(teto * f), 0)}
            </text>
          </g>
        ))}
        <line x1={margem.esq} x2={L} y1={margem.topo + altura} y2={margem.topo + altura} stroke="var(--color-linha-forte)" />
        {serie.map((p, i) => {
          const cx = margem.esq + largura * i + largura / 2;
          let base = margem.topo + altura;
          const ativo = p.mes === mes;
          return (
            <g
              key={p.mes}
              role="button"
              tabIndex={0}
              aria-label={`${mesLongo(p.mes)}: ${brl(p.apropriavel)} de crédito, ${brl(p.travado)} travado, ${brl(p.perdido)} perdido`}
              onMouseEnter={() => setFoco(p.mes)}
              onMouseLeave={() => setFoco(null)}
              onFocus={() => setFoco(p.mes)}
              onBlur={() => setFoco(null)}
              onClick={() => escolher(p.mes)}
              onKeyDown={(e) => (e.key === "Enter" || e.key === " ") && escolher(p.mes)}
              className="cursor-pointer outline-none"
            >
              {/* Área de toque maior que a barra. */}
              <rect x={cx - largura / 2} y={margem.topo} width={largura} height={altura + margem.base} fill="transparent" />
              {ativo && <rect x={cx - barra / 2 - 8} y={margem.topo} width={barra + 16} height={altura} rx="8" fill="var(--color-papel-2)" opacity="0.7" />}
              {SERIES.map((s, j) => {
                const h = y(Number(p[s.chave]));
                if (h <= 0) return null;
                base -= h;
                const topo = SERIES.slice(j + 1).every((x) => Number(p[x.chave]) <= 0);
                return (
                  <rect
                    key={s.chave}
                    x={cx - barra / 2}
                    y={base}
                    width={barra}
                    height={Math.max(h - 2, 1)}
                    rx={topo ? 4 : 1}
                    fill={"hachura" in s ? "url(#hachura-trava)" : s.cor}
                    opacity={foco && foco !== p.mes ? 0.45 : 1}
                    className="transition-opacity"
                  />
                );
              })}
              <text x={cx} y={A - 8} textAnchor="middle" className={`font-mono text-[11px] ${ativo ? "fill-tinta font-semibold" : "fill-tinta-3"}`}>
                {mesCurto(p.mes)}
              </text>
            </g>
          );
        })}
      </svg>
      <details className="mt-2 text-xs text-tinta-2">
        <summary className="cursor-pointer select-none text-tinta-3 hover:text-tinta">Ver como tabela</summary>
        <table className="mt-2 w-full font-mono">
          <thead className="text-left text-tinta-3">
            <tr>
              <th className="py-1 font-normal">Mês</th>
              <th className="py-1 text-right font-normal">Compras</th>
              <th className="py-1 text-right font-normal">Crédito</th>
              <th className="py-1 text-right font-normal">Travado</th>
              <th className="py-1 text-right font-normal">Perdido</th>
            </tr>
          </thead>
          <tbody>
            {serie.map((p) => (
              <tr key={p.mes} className="border-t border-linha">
                <td className="py-1">{mesCurto(p.mes)}</td>
                <td className="py-1 text-right">{brl(p.compras)}</td>
                <td className="py-1 text-right">{brl(p.apropriavel)}</td>
                <td className="py-1 text-right">{brl(p.travado)}</td>
                <td className="py-1 text-right">{brl(p.perdido)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </details>
    </figure>
  );
}
