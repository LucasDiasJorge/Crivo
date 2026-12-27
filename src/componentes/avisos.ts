/**
 * Avisos rápidos no canto da tela ("toasts"). Somem sozinhos.
 */

import { h, porId } from "../dom.js";
import { traduzir } from "../i18n.js";

/** O que dizer no fim de um trabalho. */
export interface Aviso {
  texto: string;
  erro: boolean;
}

export function avisar(mensagem: string, tipo: "info" | "erro" = "info"): void {
  const caixa = porId("avisos");
  const aviso = h("div", { class: `aviso-toast ${tipo === "erro" ? "erro" : ""}`, role: "status" }, mensagem);
  caixa.appendChild(aviso);
  // Erro fica mais tempo: costuma ter algo para ler.
  setTimeout(() => aviso.remove(), tipo === "erro" ? 9000 : 3500);
}

/** A mensagem de um erro qualquer (Error, string…), no idioma da tela. */
export function mensagemDoErro(erro: unknown): string {
  return traduzir(erro instanceof Error ? erro.message : String(erro));
}

export function avisarErro(erro: unknown): void {
  avisar(mensagemDoErro(erro), "erro");
  console.error(erro);
}

/** Roda `fn` e mostra o erro, se houver. Devolve `undefined` em caso de erro. */
export async function tentar<T>(fn: () => Promise<T>): Promise<T | undefined> {
  try {
    return await fn();
  } catch (erro) {
    avisarErro(erro);
    return undefined;
  }
}
