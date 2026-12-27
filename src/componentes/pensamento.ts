/**
 * O raciocínio do agente ao vivo: enquanto trabalha, ele conta o que viu, o que conclui
 * e o que vai fazer (regra 8 de skills/_regras.md). Essas linhas chegam com uma marca
 * (claude.rs › PENSAMENTO), no meio das que dizem o que ele fez ("Read src/main.rs").
 *
 * Serve ao widget, ao painel de execução do PC e ao celular.
 */

import { h } from "../dom.js";
import { inline } from "../markdown.js";
import { traduzir } from "../i18n.js";

const MARCA = "💭 ";

/** O que o agente pensou, ou `null` se a linha diz outra coisa. */
export const pensamentoDa = (linha: string): string | null => (linha.startsWith(MARCA) ? linha.slice(MARCA.length) : null);

/** Uma linha do painel de execução: o que ele pensa se destaca do que ele faz. */
export function linhaDaExecucao(linha: string): HTMLElement {
  const pensamento = pensamentoDa(linha);
  return pensamento === null ? h("li", null, traduzir(linha)) : h("li", { class: "pensamento" }, inline(pensamento));
}
