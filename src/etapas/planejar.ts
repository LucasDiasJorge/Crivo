/**
 * Etapa 2 · Planejar: o Planejador propõe o plano (arquivos e como testar cada
 * critério); você lê, ajusta no editor e aprova. O aprovo é um gate humano.
 */

import { adiarChecagem, aprovarPlano } from "../acoes.js";
import { editorSpec } from "../componentes/editor.js";
import { cartaoFuncionario } from "../componentes/funcionario.js";
import { cartaoGate } from "../componentes/gate.js";
import { cartaoProposta } from "../componentes/proposta.js";
import { h } from "../dom.js";
import { estado } from "../estado.js";
import type { VisaoTask } from "../tipos.js";
import { t } from "../i18n.js";

export function desenharPlanejar(v: VisaoTask): HTMLElement {
  const proposta = v.task.proposta ? cartaoProposta(v.task.proposta) : null;
  const aprovar = h("input", {
    type: "checkbox",
    checked: v.task.plano_aprovado,
    disabled: estado.executando !== null,
    onchange: (e: Event) => aprovarPlano((e.target as HTMLInputElement).checked),
  });

  return h(
    "div",
    { class: "grade-task" },
    h("div", { class: "coluna" }, proposta, editorSpec(v)),
    h(
      "aside",
      { class: "coluna coluna-lateral" },
      cartaoGate(v.gate, adiarChecagem),
      h(
        "section",
        { class: "cartao" },
        h("span", { class: "rotulo" }, t("Seu aprovo")),
        h("label", { class: "marcar" }, aprovar, t("Li o plano e aprovo")),
        h("p", { class: "pequeno-texto" }, t("Se o plano mudar depois, a aprovação cai sozinha.")),
      ),
      cartaoFuncionario({
        papel: "planejador",
        acao: "planejar",
        rotulo: t("Pedir plano ao Planejador"),
        descricao: t("Lê a spec e o código e propõe: abordagem, arquivos e um teste por critério. Vai para ## Plano só se você aplicar."),
        principal: !v.spec_md.includes("### Testes por critério"),
      }),
    ),
  );
}
