/** Backspace no começo da linha: sai da lista, da citação e do código, ou junta com a linha de cima. */

import { ehBloco, textoPuro } from "../../markdown-escrever.js";
import type { Documento } from "./documento.js";
import { ehDica, ehLista, linhasDe, novaLinha, trocarTag, vazia } from "./linhas.js";
import { diminuirRecuo, itemParaParagrafo } from "./listas.js";

export function apagarNoInicio(doc: Documento, linha: HTMLElement): void {
  if (mexer(doc, linha)) doc.mudou("outra");
}

/** `false` quando não há o que fazer: célula, código com texto e a linha depois da dica do modelo. */
function mexer(doc: Documento, linha: HTMLElement): boolean {
  if (linha.matches("td,th")) return false;
  if (linha.nodeName === "LI") {
    doc.cursorNoInicio(diminuirRecuo(linha) ? linha : itemParaParagrafo(linha));
    return true;
  }
  if (linha.nodeName === "PRE") {
    if (textoPuro(linha).trim()) return false;
    const p = novaLinha("p");
    linha.replaceWith(p);
    doc.cursorNoInicio(p);
    return true;
  }
  const citacao = linha.closest("blockquote");
  if (citacao && linha === citacao.firstElementChild) {
    citacao.before(linha);
    if (!citacao.childNodes.length) citacao.remove();
    doc.cursorNoInicio(linha);
    return true;
  }
  const anterior = linha.previousElementSibling as HTMLElement | null;
  if (!anterior || ehDica(anterior)) return false; // a dica do modelo não se apaga sem querer
  if (anterior.nodeName === "HR") anterior.remove();
  else juntarCom(doc, linha, anterior);
  return true;
}

function juntarCom(doc: Documento, linha: HTMLElement, anterior: HTMLElement): void {
  const alvo = ehLista(anterior) ? [...anterior.querySelectorAll<HTMLElement>("li")].at(-1) : /^(P|H\d)$/.test(anterior.nodeName) ? anterior : null;
  if (!alvo) {
    // Tabela, código ou citação: o cursor entra nela; a linha vazia some.
    const ultima = linhasDe(anterior).at(-1);
    if (vazia(linha)) linha.remove();
    if (ultima) doc.cursorNoFim(ultima);
  } else if (vazia(alvo) && alvo.nodeName === "P") {
    alvo.remove();
    doc.cursorNoInicio(linha);
  } else if (/^H\d$/.test(linha.nodeName) && !vazia(linha)) {
    // Um título não se cola no texto de cima: primeiro vira texto.
    doc.cursorNoInicio(trocarTag(linha, "p"));
  } else {
    colarNaLinha(doc, linha, alvo);
  }
}

/** O texto da linha vai para o fim de `alvo`, e o cursor fica na emenda. */
function colarNaLinha(doc: Documento, linha: HTMLElement, alvo: HTMLElement): void {
  doc.cursorNoFim(alvo);
  const { startContainer: no, startOffset: posicao } = doc.intervalo()!;
  if (!vazia(linha)) {
    if (vazia(alvo)) alvo.querySelector(":scope > br")?.remove();
    const corte = [...alvo.childNodes].find(ehBloco) ?? null;
    for (const filho of [...linha.childNodes]) alvo.insertBefore(filho, corte);
  }
  linha.remove();
  doc.porCursor(no, posicao);
}
