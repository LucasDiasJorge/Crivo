/**
 * A barra de etapas no topo da task: feitas, atual e futuras.
 */

import { h } from "../dom.js";
import type { Etapa } from "../tipos.js";
import { ETAPAS, indiceEtapa } from "../tipos.js";

export function barraEtapas(atual: Etapa): HTMLElement {
  const iAtual = indiceEtapa(atual);
  return h(
    "ol",
    { class: "etapas", "aria-label": "Etapas da task" },
    ETAPAS.map((e, i) => {
      const situacao = i < iAtual ? "feita" : i === iAtual ? "atual" : "futura";
      return h(
        "li",
        { class: `etapa ${situacao}`, "aria-current": i === iAtual ? "step" : null },
        h("span", { class: "bolinha" }, i < iAtual ? "✓" : String(i + 1)),
        h("span", { class: "nome-etapa" }, e.nome),
        h("span", { class: "quem" }, e.quem),
      );
    }),
  );
}
