/**
 * "Reiniciar…": recomeçar uma etapa, ou a task inteira, sem perder o que é seu. O diálogo
 * diz o que sai e o que fica, e o reinício se desfaz enquanto nada acontecer depois dele
 * (reinicio.rs; o "Desfazer" fica em componentes/situacao-task.ts).
 *
 * Serve ao PC (acoes.ts) e ao celular: quem chama diz o que "reiniciar" faz.
 */

import { h, porId, trocar } from "../dom.js";
import { t } from "../i18n.js";
import type { Etapa, VisaoTask } from "../tipos.js";
import { etapasDa, indiceEtapa } from "../tipos.js";

export interface PedidoDeReinicio {
  etapa: Etapa;
  comCodigo: boolean;
  specDoZero: boolean;
}

/** O que sai quando a task recomeça em cada etapa. */
const SAI: Partial<Record<Etapa, string>> = {
  especificar: t("Saem o plano, a implementação, as revisões e o QA. A spec fica."),
  planejar: t("Saem o plano, a implementação, as revisões e o QA."),
  implementar: t("Saem o relato da implementação, as revisões e o QA."),
  revisar: t("Saem as revisões e o QA."),
  qa: t("Saem as rodadas do QA e os scripts."),
};

/** As etapas que dá para reiniciar: a atual e as que já passaram, da atual para trás. */
const reiniciaveis = (v: VisaoTask) =>
  etapasDa(v.task)
    .filter((e) => e.id !== "concluida" && indiceEtapa(e.id) <= indiceEtapa(v.task.etapa))
    .reverse();

/** O PC já sabe reiniciar? (Pode ser outro PC, ou o do celular, com um Crivo anterior.) */
export const podeReiniciar = (v: VisaoTask): boolean => v.comandos_qa !== undefined;

/** Pergunta e reinicia. `reiniciar` diz se deu certo: num erro, o diálogo continua aberto. */
export function abrirReiniciar(v: VisaoTask, reiniciar: (pedido: PedidoDeReinicio) => Promise<boolean>): void {
  const dialogo = porId<HTMLDialogElement>("dialogo");
  const etapas = reiniciaveis(v);
  let etapa = etapas[0].id;

  const caixa = (texto: string, detalhe: string) => {
    const entrada = h("input", { type: "checkbox" });
    return { entrada, linha: h("label", { class: "opcao" }, entrada, h("span", null, texto, h("div", { class: "pequeno-texto" }, detalhe))) };
  };
  const inicial = v.codigo_inicial;
  const nomes = inicial ? inicial.arquivos.join(", ") + (inicial.total > inicial.arquivos.length ? "…" : "") : "";
  const codigo = caixa(
    t("Voltar o código ao que era antes do Desenvolvedor"),
    t("{n} arquivo(s): {nomes}. O que você mudou neles depois também sai.", { n: inicial?.total ?? 0, nomes }),
  );
  const spec = caixa(t("Apagar a spec também"), t("Ela volta ao modelo em branco, sem os critérios, as respostas e os rejects."));

  const porEmDia = () => {
    codigo.linha.hidden = !inicial || indiceEtapa(etapa) > indiceEtapa("implementar");
    spec.linha.hidden = etapa !== "especificar";
  };
  const opcoes = h(
    "div",
    { class: "lista-opcoes", style: "max-height:none", role: "radiogroup", "aria-label": t("De onde recomeçar") },
    etapas.map((e) =>
      h(
        "label",
        { class: "opcao" },
        h("input", { type: "radio", name: "etapa", checked: e.id === etapa, onchange: () => ((etapa = e.id), porEmDia()) }),
        h("span", null, h("strong", null, e.id === "especificar" ? t("A task inteira") : e.nome), h("div", { class: "pequeno-texto" }, SAI[e.id])),
      ),
    ),
  );
  porEmDia();

  let enviando = false;
  const enviar = async () => {
    if (enviando) return;
    enviando = true;
    const certo = await reiniciar({ etapa, comCodigo: !codigo.linha.hidden && codigo.entrada.checked, specDoZero: !spec.linha.hidden && spec.entrada.checked });
    enviando = false;
    if (certo) dialogo.close();
  };

  trocar(
    dialogo,
    h(
      "form",
      { method: "dialog", onsubmit: (e: Event) => (e.preventDefault(), void enviar()) },
      h("h2", null, t("Reiniciar")),
      h("p", { class: "suave-texto" }, t("A task volta para a etapa escolhida, e sai o que ela e as seguintes fizeram. Ficam as tags, as notas, o histórico e o custo. Dá para desfazer enquanto a task não andar.")),
      opcoes,
      codigo.linha,
      spec.linha,
      h(
        "div",
        { class: "botoes", style: "justify-content:flex-end" },
        h("button", { type: "button", class: "botao secundario", onclick: () => dialogo.close() }, t("Cancelar")),
        h("button", { type: "submit", class: "botao primario" }, t("Reiniciar")),
      ),
    ),
  );
  dialogo.showModal();
  opcoes.querySelector("input")?.focus();
}
