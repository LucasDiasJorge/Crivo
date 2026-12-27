/** Os botões que acrescentam um item numa seção ("+ Critério", "+ Pergunta"). */

import { h } from "../../dom.js";
import { t } from "../../i18n.js";
import { textoPuro } from "../../markdown-escrever.js";
import type { Documento } from "./documento.js";
import { CRITERIO, CRITERIO_VAZIO, novaLinha, textoDaLinha, vazia } from "./linhas.js";

/** Um botão que acrescenta um item no fim de uma seção (ex.: "+ Critério" na spec). */
export interface AtalhoDeSecao {
  rotulo: string;
  dica: string;
  /** O título da seção no arquivo (`## <secao>`). É criada no fim, se faltar. */
  secao: string;
  /** Item com caixa de marcar (`- [ ]`)? */
  tarefa?: boolean;
  /** Começa com o próximo id (CA-01, CA-02…)? */
  criterio?: boolean;
}

/** Os botões que acrescentam o que o gate procura, já no formato certo. */
export function atalhosDaSpec(): AtalhoDeSecao[] {
  // Os nomes das seções são os do arquivo (spec.rs procura por eles): não se traduzem.
  return [
    { rotulo: t("+ Critério"), dica: t("Novo critério de aceite, já com o próximo número"), secao: "Critérios de aceite", criterio: true },
    { rotulo: t("+ Pergunta"), dica: t("Nova pergunta em aberto (marque a caixa quando for respondida)"), secao: "Perguntas em aberto", tarefa: true },
  ];
}

/** O número do próximo critério: "CA-03: ". */
export function proximoCriterio(raiz: HTMLElement): string {
  const numeros = [...raiz.querySelectorAll("li")].map((li) => Number(CRITERIO.exec(li.textContent?.trim() ?? "")?.[1] ?? 0));
  return `CA-${String(Math.max(0, ...numeros) + 1).padStart(2, "0")}: `;
}

const semAcento = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").trim().toLowerCase();

export function adicionarNaSecao(doc: Documento, a: AtalhoDeSecao): void {
  const { raiz } = doc;
  let titulo = [...raiz.querySelectorAll<HTMLElement>(":scope > h2")].find((el) => semAcento(textoPuro(el)) === semAcento(a.secao));
  if (!titulo) {
    titulo = h("h2", null, a.secao);
    if (vazia(raiz.lastElementChild as HTMLElement)) raiz.lastElementChild!.before(titulo);
    else raiz.append(titulo);
  }
  let fim: HTMLElement = titulo;
  let lista: HTMLElement | null = null;
  for (let el = titulo.nextElementSibling as HTMLElement | null; el && !/^H[12]$/.test(el.nodeName); el = el.nextElementSibling as HTMLElement | null) {
    if (el.nodeName === "UL") lista = el;
    if (el.nodeName !== "P" || !vazia(el)) fim = el;
  }
  // Já há um item esperando texto? O cursor vai para ele, em vez de criar outro.
  const ultimo = lista?.lastElementChild as HTMLElement | null;
  let li = ultimo && (vazia(ultimo) || (a.criterio && CRITERIO_VAZIO.test(textoDaLinha(ultimo)))) ? ultimo : null;
  if (!li) {
    li = novaLinha("li");
    if (lista) lista.append(li);
    else {
      const vazio = fim.nextElementSibling as HTMLElement | null;
      fim.after(h("ul", null, li));
      if (vazio?.nodeName === "P" && vazia(vazio) && vazio !== raiz.lastElementChild) vazio.remove();
    }
  }
  if (a.tarefa) li.classList.add("tarefa");
  if (a.criterio && vazia(li)) li.replaceChildren(proximoCriterio(raiz));
  doc.cursorNoFim(li);
  li.scrollIntoView({ block: "center" });
  doc.mudou("outra");
}
