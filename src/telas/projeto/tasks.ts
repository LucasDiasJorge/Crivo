/** As tasks na Visão geral: a lista (com as que moram em outro lugar) e os números sobre ela. */

import { abrirProjeto } from "../../acoes/projeto.js";
import { abrirTask, apagarTask } from "../../acoes/task.js";
import { icone } from "../../componentes/icones.js";
import { filtroDeTags } from "../../componentes/tags.js";
import { custoDaTask, dataCurta, dicaDoCusto, h } from "../../dom.js";
import { definir, estado } from "../../estado.js";
import { t } from "../../i18n.js";
import { etapasDa, nomeEtapa } from "../../nomes.js";
import type { Etapa, ItemTask, ResumoProjeto } from "../../tipos.js";

/** Uma task na lista: as daqui e as de outros lugares que têm a ver com este projeto. */
export interface TaskNaLista extends ItemTask {
  /** Onde ela mora, se não for aqui. */
  de?: { nome: string; pasta: string; dica: string };
}

/**
 * Tudo em uma lista só: as tasks daqui, as de cada projeto do workspace e as de
 * outros projetos que também mexem neste (task com vários projetos).
 */
export function juntarTasks(p: ResumoProjeto): TaskNaLista[] {
  const dosProjetos = (p.workspace?.projetos ?? []).flatMap((m) =>
    m.tasks.map((i): TaskNaLista => ({ ...i, de: { nome: m.nome, pasta: m.pasta, dica: t("Mora só neste projeto do workspace.") } })),
  );
  const deFora = p.tasks_de_outros.map((i): TaskNaLista => ({
    ...i,
    de: {
      nome: `${i.projeto_nome}${i.papel ? t(" · aqui: {papel}", { papel: i.papel }) : ""}`,
      pasta: i.projeto_pasta,
      dica: t("Mora em outro projeto, ou em um workspace, e também mexe neste. A spec, o plano e os contratos dela estão lá."),
    },
  }));
  return [...p.tasks, ...dosProjetos, ...deFora];
}

/** O resumo no topo, sobre as mesmas tasks da lista. */
export function numeros(p: ResumoProjeto, tasks: TaskNaLista[]): HTMLElement {
  const concluidas = tasks.filter((i) => i.etapa === "concluida").length;
  const perguntas = tasks.reduce((soma, i) => soma + i.perguntas, 0);
  const um = (valor: string | number, rotulo: string, classe = "", title: string | null = null) => h("div", { class: classe, title }, h("dt", null, rotulo), h("dd", null, valor));
  const incompleto = tasks.some((i) => i.custo_incompleto);
  return h(
    "dl",
    { class: "visao-numeros" },
    um(tasks.length - concluidas, t("Em andamento")),
    um(perguntas, t("Perguntas para você"), perguntas ? "atencao" : ""),
    um(concluidas, t("Concluídas")),
    um(p.decisoes, t("Decisões na memória")),
    um(
      custoDaTask(tasks.reduce((soma, i) => soma + i.custo_usd, 0), incompleto),
      t("Custo somado das tasks"),
      "",
      incompleto ? t("A soma de todas as tasks da lista. O Copilot não informa quanto custou, então falta a parte dele.") : t("A soma de todas as tasks da lista. O de cada uma está na linha dela."),
    ),
  );
}

/** Mostrar as tasks concluídas? (Só da tela: não precisa ir para o disco.) */
let verConcluidas = false;

export function secaoTasks(pasta: string, todas: TaskNaLista[]): HTMLElement {
  const { fileira, tasks } = filtroDeTags(pasta, todas, () => definir({}));
  const ativas = tasks.filter((i) => i.etapa !== "concluida");
  const concluidas = tasks.filter((i) => i.etapa === "concluida");
  const alternar = () => {
    verConcluidas = !verConcluidas;
    definir({});
  };
  return h(
    "section",
    { class: "secao" },
    h("div", { class: "secao-topo" }, h("h2", null, t("Tasks"))),
    fileira,
    ativas.length
      ? h("ul", { class: "linhas" }, ativas.map(linhaTask))
      : h("p", { class: "secao-vazia" }, tasks.length ? t("Nenhuma task em andamento.") : t("Nenhuma task. Comece por uma pequena e real.")),
    concluidas.length
      ? h(
          "button",
          { class: `lateral-concluidas ${verConcluidas ? "aberto" : ""}`, "aria-expanded": String(verConcluidas), onclick: alternar },
          icone("seta", 14),
          t("Concluídas ({length})", { length: concluidas.length }),
        )
      : null,
    verConcluidas && concluidas.length ? h("ul", { class: "linhas" }, concluidas.map(linhaTask)) : null,
  );
}

function linhaTask(i: TaskNaLista): HTMLElement {
  const abrir = async () => {
    if (i.de) await abrirProjeto(i.de.pasta);
    await abrirTask(i.id);
  };
  return h(
    "li",
    { class: "com-acao" },
    h(
      "button",
      { class: "linha linha-task", title: i.id, onclick: () => void abrir() },
      h(
        "span",
        { class: "principal" },
        h("span", { class: "titulo" }, i.titulo, i.tags.map((tag) => h("span", { class: "selo" }, tag))),
        h(
          "span",
          { class: "detalhe" },
          i.de ? h("span", { title: i.de.dica }, i.de.nome) : null,
          i.de && i.criada_em ? " · " : null,
          i.criada_em ? t("criada {v}", { v: dataCurta(i.criada_em) }) : null,
        ),
      ),
      i.perguntas ? h("span", { class: "selo aviso" }, t("{perguntas} pergunta(s)", { perguntas: i.perguntas })) : null,
      andamento(i),
      i.custo_usd === undefined ? h("span", { class: "valor" }) : h("span", { class: "valor", title: dicaDoCusto(i.custo_incompleto) }, custoDaTask(i.custo_usd, i.custo_incompleto)),
    ),
    // A que mora em outro lugar se exclui lá.
    i.de
      ? null
      : h(
          "button",
          {
            class: "icone-botao excluir",
            title: estado.executando ? t("Espere a execução terminar para excluir") : t("Excluir a task"),
            "aria-label": t("Excluir a task {titulo}", { titulo: i.titulo }),
            disabled: estado.executando !== null,
            onclick: () => void apagarTask(i),
          },
          icone("lixeira", 16),
        ),
  );
}

/** A etapa em palavras e em traços: um por etapa de trabalho, com a atual em destaque. */
function andamento({ etapa, pequena }: { etapa: Etapa; pequena: boolean }): HTMLElement {
  const etapas = etapasDa({ pequena });
  const atual = etapas.findIndex((e) => e.id === etapa);
  const trabalho = etapas.filter((e) => e.id !== "concluida");
  return h(
    "span",
    { class: `andamento ${etapa === "concluida" ? "concluida" : ""}` },
    h("span", { class: "nome-etapa" }, nomeEtapa(etapa)),
    h("span", { class: "tracos", "aria-hidden": "true" }, trabalho.map((_, n) => h("i", { class: n < atual ? "feita" : n === atual ? "atual" : "" }))),
  );
}
