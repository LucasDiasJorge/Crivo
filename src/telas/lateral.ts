/**
 * A barra lateral, enxuta de propósito: o projeto (que também troca de
 * projeto), a etiqueta das branches principais, dois destinos (Visão geral e Ajustes do projeto), as tasks em
 * andamento e, no rodapé, cinco ícones (biblioteca, celular, widgets, aparência e guia).
 *
 * Num workspace, a lista dos projetos dele entra no meio; num projeto que faz
 * parte de um, um link sobe para o workspace.
 *
 * Minimizada (componentes/recolher-lateral.ts), só os ícones aparecem: por isso
 * todo botão daqui tem `title`, e cada task leva o número dela.
 *
 * As telas de configuração (Equipe, Constituição, Ambiente, Jira e GitHub,
 * Harness) viraram abas da página "Ajustes do projeto" (veja `abasAjustes`).
 */

import { abrirProjeto, abrirTask, escolherProjeto, irPara, novaTask } from "../acoes.js";
import { abrirAparencia } from "../componentes/aparencia.js";
import { avisoDeVersao, versaoDoApp } from "../componentes/atualizacao.js";
import { abrirCelular } from "../componentes/celular.js";
import { abrirOnboard } from "../componentes/onboard.js";
import { etiquetaPrincipais } from "../componentes/principais.js";
import { abrirWidgets } from "../componentes/widgets.js";
import { abrirListaDeWorkspaces } from "../componentes/workspaces.js";
import { icone, type NomeIcone } from "../componentes/icones.js";
import { type Filho, h, trocar } from "../dom.js";
import { definir, estado, noWorkspace, type Tela } from "../estado.js";
import { nomeEtapa, type ItemTask, type ResumoProjeto } from "../tipos.js";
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

/** As duas partes da barra: o corpo rola; o pé fica sempre à vista. */
const corpo = h("div", { class: "lateral-corpo" });
const pe = h("div", { class: "lateral-pe" });

/** Redesenha a barra. As duas partes são sempre as mesmas, para a rolagem não voltar ao topo. */
export function desenharLateral(raiz: HTMLElement): void {
  if (!corpo.isConnected) trocar(raiz, corpo, pe);
  trocar(corpo, estado.projeto ? doProjeto(estado.projeto) : semProjeto());
  trocar(pe, avisoDeVersao, ferramentas());
}

function semProjeto(): Filho {
  return h(
    "nav",
    { class: "lateral-grupo" },
    item("inicio", t("Início"), estado.tela === "inicio", () => irPara("inicio")),
    item("pasta", t("Abrir projeto…"), false, escolherProjeto),
    item("camadas", t("Abrir workspace…"), false, abrirListaDeWorkspaces),
  );
}

function doProjeto(projeto: ResumoProjeto): Filho[] {
  const ativas = projeto.tasks.filter((task) => task.etapa !== "concluida");
  const concluidas = projeto.tasks.filter((task) => task.etapa === "concluida");

  return [
    // O projeto: um botão só, que leva para a troca de projeto.
    h(
      "button",
      { class: `lateral-projeto ${estado.tela === "inicio" ? "ativo" : ""}`, onclick: () => irPara("inicio"), title: `${projeto.nome}\n${t("{pasta}\nTrocar de projeto", { pasta: projeto.pasta })}` },
      icone(projeto.workspace ? "camadas" : "pasta", 16),
      h("span", { class: "duas-linhas" }, h("strong", null, projeto.nome), projeto.branch ? h("span", { class: "mono" }, projeto.branch) : null),
      icone("trocar", 16),
    ),
    etiquetaPrincipais,
    h(
      "nav",
      { class: "lateral-grupo" },
      item("visao", t("Visão geral"), estado.tela === "projeto", () => irPara("projeto")),
      item("ajustes", rotuloAjustes(), emAjustes(), () => irPara("equipe")),
      (projeto.workspaces ?? []).map((w) =>
        h(
          "button",
          { class: "lateral-item", onclick: () => void abrirProjeto(w.pasta), title: t("Abrir o workspace {nome}", { nome: w.nome }) },
          icone("camadas", 16),
          h("span", { class: "nome" }, w.nome),
          h("span", { class: "etapa-mini" }, t("workspace")),
        ),
      ),
    ),
    projeto.workspace
      ? h(
          "nav",
          { class: "lateral-grupo", "aria-label": t("Projetos do workspace") },
          h("div", { class: "lateral-titulo" }, h("span", null, t("Projetos"))),
          projeto.workspace.projetos.map((m) =>
            h(
              "button",
              { class: "lateral-item", disabled: !m.existe, onclick: () => void abrirProjeto(m.pasta), title: m.existe ? `${m.nome}\n${m.pasta}` : t("pasta não encontrada") },
              icone("pasta", 16),
              h("span", { class: "nome" }, m.nome),
              m.branch ? h("span", { class: "etapa-mini" }, m.branch) : null,
            ),
          ),
        )
      : null,
    projeto.preparado
      ? h(
          "div",
          { class: "lateral-grupo" },
          h(
            "div",
            { class: "lateral-titulo" },
            h("span", null, t("Tasks")),
            h("button", { class: "icone-botao", onclick: novaTask, title: t("Nova task"), "aria-label": t("Nova task") }, icone("mais", 16)),
          ),
          ativas.length ? ativas.map(linhaTask) : h("p", { class: "lateral-vazio" }, t("Nenhuma task em andamento.")),
          concluidas.length
            ? h(
                "button",
                {
                  class: `lateral-concluidas ${verConcluidas ? "aberto" : ""}`,
                  title: t("Concluídas ({length})", { length: concluidas.length }),
                  "aria-expanded": String(verConcluidas),
                  onclick: () => {
                    verConcluidas = !verConcluidas;
                    definir({});
                  },
                },
                icone("seta", 14),
                h("span", null, t("Concluídas ({length})", { length: concluidas.length })),
              )
            : null,
          verConcluidas ? concluidas.map(linhaTask) : null,
        )
      : null,
  ];
}

/** Uma task: o título com a largura toda e, embaixo, a etapa (a concluída já está no grupo dela). */
function linhaTask(task: ItemTask): HTMLElement {
  return h(
    "button",
    { class: `lateral-item ${estado.visao?.task.id === task.id ? "ativo" : ""}`, onclick: () => abrirTask(task.id), title: `${task.titulo}\n${task.id}` },
    // O id começa por três números ("012-login"): é o que cabe com a barra minimizada.
    h("span", { class: "numero-mini", "aria-hidden": "true" }, String(Number(task.id.slice(0, 3)))),
    h("span", { class: "duas-linhas" }, h("span", { class: "nome" }, task.titulo), task.etapa === "concluida" ? null : h("span", { class: "etapa-mini" }, nomeEtapa(task.etapa))),
    task.perguntas ? h("span", { class: "conta-perguntas", title: t("{perguntas} pergunta(s) esperando você", { perguntas: task.perguntas }) }, String(task.perguntas)) : null,
  );
}

/**
 * O que vale para o app todo, no pé. Sem projeto há espaço: cada um leva o nome.
 * Com projeto, viram uma linha de ícones, e a altura fica para as tasks.
 */
function ferramentas(): HTMLElement {
  const lista: [NomeIcone, string, () => void, boolean][] = [
    ["biblioteca", t("Biblioteca de conceitos"), () => irPara("biblioteca"), estado.tela === "biblioteca"],
    ["celular", t("Celular"), abrirCelular, false],
    ["widgets", t("Widgets"), abrirWidgets, false],
    ["aparencia", t("Aparência"), abrirAparencia, false],
    ["guia", t("Guia do Crivo"), abrirOnboard, false],
  ];
  if (estado.projeto) {
    return h("div", { class: "lateral-icones" }, lista.map(([nome, rotulo, abrir, ativo]) => botaoIcone(nome, rotulo, abrir, ativo)), versaoDoApp);
  }
  const itens = lista.map(([nome, rotulo, abrir, ativo]) => item(nome, rotulo, ativo, abrir));
  const ultimo = itens.pop();
  // A versão fica no mesmo canto nos dois jeitos: embaixo, à direita.
  return h("div", { class: "lateral-grupo" }, itens, h("div", { class: "lateral-icones" }, ultimo, versaoDoApp));
}

function item(nome: NomeIcone, rotulo: string, ativo: boolean, aoClicar: () => void): HTMLElement {
  return h("button", { class: `lateral-item ${ativo ? "ativo" : ""}`, onclick: aoClicar, title: rotulo }, icone(nome, 16), h("span", { class: "nome" }, rotulo));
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
