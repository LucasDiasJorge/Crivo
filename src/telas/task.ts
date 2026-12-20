/**
 * A tela de uma task: cabeçalho, barra de etapas, o painel da etapa atual e a
 * barra de baixo (voltar · gate · avançar).
 *
 * Cada etapa tem o seu arquivo em `src/etapas/`. Esta tela só escolhe qual
 * desenhar (o `switch` abaixo). Para criar uma etapa nova: um arquivo lá e um
 * `case` aqui (e a etapa no enum `Etapa` do Rust).
 */

import { avancar, desativarNota, intervir, novaPendencia, resolverPendencia, rotuloAvancar, rotuloVoltar, voltar } from "../acoes.js";
import { barraEtapas } from "../componentes/etapas.js";
import { faixaPendencias } from "../componentes/pendencias.js";
import { barraProjetos } from "../componentes/projetos-task.js";
import { custo, h, tokens } from "../dom.js";
import { estado } from "../estado.js";
import { desenharConcluida } from "../etapas/concluida.js";
import { desenharEspecificar } from "../etapas/especificar.js";
import { desenharImplementar } from "../etapas/implementar.js";
import { desenharPlanejar } from "../etapas/planejar.js";
import { desenharQa } from "../etapas/qa.js";
import { desenharRevisar } from "../etapas/revisar.js";
import type { VisaoTask } from "../tipos.js";

export function desenharTask(): HTMLElement {
  const v = estado.visao;
  if (!v) return h("div");

  return h(
    "div",
    { class: "pagina" },
    h(
      "header",
      { class: "cabecalho", style: "margin-bottom:0" },
      h("span", { class: "rotulo" }, estado.projeto?.nome ?? ""),
      h("h1", null, v.task.titulo),
      h(
        "div",
        { class: "meta" },
        h("span", { class: "mono" }, v.task.id),
        v.branch ? h("span", null, `branch ${v.branch}`) : null,
        v.task.origem
          ? h(
              "span",
              { class: "selo destaque", title: v.task.origem.url },
              `${v.task.origem.origem === "jira" ? "Jira" : "GitHub"} ${v.task.origem.chave}${estadoNaEntrada(v.task.origem.chave)}`,
            )
          : null,
        h(
          "span",
          null,
          `${custo(v.custo_usd)} · ${tokens(v.tokens)} · ${v.task.execucoes.length} execução(ões)`,
        ),
      ),
    ),
    barraEtapas(v.task.etapa),
    barraProjetos(v),
    faixaPendencias(v, { intervir, novaPendencia, resolver: resolverPendencia, tirarNota: desativarNota }, estado.executando !== null),
    painelDaEtapa(v),
    rodape(v),
  );
}

function painelDaEtapa(v: VisaoTask): HTMLElement {
  switch (v.task.etapa) {
    case "especificar":
      return desenharEspecificar(v);
    case "planejar":
      return desenharPlanejar(v);
    case "implementar":
      return desenharImplementar(v);
    case "revisar":
      return desenharRevisar(v);
    case "qa":
      return desenharQa(v);
    case "concluida":
      return desenharConcluida(v);
  }
}

function rodape(v: VisaoTask): HTMLElement {
  const ocupado = estado.executando !== null;
  const pendentes = v.gate.checagens.filter(
    (c) => !c.ok && c.nivel === "bloqueia",
  ).length;
  const voltarRotulo = rotuloVoltar(v);
  const avancarRotulo = rotuloAvancar(v);

  return h(
    "footer",
    { class: "rodape-etapa" },
    voltarRotulo
      ? h(
          "button",
          { class: "botao fantasma", disabled: ocupado, onclick: voltar },
          `← ${voltarRotulo}`,
        )
      : h("span"),
    h(
      "div",
      { class: "direita" },
      avancarRotulo
        ? [
            h(
              "span",
              { class: "pequeno-texto" },
              v.gate.passou
                ? "Gate liberado."
                : `Gate com ${pendentes} pendência${pendentes === 1 ? "" : "s"}.`,
            ),
            h(
              "button",
              {
                class: `botao ${v.gate.passou ? "primario" : "secundario"}`,
                disabled: ocupado,
                onclick: avancar,
              },
              v.gate.passou
                ? `${avancarRotulo} →`
                : `${avancarRotulo} mesmo assim…`,
            ),
          ]
        : h(
            "span",
            { class: "pequeno-texto" },
            "Task concluída. O commit e o PR são seus.",
          ),
    ),
  );
}

/** O status atual do item de origem, se a Entrada o tiver (ex.: " · Em andamento"). */
function estadoNaEntrada(chave: string): string {
  const item = estado.entrada?.itens.find((i) => i.chave === chave);
  return item ? ` · ${item.estado}${item.mudou ? " (mudou)" : ""}` : "";
}
