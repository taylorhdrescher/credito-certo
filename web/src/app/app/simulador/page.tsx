import { Simulador } from "@/components/simulador";
import { Titulo } from "@/components/ui";

export const metadata = { title: "Simulador do Simples" };

export default function SimuladorLogado() {
  return (
    <>
      <Titulo sobre="Para quem vende para empresas" titulo="Simples ou Simples híbrido?" />
      <Simulador />
    </>
  );
}
