/** Enter: o que a nova linha é depende de onde o cursor está. */

import { h } from "../../dom.js";
import { textoPuro } from "../../markdown-escrever.js";
import type { Documento } from "./documento.js";
import { CRITERIO, CRITERIO_VAZIO, novaLinha, textoDaLinha, vazia } from "./linhas.js";
import { diminuirRecuo, itemParaParagrafo } from "./listas.js";
import { proximoCriterio } from "./secoes.js";
import { irParaCelula } from "./tabelas.js";

export function novaLinhaNoCursor(doc: Documento): void {
  doc.apagarSelecao();
  const linha = doc.linhaAtual();
  if (!linha) return;
  if (linha.nodeName === "TD" || linha.nodeName === "TH") irParaCelula(doc, linha as HTMLTableCellElement, "abaixo");
  else if (linha.nodeName === "PRE") noCodigo(doc, linha);
  else if (linha.nodeName !== "LI") noTexto(doc, linha);
  else if (vazia(linha)) sairDaLista(doc, linha);
  else if (!CRITERIO_VAZIO.test(textoDaLinha(linha))) novoItem(doc, linha);
  else if (linha.parentElement!.children.length > 1) sairDaLista(doc, linha);
  else return; // o único critério, ainda sem texto: fica
  doc.mudou("outra");
}

function noCodigo(doc: Documento, pre: HTMLElement): void {
  const texto = textoPuro(pre);
  if (doc.noFim(pre) && /\n\n\n?$/.test(texto)) {
    // Duas linhas vazias no fim do código: sai do bloco.
    pre.replaceChildren(h("code", null, texto.replace(/\n+$/, "")));
    const p = novaLinha("p");
    pre.after(p);
    doc.cursorNoInicio(p);
    return;
  }
  const fim = doc.noFim(pre) && !texto.endsWith("\n");
  doc.inserirTexto(fim ? "\n\n" : "\n");
  // A última quebra só abre a linha (sem ela, a linha vazia do fim não aparece).
  if (fim) doc.porCursor(getSelection()!.anchorNode!, 1);
}

/** Enter num item vazio sai da lista (ou sobe um nível). */
function sairDaLista(doc: Documento, li: HTMLElement): void {
  if (diminuirRecuo(li)) return doc.cursorNoFim(li);
  const p = itemParaParagrafo(li);
  if (!vazia(p)) p.replaceChildren(h("br"));
  doc.cursorNoInicio(p);
}

function novoItem(doc: Documento, li: HTMLElement): void {
  const criterio = CRITERIO.test(textoDaLinha(li).trim()) && doc.noFim(li) ? proximoCriterio(doc.raiz) : "";
  const nova = h("li", { class: li.classList.contains("tarefa") ? "tarefa" : null, "data-marcador": li.dataset.marcador });
  doc.dividir(li, nova);
  if (!criterio) return doc.cursorNoInicio(nova);
  nova.querySelector("br")?.remove();
  nova.prepend(criterio);
  doc.porCursor(nova.firstChild!, criterio.length);
}

/** Parágrafo, título ou citação. `---` e ``` viram a linha e o bloco de código. */
function noTexto(doc: Documento, linha: HTMLElement): void {
  const texto = textoDaLinha(linha).trim();
  const citacao = linha.closest("blockquote");
  if (linha.nodeName === "P" && /^(-{3,}|\*{3,}|_{3,})$/.test(texto)) {
    const p = novaLinha("p");
    linha.replaceWith(h("hr"), p);
    doc.cursorNoInicio(p);
  } else if (linha.nodeName === "P" && /^```[\w-]*$/.test(texto)) {
    const pre = h("pre", { "data-lingua": texto.slice(3) || null }, h("code", null, "\n"));
    linha.replaceWith(pre);
    doc.porCursor(pre.firstChild!.firstChild!, 0);
  } else if (citacao && vazia(linha)) {
    citacao.after(linha);
    if (!citacao.childNodes.length) citacao.remove();
    doc.cursorNoInicio(linha);
  } else {
    const nova = h("p");
    doc.dividir(linha, nova);
    doc.cursorNoInicio(nova);
  }
}
