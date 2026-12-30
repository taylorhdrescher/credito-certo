"use client";

import { useCallback, useEffect, useState } from "react";
import { api, mensagem } from "./api";

/**
 * Busca um JSON da API e guarda o resultado. `recarregar` busca de novo sem
 * apagar o que está na tela (sem "piscar"). Com `url` nulo não busca nada.
 */
export function useApi<T>(url: string | null) {
  const [dados, setDados] = useState<T | null>(null);
  const [erro, setErro] = useState("");
  const [versao, setVersao] = useState(0);

  useEffect(() => {
    if (!url) return;
    let vivo = true;
    api<T>(url)
      .then((d) => {
        if (!vivo) return;
        setDados(d);
        setErro("");
      })
      .catch((e) => vivo && setErro(mensagem(e)));
    return () => {
      vivo = false;
    };
  }, [url, versao]);

  const recarregar = useCallback(() => setVersao((v) => v + 1), []);
  return { dados, erro, recarregar, setDados };
}
