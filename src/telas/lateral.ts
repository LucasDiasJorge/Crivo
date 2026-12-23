/**
 * A barra lateral, enxuta de propósito: o projeto (que também troca de
 * projeto), dois destinos (Visão geral e Ajustes do projeto), as tasks em
 * andamento e, no rodapé, cinco ícones (biblioteca, celular, widgets, aparência e guia).
 *
 * Num workspace, a lista dos projetos dele entra no meio; num projeto que faz
 * parte de um, um link sobe para o workspace.
 *
 * As telas de configuração (Equipe, Constituição, Ambiente, Jira e GitHub,
 * Harness) viraram abas da página "Ajustes do projeto" (veja `abasAjustes`).
 */

import { abrirProjeto, abrirTask, escolherProjeto, irPara, novaTask } from "../acoes.js";
import { abrirAparencia } from "../componentes/aparencia.js";
import { avisoDeVersao, versaoDoApp } from "../componentes/atualizacao.js";
import { abrirCelular } from "../componentes/celular.js";
import { abrirOnboard } from "../componentes/onboard.js";
import { abrirWidgets } from "../componentes/widgets.js";
import { icone, type NomeIcone } from "../componentes/icones.js";
import { type Filho, h } from "../dom.js";
import { definir, estado, noWorkspace, type Tela } from "../estado.js";
import { nomeEtapa } from "../tipos.js";
import { t } from "../i18n.js";

/** As telas que são abas de "Ajustes do projeto", na ordem das abas. */
export const ABAS_AJUSTES: { tela: Tela; rotulo: string }[] = [
  { tela: "equipe", rotulo: t("Equipe") },
  { tela: "constituicao", rotulo: t("Constituição") },
  { tela: "ambiente", rotulo: t("Ambiente e dados") },
  { tela: "integracoes", rotulo: t("Jira e GitHub") },
  { tela: "analises", rotulo: t("Harness e regras") },
];

/** Num workspace não há código: as análises (Harness e regras) são de cada projeto. */
function abasDaqui(): typeof ABAS_AJUSTES {
  return noWorkspace() ? ABAS_AJUSTES.filter((a) => a.tela !== "analises") : ABAS_AJUSTES;
}

const rotuloAjustes = (): string => (noWorkspace() ? t("Ajustes do workspace") : t("Ajustes do projeto"));

/** A tela atual é uma das abas de Ajustes? (O agente é parte de Equipe.) */
function emAjustes(): boolean {
  return estado.tela === "agente" || ABAS_AJUSTES.some((a) => a.tela === estado.tela);
}

/** Mostrar as tasks concluídas? (Só da tela: não precisa ir para o disco.) */
let verConcluidas = false;

export function desenharLateral(): Filho[] {
  const projeto = estado.projeto;
  const rodape = h(
    "div",
    { class: "lateral-icones" },
    botaoIcone("biblioteca", t("Biblioteca de conceitos"), () => irPara("biblioteca"), estado.tela === "biblioteca"),
    botaoIcone("celular", t("Celular"), abrirCelular),
    botaoIcone("widgets", t("Widgets"), abrirWidgets),
    botaoIcone("aparencia", t("Aparência"), abrirAparencia),
    botaoIcone("guia", t("Guia do Crivo"), abrirOnboard),
  );

  if (!projeto) {
    return [h("div", { class: "lateral-grupo" }, item(t("Abrir projeto…"), false, escolherProjeto)), avisoDeVersao, rodape, versaoDoApp];
  }

  const ativas = projeto.tasks.filter((item) => item.etapa !== "concluida");
  const concluidas = projeto.tasks.filter((item) => item.etapa === "concluida");
  const linhaTask = (item: (typeof projeto.tasks)[number]) =>
    h(
      "button",
      { class: `lateral-item ${estado.visao?.task.id === item.id ? "ativo" : ""}`, onclick: () => abrirTask(item.id), title: item.id },
      h("span", { class: "nome" }, item.titulo),
      item.perguntas ? h("span", { class: "conta-perguntas", title: t("{perguntas} pergunta(s) esperando você", { perguntas: item.perguntas }) }, String(item.perguntas)) : null,
      h("span", { class: "etapa-mini" }, nomeEtapa(item.etapa)),
    );

  return [
    // O projeto: um botão só, que leva para a troca de projeto.
    h(
      "button",
      { class: `lateral-projeto ${estado.tela === "inicio" ? "ativo" : ""}`, onclick: () => irPara("inicio"), title: t("{pasta}\nTrocar de projeto", { pasta: projeto.pasta }) },
      h("span", { class: "nome" }, h("strong", null, projeto.nome), projeto.branch ? h("span", { class: "mono" }, projeto.branch) : null),
      icone("trocar", 16),
    ),
    h(
      "nav",
      { class: "lateral-grupo" },
      item(t("Visão geral"), estado.tela === "projeto", () => irPara("projeto")),
      item(rotuloAjustes(), emAjustes(), () => irPara("equipe")),
      (projeto.workspaces ?? []).map((w) =>
        h(
          "button",
          { class: "lateral-item", onclick: () => void abrirProjeto(w.pasta), title: t("Abrir o workspace {nome}", { nome: w.nome }) },
          h("span", { class: "nome" }, w.nome),
          h("span", { class: "etapa-mini" }, t("workspace")),
        ),
      ),
    ),
    projeto.workspace
      ? h(
          "nav",
          { class: "lateral-grupo", "aria-label": t("Projetos do workspace") },
          h("div", { class: "lateral-titulo" }, t("Projetos")),
          projeto.workspace.projetos.map((m) =>
            h(
              "button",
              { class: "lateral-item", disabled: !m.existe, onclick: () => void abrirProjeto(m.pasta), title: m.existe ? m.pasta : t("pasta não encontrada") },
              h("span", { class: "nome" }, m.nome),
              m.branch ? h("span", { class: "etapa-mini" }, m.branch) : null,
            ),
          ),
        )
      : null,
    projeto.preparado
      ? h(
          "div",
          { class: "lateral-grupo lateral-tasks" },
          h(
            "div",
            { class: "lateral-titulo" },
            t("Tasks"),
            h("button", { class: "icone-botao", onclick: novaTask, title: t("Nova task"), "aria-label": t("Nova task") }, icone("mais", 16)),
          ),
          ativas.length ? ativas.map(linhaTask) : h("p", { class: "lateral-vazio" }, t("Nenhuma task em andamento.")),
          concluidas.length
            ? h(
                "button",
                {
                  class: `lateral-concluidas ${verConcluidas ? "aberto" : ""}`,
                  onclick: () => {
                    verConcluidas = !verConcluidas;
                    definir({});
                  },
                },
                icone("seta", 14),
                t("Concluídas ({length})", { length: concluidas.length }),
              )
            : null,
          verConcluidas ? concluidas.map(linhaTask) : null,
        )
      : null,
    avisoDeVersao,
    rodape,
    versaoDoApp,
  ];
}

function item(rotulo: string, ativo: boolean, aoClicar: () => void): HTMLElement {
  return h("button", { class: `lateral-item ${ativo ? "ativo" : ""}`, onclick: aoClicar }, h("span", { class: "nome" }, rotulo));
}

function botaoIcone(nome: NomeIcone, rotulo: string, aoClicar: () => void, ativo = false): HTMLElement {
  return h("button", { class: `icone-botao ${ativo ? "ativo" : ""}`, onclick: aoClicar, title: rotulo, "aria-label": rotulo }, icone(nome));
}

/** As abas no topo das telas de Ajustes do projeto (main.ts as coloca). */
export function abasAjustes(): HTMLElement {
  const atual = estado.tela === "agente" ? "equipe" : estado.tela;
  return h(
    "nav",
    { class: "abas-ajustes", "aria-label": rotuloAjustes() },
    abasDaqui().map((a) =>
      h("button", { class: `aba ${a.tela === atual ? "ativa" : ""}`, onclick: () => irPara(a.tela as Exclude<Tela, "task" | "agente">) }, a.rotulo),
    ),
  );
}
