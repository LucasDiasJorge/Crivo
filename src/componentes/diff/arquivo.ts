/** Um arquivo mudado numa lista: no painel do diff e no cartão "Mudanças no código" do Revisar. */

import { h } from "../../dom.js";
import { t } from "../../i18n.js";
import type { ArquivoMudado } from "../../tipos.js";

const LETRAS = { novo: ["A", t("Arquivo novo")], alterado: ["M", t("Arquivo alterado")], apagado: ["D", t("Arquivo apagado")] } as const;

/** Um arquivo mudado: nome, pasta, linhas e situação. */
export function linhaDoArquivo(a: ArquivoMudado, props: { class?: string; disabled?: boolean; onclick: () => void }, extra: HTMLElement | null = null): HTMLElement {
  const corte = a.caminho.lastIndexOf("/") + 1;
  const [letra, dica] = LETRAS[a.situacao];
  return h(
    "button",
    { type: "button", ...props, class: `diff-arquivo ${props.class ?? ""}`, title: `${a.caminho}\n${dica}` },
    h("span", { class: "nome" }, a.caminho.slice(corte), h("small", null, a.caminho.slice(0, Math.max(0, corte - 1)))),
    extra,
    contagem(a.mais, a.menos),
    h("span", { class: `diff-letra ${a.situacao}`, "aria-label": dica }, letra),
  );
}

export function contagem(mais: number, menos: number): HTMLElement {
  return h("span", { class: "diff-contagem" }, mais ? h("span", { class: "mais" }, `+${mais}`) : null, menos ? h("span", { class: "menos" }, `−${menos}`) : null);
}
