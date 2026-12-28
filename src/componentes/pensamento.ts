/**
 * O raciocínio do agente ao vivo: enquanto trabalha, ele conta o que viu, o que conclui
 * e o que vai fazer (regra 8 de skills/_estudo.md). Essas linhas chegam com uma marca
 * (claude.rs › PENSAMENTO), no meio das que dizem o que ele fez ("Read src/main.rs").
 *
 * Serve ao widget, ao painel de execução do PC e ao celular, que dividem também o topo dele.
 */

import { h } from "../dom.js";
import { inline } from "../markdown.js";
import { t, traduzir } from "../i18n.js";

const MARCA = "💭 ";

/** O que o agente pensou, ou `null` se a linha diz outra coisa. */
export const pensamentoDa = (linha: string): string | null => (linha.startsWith(MARCA) ? linha.slice(MARCA.length) : null);

/** Uma linha do painel de execução: o que ele pensa se destaca do que ele faz. */
export function linhaDaExecucao(linha: string): HTMLElement {
  const pensamento = pensamentoDa(linha);
  return pensamento === null ? h("li", null, traduzir(linha)) : h("li", { class: "pensamento" }, inline(pensamento));
}

/** O topo do painel: o que está rodando, há quanto tempo, "Intervir" (só o que é de uma task) e "Parar". */
export function topoDaExecucao(titulo: string, tempo: HTMLElement, parar: () => void, intervir?: () => void): HTMLElement {
  return h(
    "div",
    { class: "execucao-topo" },
    h("span", { class: "giro" }),
    h("div", { class: "execucao-titulo" }, h("strong", null, titulo), tempo),
    h(
      "div",
      { class: "botoes" },
      intervir ? h("button", { class: "botao secundario pequeno", onclick: intervir, title: t("Mudou algo? Para, registra e roda de novo com isso") }, t("Intervir")) : null,
      h("button", { class: "botao perigo pequeno", onclick: parar }, t("Parar")),
    ),
  );
}
