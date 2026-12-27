/** A barra de botões do editor. Cada botão mostra se o que ele faz já vale no lugar do cursor. */

import { h } from "../../dom.js";
import { t } from "../../i18n.js";
import { alternarCodigo, formatar, transformar } from "./blocos.js";
import type { Desfazer } from "./desfazer.js";
import type { Documento } from "./documento.js";
import { type TipoDeBloco, tipoDaLinha } from "./linhas.js";
import { adicionarNaSecao, type AtalhoDeSecao } from "./secoes.js";
import { inserirTabela, mexerNaTabela } from "./tabelas.js";

/** O botão não tira o foco do texto (`mousedown` cancelado); a seleção continua lá. */
const botao = (rotulo: string | HTMLElement, dica: string, aoClicar: () => void, classe = "") =>
  h("button", { type: "button", class: classe, title: dica, "aria-label": dica, onmousedown: (e: Event) => e.preventDefault(), onclick: aoClicar }, rotulo);

function marcar(el: HTMLElement, ativo: boolean): void {
  el.classList.toggle("ativo", ativo);
  el.setAttribute("aria-pressed", String(ativo));
}

export function barraDoEditor(doc: Documento, passos: Desfazer, andar: (sentido: -1 | 1) => void, atalhos: AtalhoDeSecao[]): { barra: HTMLElement; atualizar(): void } {
  const tipos: Record<TipoDeBloco, HTMLElement> = {
    p: botao(t("Texto"), t("Texto comum"), () => transformar(doc, "p")),
    h2: botao(t("Seção"), t("Título de seção"), () => transformar(doc, "h2")),
    h3: botao(t("Subtítulo"), t("Subtítulo dentro da seção"), () => transformar(doc, "h3")),
    ul: botao(t("• Lista"), t("Lista com marcadores"), () => transformar(doc, "ul")),
    ol: botao(t("1. Lista"), t("Lista numerada"), () => transformar(doc, "ol")),
    tarefa: botao(t("☐ Caixa"), t("Item com caixa de marcar (clique na caixa para marcar)"), () => transformar(doc, "tarefa")),
    pre: botao(t("Bloco de código"), t("Bloco de código"), () => transformar(doc, "pre")),
  };
  const negrito = botao(h("strong", null, "B"), t("Negrito (Ctrl+B)"), () => formatar(doc, "bold"));
  const italico = botao(h("em", null, "I"), t("Itálico (Ctrl+I)"), () => formatar(doc, "italic"));
  const codigo = botao(h("code", null, "</>"), t("Código no meio do texto (nome de arquivo, comando…)"), () => alternarCodigo(doc));
  const tabela = botao(t("Tabela"), t("Inserir tabela"), () => inserirTabela(doc));
  const deInserir = h("div", { class: "grupo" }, tabela, tipos.pre);
  // Com o cursor numa tabela, estes tomam o lugar dos de inserir (a barra não cresce e o texto não pula).
  const daTabela = h(
    "div",
    { class: "grupo", hidden: true },
    botao(t("+ linha"), t("Nova linha abaixo"), () => mexerNaTabela(doc, "+linha")),
    botao(t("+ coluna"), t("Nova coluna à direita"), () => mexerNaTabela(doc, "+coluna")),
    botao(t("− linha"), t("Apagar esta linha"), () => mexerNaTabela(doc, "-linha")),
    botao(t("− coluna"), t("Apagar esta coluna"), () => mexerNaTabela(doc, "-coluna")),
  );
  const desfazer = botao("↶", t("Desfazer (Ctrl+Z)"), () => andar(-1));
  const refazer = botao("↷", t("Refazer (Ctrl+Y)"), () => andar(1));

  const barra = h(
    "div",
    { class: "barra-editor", role: "toolbar", "aria-label": t("Formatação") },
    atalhos.length
      ? h(
          "div",
          { class: "grupo" },
          atalhos.map((a) => botao(a.rotulo, a.dica, () => adicionarNaSecao(doc, a), "forte")),
        )
      : null,
    h("div", { class: "grupo" }, tipos.p, tipos.h2, tipos.h3),
    h("div", { class: "grupo" }, negrito, italico, codigo),
    h("div", { class: "grupo" }, tipos.ul, tipos.ol, tipos.tarefa),
    deInserir,
    daTabela,
    h("div", { class: "grupo" }, desfazer, refazer),
  );

  const atualizar = () => {
    const linha = doc.linhaAtual();
    const tipo = tipoDaLinha(linha);
    for (const [nome, el] of Object.entries(tipos)) marcar(el, nome === tipo);
    const no = doc.intervalo()?.startContainer;
    const el = no instanceof HTMLElement ? no : no?.parentElement;
    marcar(negrito, !!el?.closest("strong,b"));
    marcar(italico, !!el?.closest("em,i"));
    marcar(codigo, !!el?.closest("code") && tipo !== "pre");
    daTabela.hidden = !doc.celulaAtual();
    deInserir.hidden = !daTabela.hidden;
    desfazer.disabled = !passos.temAntes;
    refazer.disabled = !passos.temDepois;
  };
  return { barra, atualizar };
}
