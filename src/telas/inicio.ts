/**
 * Tela de início: abrir um projeto (pasta) ou voltar a um recente.
 */

import { abrirProjeto, escolherProjeto } from "../acoes.js";
import { api } from "../api.js";
import { h } from "../dom.js";

export function desenharInicio(): HTMLElement {
  const recentes = h("ul", { class: "lista" });

  // Busca os recentes depois de desenhar (a tela aparece na hora).
  api
    .projetosRecentes()
    .then((pastas) => {
      if (!pastas.length) {
        recentes.replaceWith(h("p", { class: "vazio" }, "Nenhum projeto aberto ainda."));
        return;
      }
      recentes.replaceChildren(
        ...pastas.map((pasta) =>
          h(
            "li",
            null,
            h("div", null, h("strong", null, nomeDaPasta(pasta)), h("div", { class: "pequeno-texto mono" }, pasta)),
            h("button", { class: "botao secundario pequeno", onclick: () => abrirProjeto(pasta) }, "Abrir"),
          ),
        ),
      );
    })
    .catch(() => recentes.replaceWith(h("p", { class: "vazio" }, "Abra pelo app para ver os projetos recentes.")));

  return h(
    "div",
    { class: "inicio" },
    h(
      "div",
      { class: "inicio-caixa" },
      h("span", { class: "rotulo" }, "Crivo"),
      h("h1", null, "Entregas padronizadas, sem ruído."),
      h(
        "p",
        { class: "suave-texto" },
        "Spec primeiro, gates em cada etapa, QA com evidência e code review contra as regras do seu projeto. A IA trabalha em papéis fechados; quem decide é você.",
      ),
      h("div", { class: "botoes" }, h("button", { class: "botao primario", onclick: escolherProjeto }, "Abrir projeto…")),
      h(
        "div",
        { class: "principios" },
        h("div", null, h("strong", null, "SDD com gates"), "Cada etapa só termina quando o gate passa. Checagens locais: não gastam token."),
        h("div", null, h("strong", null, "Evidência, não promessa"), "O QA testa cada critério e devolve uma tabela pronta para o PR."),
        h("div", null, h("strong", null, "Memória sob controle"), "Decisões vão para .memoria/ só no fim da task, se você pedir."),
      ),
      h("section", { class: "cartao" }, h("span", { class: "rotulo" }, "Recentes"), recentes),
    ),
  );
}

function nomeDaPasta(caminho: string): string {
  return caminho.split(/[\\/]/).filter(Boolean).pop() ?? caminho;
}
