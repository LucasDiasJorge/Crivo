/**
 * Etapa 1 · Especificar (SDD): o Entrevistador pergunta o que falta decidir no
 * escopo, você escreve a spec e o Especificador ajuda a deixá-la testável. O
 * gate confere objetivo, critérios e perguntas sem resposta.
 */

import { adiarChecagem } from "../acoes.js";
import { cartaoCriterios, editorSpec } from "../componentes/editor.js";
import { cartaoAgente } from "../componentes/agente.js";
import { cartaoGate } from "../componentes/gate.js";
import { cartaoProposta } from "../componentes/proposta.js";
import { h } from "../dom.js";
import type { VisaoTask } from "../tipos.js";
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
      cartaoAgente({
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
        descricao: t("Reescreve o rascunho no formato SDD: critérios testáveis, fora do escopo e só as perguntas que importam. Você revisa antes de aplicar."),
        principal: !v.gate.passou && entrevistou,
      }),
      cartaoCriterios(v),
    ),
  );
}
