/**
 * O menu "⋯": guarda as ações menos usadas de uma tela atrás de um botão só.
 *
 * Fecha ao escolher, ao clicar fora, com Esc e quando o foco sai dele. As setas
 * andam entre os itens.
 */

import { h } from "../dom.js";
import { icone } from "./icones.js";

export interface ItemMenu {
  rotulo: string;
  aoClicar: () => void;
  desativado?: boolean;
  /** O texto que aparece com o mouse parado em cima. */
  dica?: string;
  /** Sem volta: fica vermelho quando você mira nele. */
  perigo?: boolean;
}

export function menu(rotulo: string, itens: ItemMenu[]): HTMLElement {
  let fora: AbortController | null = null;

  const fechar = (devolverFoco = false) => {
    fora?.abort();
    fora = null;
    lista.hidden = true;
    botao.setAttribute("aria-expanded", "false");
    if (devolverFoco) botao.focus();
  };

  const abrir = () => {
    lista.hidden = false;
    botao.setAttribute("aria-expanded", "true");
    fora = new AbortController();
    document.addEventListener("pointerdown", (e) => !raiz.contains(e.target as Node) && fechar(), { signal: fora.signal });
    focaveis()[0]?.focus();
  };

  const botoes = itens.map((i) =>
    h(
      "button",
      {
        type: "button",
        role: "menuitem",
        class: i.perigo ? "perigo" : "",
        title: i.dica,
        disabled: i.desativado,
        onclick: () => {
          fechar(true);
          i.aoClicar();
        },
      },
      i.rotulo,
    ),
  );
  const focaveis = () => botoes.filter((b) => !b.disabled);

  const lista = h("div", { class: "menu-lista", role: "menu", "aria-label": rotulo, hidden: true }, botoes);
  const botao = h(
    "button",
    {
      type: "button",
      class: "icone-botao",
      title: rotulo,
      "aria-label": rotulo,
      "aria-haspopup": "menu",
      "aria-expanded": "false",
      onclick: () => (lista.hidden ? abrir() : fechar()),
    },
    icone("opcoes"),
  );
  const raiz = h(
    "div",
    {
      class: "menu",
      onkeydown: (e: KeyboardEvent) => {
        if (lista.hidden) return;
        if (e.key === "Escape") {
          e.preventDefault();
          fechar(true);
        } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
          e.preventDefault();
          const lugares = focaveis();
          const atual = lugares.indexOf(document.activeElement as HTMLButtonElement);
          const passo = e.key === "ArrowDown" ? 1 : -1;
          lugares[(atual + passo + lugares.length) % lugares.length]?.focus();
        }
      },
      onfocusout: (e: FocusEvent) => {
        // Sem destino (a janela perdeu o foco, ou o clique foi no vazio) quem decide é o clique fora.
        if (e.relatedTarget && !raiz.contains(e.relatedTarget as Node)) fechar();
      },
    },
    botao,
    lista,
  );
  return raiz;
}
