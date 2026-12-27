/** Quem gosta de digitar Markdown: "- ", "## ", "[ ] ", `código` e **negrito** ganham a forma enquanto você escreve. */

import { h } from "../../dom.js";
import { inline } from "../../markdown.js";
import { INVISIVEL, textoPuro } from "../../markdown-escrever.js";
import type { Documento } from "./documento.js";
import { arrumarLinha } from "./linhas.js";
import { paraItem } from "./listas.js";

/** Olha o último caractere digitado. Devolve se a linha mudou de forma. */
export function atalhoAoDigitar(doc: Documento, linha: HTMLElement, digitado: string): boolean {
  if (/\s/.test(digitado)) return atalhoDeBloco(doc, linha);
  if (/[`*_)]/.test(digitado)) return atalhoInline(doc);
  return false;
}

/** "- ", "## ", "[ ] "… no começo da linha viram o bloco. */
function atalhoDeBloco(doc: Documento, linha: HTMLElement): boolean {
  if (linha.nodeName !== "P" && linha.nodeName !== "LI") return false;
  const antes = doc.antesDoCursor(linha);
  if (antes?.endContainer.nodeType !== Node.TEXT_NODE) return false;
  const achado = /^(#{1,4}|[-*+]|\d{1,3}[.)]|\[[ xX]?\]|>)\s$/.exec(textoPuro(antes.cloneContents()));
  if (!achado) return false;
  const m = achado[1];
  if (linha.nodeName === "LI" && !m.startsWith("[")) return false;
  antes.deleteContents();
  arrumarLinha(linha);

  let novo: HTMLElement;
  if (m.startsWith("#")) {
    novo = m === "#" && !doc.raiz.querySelector("h1") ? h("h1") : m.length <= 2 ? h("h2") : h("h3");
    novo.append(...linha.childNodes);
    linha.replaceWith(novo);
  } else if (m === ">") {
    novo = linha;
    const citacao = h("blockquote");
    linha.replaceWith(citacao);
    citacao.append(linha);
  } else {
    novo = paraItem(linha, m.startsWith("[") ? "tarefa" : /^\d/.test(m) ? "ol" : "ul");
    novo.classList.toggle("feita", /x/i.test(m));
    if (!novo.className) novo.removeAttribute("class");
  }
  doc.cursorNoInicio(novo);
  return true;
}

/** `código`, **negrito**, *itálico* e [link](url): ao fechar, ganham a forma. */
function atalhoInline(doc: Documento): boolean {
  const r = doc.intervalo();
  const no = r?.startContainer;
  if (!r?.collapsed || !(no instanceof Text) || no.parentElement!.closest("code,pre")) return false;
  const partes = inline(no.data.slice(0, r.startOffset));
  const ultima = partes.pop();
  if (!(ultima instanceof HTMLElement)) return false;
  const depois = document.createTextNode(INVISIVEL + no.data.slice(r.startOffset));
  // Só a última muda; o que vem antes fica como texto.
  no.replaceWith(...partes.map((p) => (p instanceof Node ? p : String(p))), ultima, depois);
  doc.porCursor(depois, 1);
  return true;
}
