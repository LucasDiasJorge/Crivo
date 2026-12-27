/**
 * O editor de um .md: o visual (editor-visual.ts) e, para quem quiser, o texto
 * em Markdown. Os dois mexem no mesmo texto; trocar de um para o outro não perde
 * nada. Quem usa decide quando salvar.
 */

import { h } from "../dom.js";
import { t } from "../i18n.js";
import { editorVisual } from "./editor-visual.js";
import type { AtalhoDeSecao } from "./editor-visual/secoes.js";

export type ModoEditor = "visual" | "markdown";

/** O último modo escolhido, lembrado entre as telas (só nesta sessão). */
let modo: ModoEditor = "visual";

export interface OpcoesEditor {
  texto: string;
  /** O nome do documento, para leitores de tela. */
  rotulo: string;
  /** A cada mudança (dos dois modos). */
  aoMudar?(): void;
  /** Ctrl+S. */
  aoSalvar?(): void;
  atalhos?: AtalhoDeSecao[];
  /** O texto de ajuda do modo Markdown (como escrever o que o app reconhece). */
  ajudaMarkdown?: HTMLElement;
}

export interface EditorMarkdown {
  /** O editor, com a barra de botões. */
  corpo: HTMLElement;
  /** Os botões Visual | Markdown. */
  alternador: HTMLElement;
  texto(): string;
}

export function editorMarkdown(opcoes: OpcoesEditor): EditorMarkdown {
  const mudou = () => opcoes.aoMudar?.();
  const visual = editorVisual({ texto: opcoes.texto, rotulo: opcoes.rotulo, aoMudar: mudou, atalhos: opcoes.atalhos });
  const area = h("textarea", { class: "editor", spellcheck: "false", "aria-label": opcoes.rotulo, value: opcoes.texto });
  area.addEventListener("input", mudou);

  /** O modo deste editor (o global pode mudar em outra tela). */
  let atual: ModoEditor = modo;
  const texto = () => (atual === "visual" ? visual.texto() : area.value);

  const corpo = h("div", { class: "editor-markdown" });
  corpo.addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
      e.preventDefault();
      opcoes.aoSalvar?.();
    }
  });

  const alternador = h("div", { class: "segmentado", role: "group", "aria-label": t("Modo do editor") });
  const mostrar = () => {
    corpo.replaceChildren(...(atual === "visual" ? [visual.elemento] : [area, ...(opcoes.ajudaMarkdown ? [opcoes.ajudaMarkdown] : [])]));
    const botao = (qual: ModoEditor, rotulo: string, dica: string) =>
      h("button", { type: "button", class: atual === qual ? "escolhido" : "", title: dica, "aria-pressed": String(atual === qual), onclick: () => trocarModo(qual) }, rotulo);
    alternador.replaceChildren(
      botao("visual", t("Visual"), t("Escrever direto no documento formatado")),
      botao("markdown", t("Markdown"), t("Ver e editar o texto do arquivo .md")),
    );
  };
  const trocarModo = (novo: ModoEditor) => {
    if (novo === atual) return;
    const md = texto();
    // Só recarrega o outro lado se o texto mudou por aqui (mantém o desfazer dele).
    if (novo === "visual" && md !== visual.texto()) visual.definirTexto(md);
    if (novo === "markdown" && md !== area.value) area.value = md;
    atual = modo = novo;
    mostrar();
  };
  mostrar();

  return { corpo, alternador, texto };
}
