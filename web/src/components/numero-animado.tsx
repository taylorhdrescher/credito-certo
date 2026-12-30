"use client";

import { animate, useReducedMotion } from "motion/react";
import { useEffect, useRef } from "react";
import { brl } from "@/lib/formato";

/**
 * O valor em reais "conta" até o número novo quando o mês muda. A conta da
 * animação usa centavos inteiros; o texto final é sempre o da API.
 */
export function NumeroAnimado({ valor, className = "" }: { valor: string; className?: string }) {
  const ref = useRef<HTMLSpanElement>(null);
  const anterior = useRef(0);
  const reduzir = useReducedMotion();

  useEffect(() => {
    const alvo = Math.round(Number(valor) * 100);
    const el = ref.current;
    if (!el) return;
    if (reduzir) {
      el.textContent = brl(valor);
      anterior.current = alvo;
      return;
    }
    const controle = animate(anterior.current, alvo, {
      duration: 0.7,
      ease: [0.2, 0.8, 0.2, 1],
      onUpdate: (v) => {
        const c = Math.round(v);
        el.textContent = brl(`${c < 0 ? "-" : ""}${Math.trunc(Math.abs(c) / 100)}.${String(Math.abs(c) % 100).padStart(2, "0")}`);
      },
      onComplete: () => {
        el.textContent = brl(valor);
      },
    });
    anterior.current = alvo;
    return () => controle.stop();
  }, [valor, reduzir]);

  return (
    <span ref={ref} className={`num ${className}`}>
      {brl(valor)}
    </span>
  );
}
