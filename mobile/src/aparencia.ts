/**
 * O celular com a cara do PC: o mesmo tema (Quente, Preto e branco) e o mesmo
 * modo (claro, escuro, sistema). A aparência vem do PC a cada conexão e fica
 * guardada no aparelho: o `tema-inicial.js` já abre o app com ela, sem piscar.
 */

import type { AparenciaPc } from "./api.js";
import { pc } from "./api.js";

const CHAVE = "crivo-aparencia";

/** Aplica no <html> e guarda. O Vidro depende do efeito do Windows: aqui vira Quente. */
export function aplicarAparencia(a: AparenciaPc): void {
  const tema = a.tema === "vidro" ? "quente" : a.tema;
  localStorage.setItem(CHAVE, JSON.stringify({ ...a, tema }));
  const escuro = a.modo === "escuro" || (a.modo === "sistema" && window.matchMedia("(prefers-color-scheme: dark)").matches);
  document.documentElement.dataset.tema = tema;
  document.documentElement.dataset.modo = escuro ? "escuro" : "claro";
}

/** Pergunta ao PC e aplica. Sem conexão, fica a guardada (sem erro na tela). */
export async function sincronizarAparencia(): Promise<void> {
  try {
    aplicarAparencia(await pc.lerAparencia());
  } catch {
    // Sem PC agora: vale a última guardada.
  }
}
