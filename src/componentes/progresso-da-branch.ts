/**
 * O que o Conferente leu no código da branch: quanto de cada critério já está feito, a
 * spec e o plano, tudo numa proposta só. Aplicar leva a task até o Implementar.
 *
 * Serve ao PC e ao celular: quem usa diz o que cada botão faz.
 */

import { h } from "../dom.js";
import { t } from "../i18n.js";
import { renderizarMarkdown } from "../markdown.js";
import type { CriterioNoCodigo, ProgressoDaBranch, RelatoImplementacao } from "../tipos.js";

interface AcoesDoProgresso {
  aplicar: () => unknown;
  descartar: () => unknown;
}

const SITUACAO: Record<CriterioNoCodigo["situacao"], { selo: string; nome: string }> = {
  feito: { selo: "ok", nome: t("no código") },
  parcial: { selo: "aviso", nome: t("em parte") },
  falta: { selo: "", nome: t("falta") },
};

export function progressoDaBranch(p: ProgressoDaBranch, a: AcoesDoProgresso, ocupado: boolean): HTMLElement {
  const feitos = p.criterios.filter((c) => c.situacao === "feito").length;
  const comPlano = /^## Plano$/m.test(p.texto); // a task pequena não tem
  return h(
    "section",
    { class: "cartao destaque", id: "progresso-da-branch" },
    h("div", { class: "cartao-topo" }, h("span", { class: "rotulo" }, t("O que a branch já tem")), h("span", { class: "selo destaque" }, t("aguarda você"))),
    p.resumo ? h("p", null, p.resumo) : null,
    h("p", { class: "pequeno-texto" }, t("{feitos} de {total} critérios já no código. É leitura, não prova: os testes, a revisão e o QA vêm depois.", { feitos, total: p.criterios.length })),
    h("ul", { class: "lista-pendencias" }, p.criterios.map(criterio)),
    p.mudancas.length
      ? h("div", null, h("span", { class: "rotulo" }, t("O que mudou na spec")), h("ul", null, p.mudancas.map((m) => h("li", null, m))))
      : null,
    h("details", null, h("summary", null, t("Ver a spec e o plano")), h("div", { class: "saida", style: "max-height:480px;margin-top:8px" }, renderizarMarkdown(p.texto))),
    h(
      "div",
      { class: "botoes" },
      h("button", { class: "botao primario", disabled: ocupado, onclick: a.aplicar }, comPlano ? t("Aplicar e aprovar o plano") : t("Aplicar")),
      h("button", { class: "botao secundario", disabled: ocupado, onclick: a.descartar }, t("Descartar")),
    ),
    h("p", { class: "pequeno-texto" }, t("A task vai para Implementar, se os gates passarem.")),
  );
}

function criterio(c: CriterioNoCodigo): HTMLElement {
  const s = SITUACAO[c.situacao];
  return h(
    "li",
    null,
    h("span", { class: `selo ${s.selo}` }, s.nome),
    h(
      "span",
      { class: "texto quebra" },
      h("strong", null, c.id),
      ` ${c.criterio}`,
      c.onde ? h("div", { class: "pequeno-texto mono" }, c.onde) : null,
      c.falta && c.situacao !== "feito" ? h("div", { class: "pequeno-texto" }, t("Falta: {falta}", { falta: c.falta })) : null,
    ),
  );
}

/** O nome do cartão do último relato: do Desenvolvedor ou do que já estava na branch. */
export function tituloDoRelato(r: RelatoImplementacao): string {
  if (r.da_branch) return t("O que a branch já tem");
  return r.correcao ? t("Última correção") : t("Última implementação");
}
