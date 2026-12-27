/** Lugares para clicar e escrever, e as ajudas em cinza das linhas vazias. */

import { h } from "../../dom.js";
import { t } from "../../i18n.js";
import { ehBloco } from "../../markdown-escrever.js";
import type { Documento } from "./documento.js";
import { CRITERIO_VAZIO, ehDica, novaLinha, textoDaLinha, trocarTag, vazia } from "./linhas.js";

/**
 * Todo documento precisa de lugares para clicar e escrever: um parágrafo vazio
 * nas seções sem conteúdo e no fim. Vazio não vai para o arquivo.
 */
export function garantirLugares(doc: Documento): void {
  const { raiz } = doc;
  for (const no of [...raiz.childNodes]) {
    // Texto solto ou <div> do navegador vira parágrafo.
    if (!ehBloco(no)) {
      const anterior = no.previousSibling;
      if (no.nodeType === Node.TEXT_NODE && !no.nodeValue?.trim()) no.remove();
      else if (anterior?.nodeName === "P" && (anterior as HTMLElement).dataset.solto) doc.mantendoCursor(() => (anterior.appendChild(no), null));
      else doc.mantendoCursor(() => {
        const p = h("p", { "data-solto": "1" });
        no.replaceWith(p);
        p.append(no);
        return p;
      });
    } else if (no.nodeName === "DIV" && !no.className) doc.mantendoCursor(() => trocarTag(no, "p"));
  }
  raiz.querySelectorAll<HTMLElement>("[data-solto]").forEach((p) => delete p.dataset.solto);

  for (const titulo of raiz.querySelectorAll(":scope > h2")) {
    let ultimo: Element = titulo;
    while (ehDica(ultimo.nextElementSibling)) ultimo = ultimo.nextElementSibling!;
    const proximo = ultimo.nextElementSibling;
    if (!proximo || /^H[12]$/.test(proximo.nodeName)) ultimo.after(novaLinha("p"));
  }
  if (raiz.lastElementChild?.nodeName !== "P") raiz.append(novaLinha("p"));
}

/** Os textos de ajuda em cinza ("Escreva aqui…") nas linhas vazias. São só CSS: não entram no texto. */
export function atualizarFantasmas(raiz: HTMLElement): void {
  for (const el of raiz.querySelectorAll<HTMLElement>("p,li")) {
    let ajuda = "";
    if (el.nodeName === "LI") {
      if (vazia(el)) ajuda = el.classList.contains("tarefa") ? t("Escreva a pergunta…") : t("Escreva o item…");
      else if (CRITERIO_VAZIO.test(textoDaLinha(el))) ajuda = t("Dado…, quando…, então…");
    } else if (el.parentElement === raiz && vazia(el) && (el === raiz.firstElementChild || ehDica(el.previousElementSibling) || el.previousElementSibling?.nodeName === "H2")) {
      ajuda = t("Escreva aqui…");
    }
    if ((el.dataset.ajuda ?? "") === ajuda) continue;
    if (ajuda) el.dataset.ajuda = ajuda;
    else delete el.dataset.ajuda;
  }
}
