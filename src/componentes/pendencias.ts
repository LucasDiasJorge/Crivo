/**
 * A faixa "Pendências e intervenções" logo abaixo das etapas da task:
 * - as pendências em aberto (P1…): o que ficou para depois sem travar a task,
 *   com "Resolver" (o item que ela segurava volta a valer);
 * - as intervenções ativas (N1…): mudanças de rumo ou de negócio que vão no
 *   prompt de todos, com "Tirar";
 * - os botões "Intervir" e "+ pendência".
 *
 * Sem nada em aberto, a faixa fica numa linha só, discreta.
 */

import { h } from "../dom.js";
import type { VisaoTask } from "../tipos.js";
import { t } from "../i18n.js";

/** O que cada botão faz. Parâmetro para servir ao PC (acoes.ts) e ao celular. */
export interface AcoesPendencias {
  intervir: () => unknown;
  novaPendencia: () => unknown;
  resolver: (id: string) => unknown;
  tirarNota: (id: string) => unknown;
}

/** `executando`: há um agente rodando (o botão vira "Intervir agora"). */
export function faixaPendencias(v: VisaoTask, a: AcoesPendencias, executando: boolean): HTMLElement {
  const abertas = v.task.pendencias.filter((p) => !p.resolvida_em);
  const notas = v.task.notas.filter((n) => n.ativa);
  const concluida = v.task.etapa === "concluida";

  const botoes = h(
    "div",
    { class: "botoes" },
    concluida ? null : h("button", { class: "botao secundario pequeno", onclick: a.intervir, title: t("Mudança de rumo ou de negócio no meio da etapa") }, executando ? t("Intervir agora") : t("Intervir")),
    h("button", { class: "botao fantasma pequeno", onclick: a.novaPendencia }, t("+ pendência")),
  );

  if (!abertas.length && !notas.length) {
    return h("div", { class: "faixa-pendencias vazia" }, h("span", { class: "pequeno-texto" }, t("Sem pendências nem intervenções.")), botoes);
  }

  return h(
    "section",
    { class: "faixa-pendencias" },
    h("div", { class: "cartao-topo" }, h("span", { class: "rotulo" }, t("Pendências e intervenções")), botoes),
    h(
      "ul",
      { class: "lista-pendencias" },
      abertas.map((p) =>
        h(
          "li",
          null,
          h("span", { class: `selo ${p.tipo === "negocio" ? "aviso" : ""}` }, `${p.id} · ${p.tipo === "negocio" ? t("negócio") : t("de fora")}`),
          h("span", { class: "texto" }, p.refere ? h("span", { class: "mono pequeno-texto" }, `${p.refere.replace(/^gate:/, "")} · `) : null, p.texto),
          h("button", { class: "botao fantasma pequeno", onclick: () => a.resolver(p.id) }, t("Resolver")),
        ),
      ),
      notas.map((n) =>
        h(
          "li",
          null,
          h("span", { class: "selo destaque" }, t("{id} · intervenção", { id: n.id })),
          h("span", { class: "texto" }, n.texto, n.na_spec ? h("span", { class: "pequeno-texto" }, t(" (também na spec)")) : null),
          h("button", { class: "botao fantasma pequeno", onclick: () => a.tirarNota(n.id), title: t("Sai dos próximos prompts (fica no histórico)") }, t("Tirar")),
        ),
      ),
    ),
  );
}
