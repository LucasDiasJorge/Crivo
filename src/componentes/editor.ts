/**
 * Editor do spec.md: um <textarea> que salva sozinho enquanto você digita.
 *
 * Técnica "debounce": cada tecla reinicia um cronômetro de 700 ms; só quando
 * você para de digitar o texto é salvo. O Rust devolve a task com o gate
 * reavaliado, e só o cartão do gate é trocado (o editor fica intacto, então o
 * cursor não pula).
 */

import { api } from "../api.js";
import { h } from "../dom.js";
import { definir, pastaAtual } from "../estado.js";
import type { VisaoTask } from "../tipos.js";
import { avisarErro } from "./avisos.js";
import { renderizarMarkdown } from "../markdown.js";
import { cartaoGate } from "./gate.js";

const ESPERA_MS = 700;

/** Editar o texto ou ver formatado. Lembrado entre as telas (só nesta sessão). */
let modo: "editar" | "ver" = "editar";

export function editorSpec(visao: VisaoTask): HTMLElement {
  const situacao = h("span", { class: "pequeno-texto" }, "salvo");
  const area = h("textarea", { class: "editor", spellcheck: "false", value: visao.spec_md });
  let cronometro: number | undefined;

  const salvar = async () => {
    situacao.textContent = "salvando…";
    try {
      const nova = await api.salvarSpec(pastaAtual(), visao.task.id, area.value);
      // Atualiza o estado sem redesenhar a tela inteira...
      definir({ visao: nova }, false);
      // ...e troca só o que depende do texto: o gate e os critérios reconhecidos.
      document.getElementById("cartao-gate")?.replaceWith(cartaoGate(nova.gate));
      document.getElementById("cartao-criterios")?.replaceWith(cartaoCriterios(nova));
      situacao.textContent = "salvo";
    } catch (erro) {
      situacao.textContent = "não salvou";
      avisarErro(erro);
    }
  };

  area.addEventListener("input", () => {
    situacao.textContent = "editando…";
    clearTimeout(cronometro);
    cronometro = window.setTimeout(salvar, ESPERA_MS);
  });
  // Ctrl+S salva na hora.
  area.addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
      e.preventDefault();
      clearTimeout(cronometro);
      void salvar();
    }
  });

  // O corpo do cartão: o editor, ou a spec formatada (do texto atual, mesmo não salvo).
  const corpo = h("div");
  const alternador = h("div", { class: "segmentado", role: "group", "aria-label": "Modo da spec" });
  const mostrar = () => {
    corpo.replaceChildren(modo === "editar" ? area : renderizarMarkdown(area.value));
    alternador.replaceChildren(
      h("button", { type: "button", class: modo === "editar" ? "escolhido" : "", onclick: () => ((modo = "editar"), mostrar()) }, "Editar"),
      h("button", { type: "button", class: modo === "ver" ? "escolhido" : "", onclick: () => ((modo = "ver"), mostrar()) }, "Ver"),
    );
  };
  mostrar();

  return h(
    "section",
    { class: "cartao" },
    h(
      "div",
      { class: "cartao-topo" },
      h("span", { class: "caminho" }, `.memoria/tasks/${visao.task.id}/spec.md`),
      h("div", { class: "botoes" }, situacao, alternador),
    ),
    corpo,
    h(
      "p",
      { class: "pequeno-texto" },
      "Markdown. Critérios no formato ",
      h("code", null, "- CA-01: Dado…, quando…, então…"),
      ". Perguntas abertas como ",
      h("code", null, "- [ ] pergunta"),
      ".",
    ),
  );
}

/** Os critérios que o app reconheceu na spec (para você conferir o formato). */
export function cartaoCriterios(visao: VisaoTask): HTMLElement {
  return h(
    "section",
    { class: "cartao suave", id: "cartao-criterios" },
    h("span", { class: "rotulo" }, `Critérios reconhecidos (${visao.criterios.length})`),
    visao.criterios.length
      ? h(
          "ul",
          { class: "lista" },
          visao.criterios.map((c) =>
            h("li", null, h("span", null, h("strong", null, c.id), " ", c.texto || h("span", { class: "vazio" }, "sem texto"))),
          ),
        )
      : h("p", { class: "vazio" }, "Nenhum ainda."),
  );
}

/**
 * A spec só para ler, recolhível: nas etapas em que ela não é mais editada
 * (Implementar em diante), para conferir os critérios sem sair da tela.
 */
export function cartaoSpecLeitura(visao: VisaoTask): HTMLElement {
  return h(
    "details",
    { class: "cartao" },
    h("summary", null, `Spec da task · ${visao.criterios.length} critério(s)`),
    renderizarMarkdown(visao.spec_md),
  );
}
