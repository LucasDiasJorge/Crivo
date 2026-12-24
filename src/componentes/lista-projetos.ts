/**
 * As duas listas de projetos:
 * - a de abrir (`linhaAbrir`): a linha inteira é o botão. Usada pelos recentes do
 *   Início e pelo diálogo "Abrir workspace";
 * - a editável (`editorDeProjetos`): incluir (um dos sugeridos ou outra pasta),
 *   dizer o papel de cada um e tirar. Usada pelos "Projetos da task" e pelo
 *   diálogo de criar workspace. É um rascunho: quem usa lê `lista()` ao salvar.
 */

import { api } from "../api.js";
import { h, trocar } from "../dom.js";
import { estado } from "../estado.js";
import type { ProjetoDaTask } from "../tipos.js";
import { t } from "../i18n.js";
import { icone, type NomeIcone } from "./icones.js";

/** O nome da pasta, que é como o Crivo chama um projeto. */
export function nomeDaPasta(caminho: string): string {
  return caminho.split(/[\\/]/).filter(Boolean).pop() ?? caminho;
}

interface LinhaAbrir {
  icone: NomeIcone;
  nome: string;
  detalhe: string;
  /** O detalhe é um caminho de pasta? (fonte de código) */
  caminho?: boolean;
  abrir: () => void;
}

/** Um item de `ul.lista-abrir`: clicar em qualquer ponto da linha abre. */
export function linhaAbrir(l: LinhaAbrir): HTMLElement {
  return h(
    "li",
    null,
    h(
      "button",
      { type: "button", class: "linha-abrir", onclick: l.abrir, title: l.detalhe },
      icone(l.icone, 16),
      h("span", { class: "duas-linhas" }, h("strong", null, l.nome), h("span", { class: `pequeno-texto ${l.caminho ? "mono" : ""}` }, l.detalhe)),
    ),
  );
}

interface OpcoesLista {
  inicial: ProjetoDaTask[];
  /** Pastas oferecidas na escolha (as que já estão na lista somem dela). */
  sugestoes: string[];
  /** O que dizer quando não há nenhum. */
  vazio: string;
  dicaPapel: string;
}

export function editorDeProjetos(opcoes: OpcoesLista): { elemento: HTMLElement; lista: () => ProjetoDaTask[] } {
  let lista = opcoes.inicial.map((p) => ({ ...p }));
  const elemento = h("div", { class: "coluna" });

  const incluir = (pasta: string | null) => {
    if (!pasta || lista.some((p) => p.pasta === pasta)) return;
    lista = [...lista, { pasta, papel: "" }];
    desenhar();
  };

  const desenhar = () => {
    const sugestoes = opcoes.sugestoes.filter((s) => !lista.some((p) => p.pasta === s));
    // Escolher já inclui: um clique a menos do que escolher e depois confirmar.
    const escolha = h(
      "select",
      { "aria-label": t("Incluir um projeto…"), onchange: (e: Event) => incluir((e.target as HTMLSelectElement).value) },
      h("option", { value: "" }, t("Incluir um projeto…")),
      sugestoes.map((s) => h("option", { value: s, title: s }, nomeDaPasta(s))),
    );
    trocar(
      elemento,
      lista.length
        ? h(
            "ul",
            { class: "lista lista-projetos" },
            lista.map((p, i) =>
              h(
                "li",
                null,
                h(
                  "div",
                  { class: "campo" },
                  h("strong", null, nomeDaPasta(p.pasta)),
                  h("span", { class: "pequeno-texto mono" }, p.pasta),
                  h("input", {
                    type: "text",
                    value: p.papel,
                    placeholder: opcoes.dicaPapel,
                    "aria-label": opcoes.dicaPapel,
                    oninput: (e: Event) => (lista[i].papel = (e.target as HTMLInputElement).value),
                  }),
                ),
                h("button", { type: "button", class: "botao fantasma pequeno", onclick: () => ((lista = lista.filter((_, j) => j !== i)), desenhar()) }, t("Tirar")),
              ),
            ),
          )
        : h("p", { class: "vazio" }, opcoes.vazio),
      h(
        "div",
        { class: "botoes" },
        sugestoes.length ? escolha : null,
        // O diálogo de pastas é o deste PC: controlando outro, a pasta não seria a de lá.
        estado.outroPc ? null : h("button", { type: "button", class: "botao secundario pequeno", onclick: async () => incluir(await api.escolherPasta().catch(() => null)) }, t("Outra pasta…")),
      ),
    );
  };
  desenhar();
  return { elemento, lista: () => lista };
}
