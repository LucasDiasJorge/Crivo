/**
 * "Reiniciar…": recomeçar uma etapa, ou a task inteira, sem perder o que é seu. O diálogo
 * diz o que sai e o que fica, e o reinício se desfaz enquanto nada acontecer depois dele
 * (reinicio.rs; o "Desfazer" fica em componentes/situacao-task.ts).
 *
 * Serve ao PC e ao celular: quem chama diz o que "reiniciar" faz.
 */

import { h } from "../dom.js";
import { t } from "../i18n.js";
import { etapasDa, indiceEtapa } from "../nomes.js";
import type { Etapa, VisaoTask } from "../tipos.js";
import { caixa } from "./campos.js";
import { abrirFormulario } from "./dialogo.js";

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

/** Pergunta e reinicia. `reiniciar` diz se deu certo: num erro, o diálogo continua aberto. */
export function abrirReiniciar(v: VisaoTask, reiniciar: (pedido: PedidoDeReinicio) => Promise<boolean>): void {
  const etapas = reiniciaveis(v);
  let etapa = etapas[0].id;

  const marcar = (texto: string, detalhe: string) => caixa([texto, h("div", { class: "pequeno-texto" }, detalhe)], false, () => {});
  const marcada = (linha: HTMLElement) => !linha.hidden && linha.querySelector("input")!.checked;
  const inicial = v.codigo_inicial;
  const nomes = inicial ? inicial.arquivos.join(", ") + (inicial.total > inicial.arquivos.length ? "…" : "") : "";
  const codigo = marcar(
    t("Voltar o código ao que era antes do Desenvolvedor"),
    t("{n} arquivo(s): {nomes}. O que você mudou neles depois também sai.", { n: inicial?.total ?? 0, nomes }),
  );
  const spec = marcar(t("Apagar a spec também"), t("Ela volta ao modelo em branco, sem os critérios, as respostas e os rejects."));

  const porEmDia = () => {
    codigo.hidden = !inicial || indiceEtapa(etapa) > indiceEtapa("implementar");
    spec.hidden = etapa !== "especificar";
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

  abrirFormulario({
    titulo: t("Reiniciar"),
    texto: t("A task volta para a etapa escolhida, e sai o que ela e as seguintes fizeram. Ficam as tags, as notas, o histórico e o custo. Dá para desfazer enquanto a task não andar."),
    corpo: [opcoes, codigo, spec],
    enviar: t("Reiniciar"),
    aoEnviar: () => reiniciar({ etapa, comCodigo: marcada(codigo), specDoZero: marcada(spec) }),
  });
  opcoes.querySelector("input")?.focus();
}
