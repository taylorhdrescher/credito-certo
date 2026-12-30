import Link from "next/link";
import { Carimbo } from "@/components/ui";

export default function NaoEncontrado() {
  return (
    <main className="grid min-h-screen place-items-center px-5">
      <div className="text-center">
        <span className="inline-block scale-[2] py-6">
          <Carimbo tom="trava">nota não encontrada</Carimbo>
        </span>
        <h1 className="mt-6 font-display text-3xl font-semibold">Essa página não existe</h1>
        <Link href="/" className="mt-4 inline-block text-sm underline underline-offset-4">
          Voltar para o início
        </Link>
      </div>
    </main>
  );
}
