/**
 * Etapa 1 · Especificar (SDD): você escreve a spec; o Especificador ajuda a
 * deixá-la testável. O gate confere objetivo, critérios e perguntas em aberto.
 */

import { adiarChecagem } from "../acoes.js";
import { cartaoCriterios, editorSpec } from "../componentes/editor.js";
import { cartaoFuncionario } from "../componentes/funcionario.js";
import { cartaoGate } from "../componentes/gate.js";
import { cartaoProposta } from "../componentes/proposta.js";
import { h } from "../dom.js";
import type { VisaoTask } from "../tipos.js";
import { t } from "../i18n.js";

export function desenharEspecificar(v: VisaoTask): HTMLElement {
  const proposta = v.task.proposta ? cartaoProposta(v.task.proposta) : null;
  return h(
    "div",
    { class: "grade-task" },
    h("div", { class: "coluna" }, proposta, editorSpec(v)),
    h(
      "aside",
      { class: "coluna coluna-lateral" },
      cartaoGate(v.gate, adiarChecagem),
      cartaoFuncionario({
        papel: "especificador",
        acao: "especificar",
        rotulo: t("Pedir ao Especificador"),
        descricao: t("Reescreve o rascunho no formato SDD: critérios testáveis, fora do escopo e só as perguntas que importam. Você revisa antes de aplicar."),
        principal: !v.gate.passou,
      }),
      cartaoCriterios(v),
    ),
  );
}
