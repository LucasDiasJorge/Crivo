/** Listas e itens: entrar, sair, recuar, e uma linha virar outra coisa. */

import { h } from "../../dom.js";
import { parteInline, textoPuro } from "../../markdown-escrever.js";
import { arrumarLinha, ehLista, type TipoDeBloco, trocarTag } from "./linhas.js";

/** Leva um item para fora da lista, como parágrafo (a lista se divide em duas, se preciso). */
export function itemParaParagrafo(li: HTMLElement): HTMLElement {
  while (li.parentElement?.closest("li")) diminuirRecuo(li);
  const lista = li.parentElement!;
  const p = h("p");
  const texto = parteInline(li);
  const dentro = [...li.childNodes].slice(texto.length);
  p.append(...texto);
  const depois: Node[] = [];
  while (li.nextSibling) {
    depois.push(li.nextSibling);
    li.nextSibling.remove();
  }
  lista.after(p, ...dentro);
  if (depois.length) {
    const resto = h(lista.nodeName === "OL" ? "ol" : "ul");
    resto.append(...depois);
    ((dentro[dentro.length - 1] as ChildNode | undefined) ?? p).after(resto);
  }
  li.remove();
  if (!lista.children.length) lista.remove();
  arrumarLinha(p);
  return p;
}

export function aumentarRecuo(li: HTMLElement): boolean {
  const anterior = li.previousElementSibling as HTMLElement | null;
  if (anterior?.nodeName !== "LI") return false;
  let lista = anterior.lastElementChild as HTMLElement | null;
  if (!lista || !ehLista(lista)) {
    lista = h(li.parentElement!.nodeName === "OL" ? "ol" : "ul");
    anterior.append(lista);
  }
  lista.append(li);
  return true;
}

export function diminuirRecuo(li: HTMLElement): boolean {
  const lista = li.parentElement!;
  const pai = lista.parentElement?.closest("li");
  if (!pai) return false;
  // Os irmãos de baixo passam a ser filhos dele: a ordem na tela não muda.
  const irmaos: Element[] = [];
  while (li.nextElementSibling) {
    irmaos.push(li.nextElementSibling);
    li.nextElementSibling.remove();
  }
  if (irmaos.length) {
    const dentro = ehLista(li.lastElementChild) ? li.lastElementChild! : li.appendChild(h(lista.nodeName === "OL" ? "ol" : "ul"));
    dentro.append(...irmaos);
  }
  pai.after(li);
  if (!lista.children.length) lista.remove();
  return true;
}

/** Uma linha qualquer vira parágrafo (item sai da lista, código vira texto). */
export function paraParagrafo(linha: HTMLElement): HTMLElement {
  if (linha.nodeName === "LI") return itemParaParagrafo(linha);
  if (linha.nodeName === "PRE") {
    const partes = textoPuro(linha).replace(/\n$/, "").split("\n");
    const p = h("p", null, partes.flatMap((parte, i) => (i ? [h("br"), parte] : [parte])));
    linha.replaceWith(p);
    arrumarLinha(p);
    return p;
  }
  return trocarTag(linha, "p");
}

/** Uma linha qualquer vira item de lista, junto com a lista vizinha, se houver. */
export function paraItem(linha: HTMLElement, tipo: TipoDeBloco): HTMLElement {
  const tag = tipo === "ol" ? "ol" : "ul";
  const mesmaLista = (el: Element | null) => el?.nodeName === tag.toUpperCase();
  let li = linha;
  if (linha.nodeName === "LI") {
    if (!mesmaLista(linha.parentElement)) trocarTag(linha.parentElement!, tag);
  } else {
    const p = paraParagrafo(linha);
    li = h("li");
    li.append(...p.childNodes);
    const anterior = p.previousElementSibling;
    const seguinte = p.nextElementSibling;
    if (anterior && mesmaLista(anterior)) {
      anterior.append(li);
      p.remove();
      if (seguinte && mesmaLista(seguinte)) {
        anterior.append(...seguinte.childNodes);
        seguinte.remove();
      }
    } else if (seguinte && mesmaLista(seguinte)) {
      seguinte.prepend(li);
      p.remove();
    } else p.replaceWith(h(tag, null, li));
  }
  li.classList.toggle("tarefa", tipo === "tarefa");
  if (tipo !== "tarefa") li.classList.remove("feita");
  if (!li.className) li.removeAttribute("class");
  return li;
}
