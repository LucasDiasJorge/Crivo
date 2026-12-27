/** As linhas do documento (parágrafo, título, item, código, célula): perguntas e pequenos consertos. */

import { h } from "../../dom.js";
import { parteInline, textoPuro } from "../../markdown-escrever.js";

export type TipoDeBloco = "p" | "h2" | "h3" | "ul" | "ol" | "tarefa" | "pre";

export const LINHAS = "p,h1,h2,h3,h4,h5,h6,li,pre,td,th";
export const CRITERIO = /^CA-(\d+)/i;
export const CRITERIO_VAZIO = /^CA-\d+\s*:?\s*$/i;

export const textoDaLinha = (linha: HTMLElement) => parteInline(linha).map(textoPuro).join("");
export const vazia = (linha: HTMLElement) => textoDaLinha(linha).trim() === "" && !parteInline(linha).some((n) => n instanceof HTMLElement && n.classList.contains("dica"));
export const ehLista = (el: Node | null | undefined): boolean => el?.nodeName === "UL" || el?.nodeName === "OL";
export const ehDica = (el: Element | null | undefined): boolean => !!el?.classList.contains("dica");

/** As linhas de um bloco: ele mesmo, ou as que estão dentro (itens, células, citação). */
export const linhasDe = (bloco: HTMLElement): HTMLElement[] => (bloco.matches(LINHAS) ? [bloco] : [...bloco.querySelectorAll<HTMLElement>(LINHAS)]);

export function tipoDaLinha(linha: HTMLElement | null): string {
  if (linha?.nodeName !== "LI") return linha?.nodeName.toLowerCase() ?? "";
  return linha.classList.contains("tarefa") ? "tarefa" : linha.parentElement!.nodeName.toLowerCase();
}

/** Uma linha vazia: sem o <br>, não haveria onde pôr o cursor. */
export const novaLinha = <K extends "p" | "li" | "td" | "th">(tag: K) => h(tag, null, h("br"));

/** Tira restos vazios (<strong></strong>) e garante o <br> da linha vazia. */
export function arrumarLinha(linha: HTMLElement): void {
  linha.querySelectorAll("strong,b,em,i,code,span").forEach((el) => {
    if (!el.textContent && !el.querySelector("br") && el.closest(LINHAS) === linha) el.remove();
  });
  if (linha.nodeName !== "PRE" && textoDaLinha(linha) === "") linha.prepend(h("br"));
}

export function trocarTag(el: HTMLElement, tag: "p" | "h2" | "h3" | "ul" | "ol"): HTMLElement {
  if (el.nodeName === tag.toUpperCase()) return el;
  const novo = h(tag);
  novo.append(...el.childNodes);
  el.replaceWith(novo);
  return novo;
}
