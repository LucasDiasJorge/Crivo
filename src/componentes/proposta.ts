/**
 * O cartão de uma proposta de agente (nova spec, plano ou o progresso lido na branch): o que mudou,
 * o texto proposto e os botões Aplicar / Descartar. Nada muda no spec.md sem
 * o seu clique.
 */

import { aplicarProposta, descartarProposta } from "../acoes/task.js";
import { h } from "../dom.js";
import { estado } from "../estado.js";
import { renderizarMarkdown } from "../markdown.js";
import type { Proposta } from "../tipos.js";
import { t } from "../i18n.js";
import { progressoDaBranch } from "./progresso-da-branch.js";

export function cartaoProposta(proposta: Proposta): HTMLElement | null {
  if (proposta.tipo === "memoria") return null; // a memória tem tela própria (Concluída)
  if (proposta.tipo === "progresso") return progressoDaBranch(proposta, { aplicar: aplicarProposta, descartar: descartarProposta }, estado.executando !== null);

  const titulo = proposta.tipo === "spec" ? t("Proposta do Especificador") : t("Plano proposto pelo Planejador");
  const mudancas =
    proposta.tipo === "spec" && proposta.mudancas.length
      ? h(
          "ul",
          null,
          proposta.mudancas.map((m) => h("li", null, m)),
        )
      : null;

  return h(
    "section",
    { class: "cartao destaque" },
    h("div", { class: "cartao-topo" }, h("span", { class: "rotulo" }, titulo), h("span", { class: "selo destaque" }, t("aguarda você"))),
    mudancas,
    h(
      "details",
      { open: proposta.tipo === "plano" },
      h("summary", null, t("Ver o texto proposto")),
      h("div", { class: "saida", style: "max-height:480px;margin-top:8px" }, renderizarMarkdown(proposta.texto)),
    ),
    h(
      "div",
      { class: "botoes" },
      h("button", { class: "botao primario", onclick: aplicarProposta }, proposta.tipo === "spec" ? t("Aplicar na spec") : t("Aplicar em ## Plano")),
      h("button", { class: "botao secundario", onclick: descartarProposta }, t("Descartar")),
    ),
  );
}
