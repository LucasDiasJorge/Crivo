/**
 * A tela de uma task: cabeçalho, barra de etapas, o painel da etapa atual e a
 * barra de baixo (voltar · gate · avançar).
 *
 * Cada etapa tem o seu arquivo em `src/etapas/`. Esta tela só escolhe qual
 * desenhar (o `switch` abaixo). Para criar uma etapa nova: um arquivo lá e um
 * `case` aqui (e a etapa no enum `Etapa` do Rust).
 */

import { api } from "../api.js";
import { abrirTask, avancar, clicarEtapa, definirTags, desfazerReinicio, esquecerInterrompida, executarAcao, liberarTeto, seguirSozinho, desativarNota, intervir, novaPendencia, reiniciar, resolverPendencia, responderPerguntas, rotuloAvancar, rotuloVoltar, voltar, voltarPara } from "../acoes.js";
import { codigoDaTask } from "../componentes/branch-task.js";
import { barraEtapas } from "../componentes/etapas.js";
import { faixaPendencias } from "../componentes/pendencias.js";
import { cartaoPerguntas } from "../componentes/perguntas.js";
import { barraProjetos } from "../componentes/projetos-task.js";
import { cartaoRaciocinio } from "../componentes/raciocinio.js";
import { tagsDaTask } from "../componentes/tags.js";
import { podeReiniciar } from "../componentes/reiniciar.js";
import { situacaoDaTask } from "../componentes/situacao-task.js";
import { custo, custoDaTask, dicaDoCusto, h, tokens } from "../dom.js";
import { definir, estado, pastaAtual } from "../estado.js";
import { desenharConcluida } from "../etapas/concluida.js";
import { desenharEspecificar } from "../etapas/especificar.js";
import { desenharImplementar } from "../etapas/implementar.js";
import { desenharPlanejar } from "../etapas/planejar.js";
import { desenharQa } from "../etapas/qa.js";
import { desenharRevisar } from "../etapas/revisar.js";
import type { ItemTask, VisaoTask } from "../tipos.js";
import { custoIncompleto, nomeEtapa } from "../tipos.js";
import { t } from "../i18n.js";

export function desenharTask(): HTMLElement {
  const v = estado.visao;
  if (!v) return h("div");
  // Uma etapa que já passou, aberta para ver (clique na barra de etapas).
  const vista = estado.etapaVista && estado.etapaVista.task.id === v.task.id ? estado.etapaVista : null;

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
        codigoDaTask(v),
        v.task.origem
          ? h(
              "span",
              { class: "selo destaque", title: v.task.origem.url },
              `${v.task.origem.origem === "jira" ? t("Jira") : "GitHub"} ${v.task.origem.chave}${estadoNaEntrada(v.task.origem.chave)}`,
            )
          : null,
        h(
          "span",
          { title: dicaDoCusto(custoIncompleto(v.task)) },
          t("{custo} · {tokens} · {length} execução(ões)", { custo: custoDaTask(v.custo_usd, custoIncompleto(v.task)), tokens: tokens(v.tokens), length: v.task.execucoes.length }),
          v.teto_usd ? t(" · teto {teto}", { teto: custo(v.teto_usd) }) : null,
        ),
        tagsDaTask(v.task.tags, tasksDaqui(), definirTags),
      ),
    ),
    barraEtapas(v.task, {
      vista: vista?.task.etapa ?? null,
      // Rodando algo: a barra só mostra (nada de trocar de etapa no meio).
      aoClicar: estado.executando ? undefined : (etapa) => void clicarEtapa(etapa),
    }),
    barraProjetos(v),
    situacaoDaTask(v, { liberarTeto: () => void liberarTeto(), continuar: (acao) => void executarAcao(acao), esquecer: () => void esquecerInterrompida(), desfazerReinicio: () => void desfazerReinicio(), abrir: (id) => void abrirTask(id) }, estado.executando !== null),
    faixaPendencias(v, { intervir, novaPendencia, resolver: resolverPendencia, tirarNota: desativarNota }, estado.executando !== null),
    cartaoPerguntas(v, { responder: (r, continuar) => void responderPerguntas(r, continuar), nomeDoAgente: (papel) => estado.equipe.find((f) => f.papel === papel)?.nome ?? papel }, estado.executando !== null),
    cartaoRaciocinio((vista ?? v).task),
    vista
      ? // Só leitura: o <fieldset disabled> desliga todos os botões e campos de dentro.
        h("fieldset", { class: "somente-leitura", disabled: true }, painelDaEtapa(vista))
      : painelDaEtapa(v),
    vista ? rodapeDaEtapaVista(v, vista) : rodape(v),
  );
}

/** As tasks do projeto aberto e, num workspace, as dos projetos dele: daí saem as tags sugeridas. */
function tasksDaqui(): ItemTask[] {
  return [...(estado.projeto?.tasks ?? []), ...(estado.projeto?.workspace?.projetos ?? []).flatMap((p) => p.tasks)];
}

/** O que muda na tela quando o código muda. Existem sempre na etapa deles, às vezes escondidos. */
const DEPENDEM_DO_CODIGO = ["#cartao-gate", "#cartao-verificacao", "#cartao-mudancas", "#aviso-evidencias", "#botoes-evidencias", ".rodape-etapa"];

/** Você mudou o código em outro programa: na volta para a janela, o gate já mostra o que mudou. */
export function iniciarGateEmDia(): void {
  // A espera deixa terminar o clique que trouxe a janela para a frente.
  window.addEventListener("focus", () => setTimeout(() => void porGateEmDia(), 300));
}

async function porGateEmDia(): Promise<void> {
  const v = estado.visao;
  const naMesma = () => estado.tela === "task" && estado.visao === v && !estado.etapaVista && !estado.executando;
  if (!v || !naMesma() || !["implementar", "revisar", "qa"].includes(v.task.etapa)) return;
  const nova = await api.abrirTask(pastaAtual(), v.task.id).catch(() => null);
  if (!nova || !naMesma()) return;
  if (JSON.stringify(nova.gate) === JSON.stringify(v.gate) && JSON.stringify(nova.mudancas) === JSON.stringify(v.mudancas) && nova.diff_estatistica === v.diff_estatistica) return;
  // Troca só os pedaços que dependem disso: o que você estiver escrevendo continua lá.
  definir({ visao: nova }, false);
  const tela = desenharTask();
  for (const pedaco of DEPENDEM_DO_CODIGO) {
    const novo = tela.querySelector(pedaco);
    if (novo) document.querySelector(pedaco)?.replaceWith(novo);
  }
}

/** A barra de baixo enquanto uma etapa passada está aberta para ver. */
function rodapeDaEtapaVista(v: VisaoTask, vista: VisaoTask): HTMLElement {
  const etapa = vista.task.etapa;
  return h(
    "footer",
    { class: "rodape-etapa vendo" },
    h("button", { class: "botao fantasma", onclick: () => definir({ etapaVista: null }) }, t("← Voltar para a etapa atual ({etapa})", { etapa: nomeEtapa(v.task.etapa) })),
    h(
      "div",
      { class: "direita" },
      h("span", { class: "pequeno-texto" }, t("Vendo {etapa}, só para ler.", { etapa: nomeEtapa(etapa) })),
      h("button", { class: "botao secundario", disabled: estado.executando !== null, onclick: () => void voltarPara(etapa) }, t("Trazer a task de volta para {etapa}", { etapa: nomeEtapa(etapa) })),
    ),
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
    h(
      "div",
      { class: "esquerda" },
      voltarRotulo ? h("button", { class: "botao fantasma", disabled: ocupado, onclick: voltar }, `← ${voltarRotulo}`) : null,
      podeReiniciar(v) ? h("button", { class: "botao fantasma", disabled: ocupado, title: t("Recomeçar uma etapa ou a task inteira"), onclick: reiniciar }, t("Reiniciar…")) : null,
    ),
    h(
      "div",
      { class: "direita" },
      avancarRotulo
        ? [
            // Um passo por clique continua sendo o normal: o piloto só roda se você pedir.
            v.checagens
              ? h(
                  "button",
                  { class: "botao fantasma", disabled: ocupado, title: t("Faz os próximos passos enquanto os gates passam, e para no que precisa de você"), onclick: () => void seguirSozinho() },
                  t("Seguir sozinho…"),
                )
              : null,
            h(
              "span",
              { class: "pequeno-texto" },
              v.gate.passou
                ? t("Gate liberado.")
                : t("Gate com {pendentes} pendência{v}.", { pendentes, v: pendentes === 1 ? "" : "s" }),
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
                : t("{avancarRotulo} mesmo assim…", { avancarRotulo }),
            ),
          ]
        : h(
            "span",
            { class: "pequeno-texto" },
            t("Task concluída. O commit e o PR são seus."),
          ),
    ),
  );
}

/** O status atual do item de origem, se a Entrada o tiver (ex.: " · Em andamento"). */
function estadoNaEntrada(chave: string): string {
  const item = estado.entrada?.itens.find((i) => i.chave === chave);
  return item ? ` · ${item.estado}${item.mudou ? " (mudou)" : ""}` : "";
}
