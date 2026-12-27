/**
 * Etapa 1 · Especificar (SDD): o Entrevistador pergunta o que falta decidir no
 * escopo, você escreve a spec e o Especificador ajuda a deixá-la testável. O
 * gate confere objetivo, critérios e perguntas sem resposta.
 */

import { adiarChecagem, definirPequena, definirTipo } from "../acoes.js";
import { cartaoCriterios } from "../componentes/criterios.js";
import { editorSpec } from "../componentes/editor.js";
import { cartaoAgente } from "../componentes/agente.js";
import { cartaoGate } from "../componentes/gate.js";
import { cartaoProposta } from "../componentes/proposta.js";
import { h } from "../dom.js";
import type { TipoDaTask, VisaoTask } from "../tipos.js";
import { NOME_TIPO } from "../tipos.js";
import { t } from "../i18n.js";

export function desenharEspecificar(v: VisaoTask): HTMLElement {
  const proposta = v.task.proposta ? cartaoProposta(v.task.proposta) : null;
  // O caminho natural: primeiro as perguntas, depois a spec.
  const entrevistou = v.task.execucoes.some((e) => e.acao === "perguntar" && e.ok);
  return h(
    "div",
    { class: "grade-task" },
    h("div", { class: "coluna" }, proposta, editorSpec(v)),
    h(
      "aside",
      { class: "coluna coluna-lateral" },
      cartaoGate(v.gate, adiarChecagem),
      // Um PC com um Crivo anterior ainda não tem os tipos.
      v.task.tipo
        ? h(
            "label",
            { class: "campo", title: t("Muda as seções da spec e o que o Especificador cobra") },
            h("span", null, t("Tipo da task")),
            h(
              "select",
              { onchange: (e: Event) => void definirTipo((e.target as HTMLSelectElement).value as TipoDaTask) },
              Object.entries(NOME_TIPO).map(([valor, nome]) => h("option", { value: valor, selected: valor === v.task.tipo }, nome)),
            ),
          )
        : null,
      h(
        "label",
        { class: "opcao", title: t("Para um ajuste de poucas linhas. O código passa pela revisão e pelo QA do mesmo jeito.") },
        h("input", { type: "checkbox", checked: v.task.pequena, onchange: (e: Event) => void definirPequena((e.target as HTMLInputElement).checked) }),
        h("span", null, t("Task pequena"), h("span", { class: "pequeno-texto" }, ` · ${t("spec curta, sem a etapa Planejar")}`)),
      ),
      // Numa task pequena não há escopo para entrevistar.
      v.task.pequena
        ? null
        : cartaoAgente({
            papel: "entrevistador",
            acao: "perguntar",
            rotulo: entrevistou ? t("Perguntar mais") : t("Perguntar sobre o escopo"),
            descricao: t("Lê o rascunho e o código e pergunta o que falta decidir: limites, casos de borda, erros, dados e integrações. Um rascunho de poucas linhas já basta."),
            principal: !v.gate.passou && !entrevistou,
          }),
      cartaoAgente({
        papel: "especificador",
        acao: "especificar",
        rotulo: t("Pedir ao Especificador"),
        descricao: v.task.pequena
          ? t("Escreve o objetivo e o critério de aceite a partir do seu rascunho. Você revisa antes de aplicar.")
          : t("Reescreve o rascunho no formato SDD: critérios testáveis, fora do escopo e só as perguntas que importam. Você revisa antes de aplicar."),
        principal: !v.gate.passou && (entrevistou || v.task.pequena),
      }),
      cartaoCriterios(v),
    ),
  );
}
