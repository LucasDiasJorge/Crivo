/** O que as telas têm em comum: o cabeçalho e o "Carregando…" até o Rust responder. */

import { type Filho, h, trocar } from "../dom.js";
import { t } from "../i18n.js";
import { avisarErro } from "./avisos.js";

export const paginaVazia = (texto: string) => h("div", { class: "pagina" }, h("p", { class: "vazio" }, texto));

export function paginaQueBusca<T>(buscar: Promise<T>, desenhar: (v: T) => Filho): HTMLElement {
  const pagina = paginaVazia(t("Carregando…"));
  // Outra tela já entrou no lugar: não leva para esta o que está em edição lá.
  buscar.then((v) => pagina.isConnected && trocar(pagina, desenhar(v))).catch(avisarErro);
  return pagina;
}

export const cabecalho = (rotulo: string, titulo: string, texto: string, ...resto: Filho[]) =>
  h("header", { class: "cabecalho" }, h("span", { class: "rotulo" }, rotulo), h("h1", null, titulo), h("p", { class: "suave-texto" }, texto), resto);
