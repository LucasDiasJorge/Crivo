/**
 * Minimizar e expandir a barra lateral: o botão ao lado da marca ou Ctrl+B
 * (o atalho do VS Code).
 *
 * Minimizada, ela vira uma coluna de ícones, com o nome de cada um na dica. É
 * só CSS: o atributo `data-lateral` do <html> diz como ela está, e o layout.css
 * faz o resto. A escolha fica no localStorage: é só desta janela.
 */

import { h } from "../dom.js";
import { t } from "../i18n.js";
import { icone } from "./icones.js";

const CHAVE = "crivo-lateral";
const raiz = document.documentElement;

const minimizada = (): boolean => raiz.dataset.lateral === "minimizada";

function aplicar(minimizar: boolean): void {
  raiz.dataset.lateral = minimizar ? "minimizada" : "expandida";
  const dica = minimizar ? t("Expandir a barra lateral (Ctrl+B)") : t("Minimizar a barra lateral (Ctrl+B)");
  botaoLateral.title = dica;
  botaoLateral.setAttribute("aria-label", dica);
  botaoLateral.setAttribute("aria-expanded", String(!minimizar));
}

export function alternarLateral(): void {
  aplicar(!minimizada());
  try {
    localStorage.setItem(CHAVE, raiz.dataset.lateral ?? "");
  } catch {
    // Sem localStorage: vale só até fechar.
  }
}

/** É um elemento só: a barra de título o reaproveita a cada redesenho. */
export const botaoLateral = h("button", { class: "icone-botao botao-lateral", "aria-controls": "lateral", onclick: alternarLateral }, icone("lateral"));

/** Chamado uma vez, no main.ts, antes do primeiro desenho. */
export function iniciarLateral(): void {
  let guardada: string | null = null;
  try {
    guardada = localStorage.getItem(CHAVE);
  } catch {
    // Sem localStorage: começa expandida.
  }
  aplicar(guardada === "minimizada");

  window.addEventListener("keydown", (e) => {
    if (!(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey || e.key.toLowerCase() !== "b") return;
    // Escrevendo, Ctrl+B é o negrito do editor. Com um diálogo aberto, a barra está atrás dele.
    const alvo = e.target as HTMLElement;
    if (alvo.isContentEditable || alvo.matches("input, textarea, select") || document.querySelector("dialog[open]")) return;
    e.preventDefault();
    alternarLateral();
  });
}
