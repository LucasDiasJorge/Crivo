/**
 * O reject do QA do time: alguém testou a entrega e devolveu. O diálogo pergunta o
 * que voltou e qual critério falhou. Dali em diante é o caminho de sempre do QA:
 * corrigir, testar de novo, provar (fluxo/criterios.rs › registrar_reject).
 *
 * Serve ao PC e ao celular: quem chama diz o que "registrar" faz.
 */

import { h } from "../dom.js";
import type { ResultadoCriterio, RodadaQa, Task, VisaoTask } from "../tipos.js";
import { t } from "../i18n.js";
import { campo } from "./campos.js";
import { abrirFormulario } from "./dialogo.js";

export interface NovoReject {
  /** O que o QA encontrou. */
  texto: string;
  /** `CA-02`. Vazio: a spec não previa o caso. */
  criterio: string;
  /** O que deveria acontecer (só sem critério): vira um critério novo. */
  esperado: string;
}

/**
 * Pergunta e registra. `registrar` diz se deu certo: num erro, o diálogo continua
 * aberto, com o que você escreveu.
 */
export function abrirReject(v: VisaoTask, registrar: (reject: NovoReject, corrigir: boolean) => Promise<boolean>): void {
  // `null` = ainda não escolheu. Nada vem marcado: um critério errado custaria uma correção errada.
  let criterio: string | null = null;

  const texto = h("textarea", { rows: 5, placeholder: t("Os passos, o que apareceu e o que era esperado. Dá para colar do ticket.") });
  const esperado = h("textarea", { rows: 2, placeholder: t("Dado…, quando…, então…") });
  const campoEsperado = campo(t("O que deveria acontecer (vira um critério novo na spec)"), esperado);
  campoEsperado.hidden = true;

  const opcao = (id: string, rotulo: HTMLElement) =>
    h(
      "label",
      { class: "opcao" },
      h("input", {
        type: "radio",
        name: "criterio",
        onchange: () => {
          criterio = id;
          campoEsperado.hidden = id !== "";
          if (id === "") esperado.focus();
        },
      }),
      rotulo,
    );
  const opcoes = h(
    "div",
    { class: "lista-opcoes", role: "radiogroup", "aria-label": t("Qual critério falhou") },
    v.criterios.map((c) => opcao(c.id, h("span", null, h("strong", null, c.id), ` ${c.texto}`))),
    opcao("", h("span", null, t("Nenhum: a spec não previa este caso"))),
  );

  const enviar = (corrigir: boolean) => () => {
    const esperava = criterio === "" ? esperado.value.trim() : "";
    const falta = !texto.value.trim() ? texto : criterio === null ? opcoes.querySelector("input") : criterio === "" && !esperava ? esperado : null;
    if (criterio === null || falta) return falta?.focus(), false;
    return registrar({ texto: texto.value.trim(), criterio, esperado: esperava }, corrigir);
  };
  abrirFormulario({
    titulo: t("O QA rejeitou"),
    texto: t("O critério volta a reprovar e a task volta para o QA. Registre um reject por problema: a correção leva todos de uma vez."),
    corpo: [campo(t("O que o QA encontrou"), texto), h("div", { class: "campo" }, h("span", null, t("Qual critério falhou")), opcoes), campoEsperado],
    outro: { rotulo: t("Só registrar"), aoEnviar: enviar(false) },
    enviar: t("Registrar e corrigir"),
    aoEnviar: enviar(true),
  });
  texto.focus();
}

/** Embaixo do critério, os rejects que ele já teve. Na rodada do próprio reject, o relato é a evidência. */
export function rejectsDoCriterio(task: Task, rodada: RodadaQa, r: ResultadoCriterio): HTMLElement[] {
  return task.rejects
    .filter((j) => j.criterio === r.id && j.rodada <= rodada.rodada && !r.evidencia.includes(j.texto))
    .map((j) => h("div", { class: "pequeno-texto", style: "margin-top:4px" }, h("strong", null, j.id), ` ${j.texto}`));
}
