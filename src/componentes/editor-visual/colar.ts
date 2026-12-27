/** Copiar e colar: sai como Markdown; o que entra é só o texto, formatado como Markdown. */

import { h } from "../../dom.js";
import { blocosDe, escreverTrecho } from "../../markdown-escrever.js";
import type { Documento } from "./documento.js";
import { ehLista, linhasDe, vazia } from "./linhas.js";

export function copiar(doc: Documento, e: ClipboardEvent): void {
  const r = doc.intervalo();
  if (!r || r.collapsed || !e.clipboardData) return;
  e.preventDefault();
  // Copia como Markdown: colar aqui (ou num .md) mantém a formatação.
  e.clipboardData.setData("text/plain", escreverTrecho(r.cloneContents()));
  if (e.type === "cut") {
    doc.apagarSelecao();
    doc.mudou("outra");
  }
}

export function colar(doc: Documento, e: ClipboardEvent): void {
  e.preventDefault();
  // Só o texto: a formatação de fora não entra, mas Markdown colado aparece formatado.
  const texto = (e.clipboardData?.getData("text/plain") ?? "").replace(/\r\n?/g, "\n");
  if (!texto) return;
  doc.apagarSelecao();
  const linha = doc.linhaAtual();
  if (!linha) return;
  if (linha.nodeName === "PRE") doc.inserirTexto(texto);
  else if (linha.matches("td,th")) doc.inserirTexto(texto.trim().replace(/\s*\n\s*/g, " "));
  else {
    const blocos = blocosDe(texto.replace(/\n+$/, ""));
    // A leitura tira os espaços das pontas; num pedaço de frase, eles separam as palavras.
    if (blocos.length === 1 && blocos[0].nodeName === "P") {
      blocos[0].prepend(/^[ \t]*/.exec(texto)![0]);
      blocos[0].append(/[ \t]*$/.exec(texto)![0]);
      blocos[0].normalize();
    }
    colarBlocos(doc, linha, blocos);
  }
  doc.mudou("outra");
}

function colarBlocos(doc: Documento, linha: HTMLElement, blocos: HTMLElement[]): void {
  const primeiro = blocos[0];
  if (!primeiro) return;
  // Uma linha só (ou texto simples): entra no meio do texto.
  if (blocos.length === 1 && primeiro.nodeName === "P" && (linha.nodeName !== "LI" || !primeiro.querySelector("br"))) {
    const nos = [...primeiro.childNodes];
    const r = doc.intervalo()!;
    if (vazia(linha)) linha.querySelector(":scope > br")?.remove();
    r.insertNode(primeiro);
    primeiro.replaceWith(...nos);
    const ultimo = nos[nos.length - 1];
    if (ultimo.nodeType === Node.TEXT_NODE) doc.porCursor(ultimo, ultimo.nodeValue!.length);
    else doc.porCursor(ultimo.parentNode!, [...ultimo.parentNode!.childNodes].indexOf(ultimo as ChildNode) + 1);
    return;
  }
  // Numa lista, itens e linhas coladas viram itens da mesma lista.
  if (linha.nodeName === "LI" && blocos.every((b) => ehLista(b) || b.nodeName === "P")) {
    const itens = blocos.flatMap((b) => (ehLista(b) ? ([...b.children] as HTMLElement[]) : [h("li", null, ...b.childNodes)]));
    linha.after(...itens);
    if (vazia(linha)) linha.remove();
    doc.cursorNoFim(itens[itens.length - 1]);
    return;
  }
  let ancora = linha;
  if (linha.nodeName === "LI") ancora = doc.blocoDe(linha);
  else if (!vazia(linha) && !doc.noFim(linha)) doc.dividir(linha, h("p"));
  ancora.after(...blocos);
  if (ancora === linha && vazia(linha)) linha.remove();
  const ultimo = blocos[blocos.length - 1];
  const linhas = linhasDe(ultimo);
  if (linhas.length) doc.cursorNoFim(linhas[linhas.length - 1]);
}
