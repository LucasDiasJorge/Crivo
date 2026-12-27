/** Tabelas: inserir, andar entre as células, e as linhas e colunas. */

import { h } from "../../dom.js";
import type { Documento } from "./documento.js";
import { novaLinha, vazia } from "./linhas.js";

export function inserirTabela(doc: Documento): void {
  if (!doc.retomar()) return;
  const linha = doc.linhaAtual()!;
  const linhaDeCelulas = (tag: "th" | "td") => h("tr", null, novaLinha(tag), novaLinha(tag));
  const tabela = h("div", { class: "tabela-envoltorio" }, h("table", { class: "tabela" }, h("thead", null, linhaDeCelulas("th")), h("tbody", null, linhaDeCelulas("td"), linhaDeCelulas("td"))));
  const bloco = doc.blocoDe(linha);
  if (bloco.nodeName === "P" && vazia(bloco)) bloco.replaceWith(tabela);
  else bloco.after(tabela);
  doc.cursorNoInicio(tabela.querySelector("th")!);
  doc.mudou("outra");
}

function novaLinhaDeTabela(tabela: HTMLTableElement, depoisDe: HTMLTableRowElement): HTMLTableRowElement {
  const colunas = tabela.rows[0].cells.length;
  const tr = h("tr", null, Array.from({ length: colunas }, () => novaLinha("td")));
  if (depoisDe.parentElement!.nodeName === "THEAD") (tabela.tBodies[0] ?? tabela.appendChild(h("tbody"))).prepend(tr);
  else depoisDe.after(tr);
  return tr;
}

export function irParaCelula(doc: Documento, celula: HTMLTableCellElement, para: "abaixo" | "proxima" | "anterior"): void {
  const tabela = celula.closest("table")!;
  const tr = celula.parentElement as HTMLTableRowElement;
  const todas = [...tabela.querySelectorAll<HTMLTableCellElement>("th,td")];
  let destino: HTMLTableCellElement | undefined;
  if (para === "abaixo") destino = (tabela.rows[tr.rowIndex + 1] ?? novaLinhaDeTabela(tabela, tr)).cells[celula.cellIndex];
  else if (para === "proxima") destino = todas[todas.indexOf(celula) + 1] ?? novaLinhaDeTabela(tabela, tr).cells[0];
  else destino = todas[todas.indexOf(celula) - 1];
  if (destino) doc.cursorNoFim(destino);
}

export function mexerNaTabela(doc: Documento, acao: "+linha" | "-linha" | "+coluna" | "-coluna"): void {
  if (!doc.retomar()) return;
  const celula = doc.celulaAtual();
  if (!celula) return;
  const tabela = celula.closest("table")!;
  const tr = celula.parentElement as HTMLTableRowElement;
  const coluna = celula.cellIndex;
  const colunas = tabela.rows[0].cells.length;
  if (acao === "+linha") doc.cursorNoInicio(novaLinhaDeTabela(tabela, tr).cells[coluna] ?? celula);
  else if (acao === "+coluna") {
    for (const l of tabela.rows) {
      while (l.cells.length <= coluna) l.append(novaLinha("td"));
      l.cells[coluna].after(novaLinha(l.parentElement!.nodeName === "THEAD" ? "th" : "td"));
    }
    doc.cursorNoInicio(tr.cells[coluna + 1]);
  } else if ((acao === "-linha" && tr.parentElement!.nodeName === "THEAD") || (acao === "-coluna" && colunas === 1)) {
    // Sem cabeçalho ou sem colunas não há tabela: some inteira.
    const p = novaLinha("p");
    doc.blocoDe(tabela).replaceWith(p);
    doc.cursorNoInicio(p);
  } else if (acao === "-linha") {
    const vizinha = tabela.rows[tr.rowIndex + 1] ?? tabela.rows[tr.rowIndex - 1];
    tr.remove();
    doc.cursorNoFim(vizinha.cells[Math.min(coluna, vizinha.cells.length - 1)]);
  } else {
    for (const l of tabela.rows) l.cells[coluna]?.remove();
    doc.cursorNoFim(tr.cells[Math.max(0, coluna - 1)] ?? tabela.rows[0].cells[0]);
  }
  doc.mudou("outra");
}
