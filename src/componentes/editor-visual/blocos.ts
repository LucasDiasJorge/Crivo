/** O que os botões de formato fazem com a linha ou com a seleção. */

import { h } from "../../dom.js";
import { t } from "../../i18n.js";
import { INVISIVEL } from "../../markdown-escrever.js";
import type { Documento } from "./documento.js";
import { novaLinha, textoDaLinha, type TipoDeBloco, tipoDaLinha, trocarTag } from "./linhas.js";
import { paraItem, paraParagrafo } from "./listas.js";

export function transformar(doc: Documento, tipo: TipoDeBloco): void {
  if (!doc.retomar()) return;
  const linhas = doc.linhasSelecionadas();
  const primeira = linhas[0];
  if (!primeira) return;

  // Numa tabela (ou já num código), "Texto" abre um parágrafo logo abaixo.
  if (primeira.matches("td,th") || (primeira.nodeName === "PRE" && tipo === "p")) {
    if (tipo !== "p") return;
    const p = novaLinha("p");
    doc.blocoDe(primeira).after(p);
    doc.cursorNoInicio(p);
    doc.mudou("outra");
    return;
  }

  // Clicar de novo no tipo que já está ativo volta para texto.
  const desligar = tipo !== "p" && linhas.every((l) => tipoDaLinha(l) === tipo);
  doc.mantendoCursor(() => {
    let ultima: HTMLElement | null = null;
    if (tipo === "pre" && !desligar) {
      const pre = h("pre", null, h("code", null, linhas.map(textoDaLinha).join("\n") || "\n"));
      const ps = linhas.map(paraParagrafo);
      ps[0].before(pre);
      ps.forEach((p) => p.remove());
      return pre.firstElementChild as HTMLElement;
    }
    for (const linha of linhas) {
      if (desligar || tipo === "p") ultima = paraParagrafo(linha);
      else if (tipo === "h2" || tipo === "h3") ultima = trocarTag(paraParagrafo(linha), tipo);
      else ultima = paraItem(linha, tipo);
    }
    return ultima;
  });
  doc.mudou("outra");
}

export function formatar(doc: Documento, comando: "bold" | "italic"): void {
  if (!doc.retomar() || doc.linhaAtual()?.matches("pre,h1,h2,h3,h4")) return;
  doc.comandoDoNavegador(comando);
  doc.mudou("outra");
}

/** Põe ou tira o `código` da seleção. */
export function alternarCodigo(doc: Documento): void {
  if (!doc.retomar()) return;
  const r = doc.intervalo()!;
  const linha = doc.linhaAtual();
  if (linha?.nodeName === "PRE") return;
  const dentro = (r.commonAncestorContainer instanceof HTMLElement ? r.commonAncestorContainer : r.commonAncestorContainer.parentElement)?.closest("code");
  if (dentro) {
    const nos = [...dentro.childNodes];
    doc.mantendoCursor(() => (dentro.replaceWith(...nos), linha));
  } else {
    if (linha !== doc.linhaDe(r.endContainer)) return; // código em linha não atravessa linhas
    const texto = r.toString().replaceAll(INVISIVEL, "") || t("código");
    const code = h("code", null, texto);
    r.deleteContents();
    r.insertNode(code);
    code.after(INVISIVEL);
    getSelection()?.setBaseAndExtent(code.firstChild!, 0, code.firstChild!, texto.length);
  }
  doc.mudou("outra");
}
