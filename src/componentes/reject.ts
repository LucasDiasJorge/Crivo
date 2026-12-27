/**
 * O reject do QA do time: alguém testou a entrega e devolveu. O diálogo pergunta o
 * que voltou e qual critério falhou. Dali em diante é o caminho de sempre do QA:
 * corrigir, testar de novo, provar (fluxo.rs › registrar_reject).
 *
 * Serve ao PC (acoes.ts) e ao celular: quem chama diz o que "registrar" faz.
 */

import { h, porId, trocar } from "../dom.js";
import type { ResultadoCriterio, RodadaQa, Task, VisaoTask } from "../tipos.js";
import { t } from "../i18n.js";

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
  const dialogo = porId<HTMLDialogElement>("dialogo");
  // `null` = ainda não escolheu. Nada vem marcado: um critério errado custaria uma correção errada.
  let criterio: string | null = null;

  const texto = h("textarea", { rows: 5, placeholder: t("Os passos, o que apareceu e o que era esperado. Dá para colar do ticket.") });
  const esperado = h("textarea", { rows: 2, placeholder: t("Dado…, quando…, então…") });
  const campoEsperado = h("label", { class: "campo", hidden: true }, h("span", null, t("O que deveria acontecer (vira um critério novo na spec)")), esperado);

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

  let enviando = false; // dois cliques não registram dois rejects
  const enviar = async (corrigir: boolean) => {
    if (enviando) return;
    if (!texto.value.trim()) return texto.focus();
    if (criterio === null) return opcoes.querySelector("input")?.focus();
    if (criterio === "" && !esperado.value.trim()) return esperado.focus();
    enviando = true;
    const certo = await registrar({ texto: texto.value.trim(), criterio, esperado: criterio === "" ? esperado.value.trim() : "" }, corrigir);
    enviando = false;
    if (certo) dialogo.close();
  };

  trocar(
    dialogo,
    h(
      "form",
      { method: "dialog", onsubmit: (e: Event) => (e.preventDefault(), void enviar(true)) },
      h("h2", null, t("O QA rejeitou")),
      h("p", { class: "suave-texto" }, t("O critério volta a reprovar e a task volta para o QA. Registre um reject por problema: a correção leva todos de uma vez.")),
      h("label", { class: "campo" }, h("span", null, t("O que o QA encontrou")), texto),
      h("div", { class: "campo" }, h("span", null, t("Qual critério falhou")), opcoes),
      campoEsperado,
      h(
        "div",
        { class: "botoes", style: "justify-content:flex-end" },
        h("button", { type: "button", class: "botao fantasma", onclick: () => dialogo.close() }, t("Cancelar")),
        h("button", { type: "button", class: "botao secundario", onclick: () => void enviar(false) }, t("Só registrar")),
        h("button", { type: "submit", class: "botao primario" }, t("Registrar e corrigir")),
      ),
    ),
  );
  dialogo.showModal();
  texto.focus();
}

/** Embaixo do critério, os rejects que ele já teve. Na rodada do próprio reject, o relato é a evidência. */
export function rejectsDoCriterio(task: Task, rodada: RodadaQa, r: ResultadoCriterio): HTMLElement[] {
  return (task.rejects ?? [])
    .filter((j) => j.criterio === r.id && j.rodada <= rodada.rodada && !r.evidencia.includes(j.texto))
    .map((j) => h("div", { class: "pequeno-texto", style: "margin-top:4px" }, h("strong", null, j.id), ` ${j.texto}`));
}
