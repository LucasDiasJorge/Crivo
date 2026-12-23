/**
 * O cartão do spec.md: o editor (visual ou Markdown) que salva sozinho enquanto
 * você digita.
 *
 * Técnica "debounce": cada mudança reinicia um cronômetro de 700 ms; só quando
 * você para de digitar o texto é salvo. O Rust devolve a task com o gate
 * reavaliado, e só o cartão do gate é trocado (o editor fica intacto, então o
 * cursor não pula).
 */

import { adiarChecagem } from "../acoes.js";
import { api } from "../api.js";
import { h } from "../dom.js";
import { definir, estado, pastaAtual } from "../estado.js";
import type { VisaoTask } from "../tipos.js";
import { avisarErro } from "./avisos.js";
import { renderizarMarkdown } from "../markdown.js";
import { editorMarkdown } from "./editor-markdown.js";
import { atalhosDaSpec } from "./editor-visual.js";
import { cartaoGate } from "./gate.js";
import { t } from "../i18n.js";

const ESPERA_MS = 700;

/** Salva agora o que o editor aberto ainda não salvou (`null` = nada pendente). */
let salvarAgora: (() => Promise<void>) | null = null;

/** Antes de algo mudar o spec.md por fora do editor: o que você digitou vai primeiro. */
export async function salvarSpecPendente(): Promise<void> {
  await salvarAgora?.();
}

export function editorSpec(visao: VisaoTask): HTMLElement {
  const caminho = h("span", { class: "caminho" }, t(".memoria/tasks/{id}/spec.md", { id: visao.task.id }));
  // Uma etapa que já passou abre só para ler.
  if (visao === estado.etapaVista) {
    return h("section", { class: "cartao" }, h("div", { class: "cartao-topo" }, caminho), renderizarMarkdown(visao.spec_md));
  }

  const situacao = h("span", { class: "pequeno-texto", role: "status" }, t("salvo"));
  let cronometro: number | undefined;

  const salvar = async () => {
    clearTimeout(cronometro);
    cronometro = undefined;
    salvarAgora = null;
    situacao.textContent = t("salvando…");
    try {
      const nova = await api.salvarSpec(pastaAtual(), visao.task.id, editor.texto());
      // Atualiza o estado sem redesenhar a tela inteira...
      definir({ visao: nova }, false);
      // ...e troca só o que depende do texto: o gate e os critérios reconhecidos.
      document.getElementById("cartao-gate")?.replaceWith(cartaoGate(nova.gate, adiarChecagem));
      document.getElementById("cartao-criterios")?.replaceWith(cartaoCriterios(nova));
      if (cronometro === undefined) situacao.textContent = t("salvo");
    } catch (erro) {
      situacao.textContent = t("não salvou");
      avisarErro(erro);
    }
  };

  const editor = editorMarkdown({
    texto: visao.spec_md,
    rotulo: t("Spec da task"),
    atalhos: atalhosDaSpec(),
    aoMudar: () => {
      situacao.textContent = t("editando…");
      clearTimeout(cronometro);
      cronometro = window.setTimeout(salvar, ESPERA_MS);
      salvarAgora = salvar;
    },
    aoSalvar: () => void salvar(), // Ctrl+S salva na hora
    ajudaMarkdown: h(
      "p",
      { class: "pequeno-texto" },
      t("Markdown. Critérios no formato "),
      h("code", null, t("- CA-01: Dado…, quando…, então…")),
      t(". Perguntas abertas como "),
      h("code", null, t("- [ ] pergunta")),
      ".",
    ),
  });

  return h(
    "section",
    { class: "cartao" },
    h("div", { class: "cartao-topo" }, caminho, h("div", { class: "botoes" }, situacao, editor.alternador)),
    editor.corpo,
  );
}

/** Os critérios que o app reconheceu na spec (para você conferir o formato). */
export function cartaoCriterios(visao: VisaoTask): HTMLElement {
  return h(
    "section",
    { class: "cartao suave", id: "cartao-criterios" },
    h("span", { class: "rotulo" }, t("Critérios reconhecidos ({length})", { length: visao.criterios.length })),
    visao.criterios.length
      ? h(
          "ul",
          { class: "lista" },
          visao.criterios.map((c) =>
            h("li", null, h("span", null, h("strong", null, c.id), " ", c.texto || h("span", { class: "vazio" }, t("sem texto")))),
          ),
        )
      : h("p", { class: "vazio" }, t("Nenhum ainda.")),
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
    h("summary", null, t("Spec da task · {length} critério(s)", { length: visao.criterios.length })),
    renderizarMarkdown(visao.spec_md),
  );
}
