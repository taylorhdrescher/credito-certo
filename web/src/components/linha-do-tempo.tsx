import { quando } from "@/lib/formato";
import { EVENTOS } from "@/lib/rotulos";
import type { Evento } from "@/lib/tipos";

const CORES: Record<string, string> = {
  caso_aberto: "bg-trava",
  caso_cobrado: "bg-alerta",
  caso_resolvido: "bg-credito",
  caso_descartado: "bg-tinta-3",
};

/** O histórico (quem fez o quê e quando), do mais antigo para o mais novo. */
export function Linha({ eventos }: { eventos: Evento[] }) {
  return (
    <ol className="relative space-y-4 border-l border-linha-forte pl-5">
      {eventos.map((e, i) => (
        <li key={i} className="relative">
          <span className={`absolute -left-[25px] top-1.5 h-2.5 w-2.5 rounded-full ring-4 ring-cartao ${CORES[e.tipo] ?? "bg-tinta-2"}`} />
          <p className="text-sm font-medium">{EVENTOS[e.tipo] ?? e.tipo}</p>
          <p className="text-xs leading-relaxed text-tinta-2 [overflow-wrap:anywhere]">{e.detalhe}</p>
          <p className="mt-0.5 font-mono text-[11px] text-tinta-3">
            {quando(e.em)}
            {e.quem && ` · ${e.quem}`}
          </p>
        </li>
      ))}
    </ol>
  );
}
