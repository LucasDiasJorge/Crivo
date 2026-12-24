/**
 * O aviso do Windows quando um trabalho demorado acaba (aviso_do_sistema.rs).
 * Só aparece se você não está olhando para o Crivo: com a janela na frente, o
 * aviso no canto da própria tela já basta.
 */

import { api } from "../api.js";

/** O Windows mostra umas quatro linhas; o resto se lê no Crivo. */
const MAXIMO = 180;

export function avisarNoSistema(titulo: string, texto: string): void {
  if (!document.hidden && document.hasFocus()) return;
  const curto = texto.length > MAXIMO ? `${texto.slice(0, MAXIMO - 1)}…` : texto;
  // Sem o aviso, nada se perde: o resultado está na tela.
  api.avisarNoSistema(titulo, curto).catch(() => {});
}
