/**
 * A barra lateral, enxuta de propósito: o projeto (que também troca de
 * projeto), dois destinos (Visão geral e Ajustes do projeto), as tasks em
 * andamento e, no rodapé, três ícones (biblioteca, celular, aparência).
 *
 * As telas de configuração (Equipe, Constituição, Ambiente, Jira e GitHub,
 * Harness) viraram abas da página "Ajustes do projeto" (veja `abasAjustes`).
 */

import { abrirTask, escolherProjeto, irPara, novaTask } from "../acoes.js";
import { abrirAparencia } from "../componentes/aparencia.js";
import { abrirCelular } from "../componentes/celular.js";
import { icone, type NomeIcone } from "../componentes/icones.js";
import { type Filho, h } from "../dom.js";
import { definir, estado, type Tela } from "../estado.js";
import { nomeEtapa } from "../tipos.js";

/** As telas que são abas de "Ajustes do projeto", na ordem das abas. */
export const ABAS_AJUSTES: { tela: Tela; rotulo: string }[] = [
  { tela: "equipe", rotulo: "Equipe" },
  { tela: "constituicao", rotulo: "Constituição" },
  { tela: "ambiente", rotulo: "Ambiente e dados" },
  { tela: "integracoes", rotulo: "Jira e GitHub" },
  { tela: "analises", rotulo: "Harness e regras" },
];

/** A tela atual é uma das abas de Ajustes? (O funcionário é parte de Equipe.) */
function emAjustes(): boolean {
  return estado.tela === "funcionario" || ABAS_AJUSTES.some((a) => a.tela === estado.tela);
}

/** Mostrar as tasks concluídas? (Só da tela: não precisa ir para o disco.) */
let verConcluidas = false;

export function desenharLateral(): Filho[] {
  const projeto = estado.projeto;
  const rodape = h(
    "div",
    { class: "lateral-icones" },
    botaoIcone("biblioteca", "Biblioteca de conceitos", () => irPara("biblioteca"), estado.tela === "biblioteca"),
    botaoIcone("celular", "Celular", abrirCelular),
    botaoIcone("aparencia", "Aparência", abrirAparencia),
  );

  if (!projeto) {
    return [h("div", { class: "lateral-grupo" }, item("Abrir projeto…", false, escolherProjeto)), rodape];
  }

  const ativas = projeto.tasks.filter((t) => t.etapa !== "concluida");
  const concluidas = projeto.tasks.filter((t) => t.etapa === "concluida");
  const linhaTask = (t: (typeof projeto.tasks)[number]) =>
    h(
      "button",
      { class: `lateral-item ${estado.visao?.task.id === t.id ? "ativo" : ""}`, onclick: () => abrirTask(t.id), title: t.id },
      h("span", { class: "nome" }, t.titulo),
      h("span", { class: "etapa-mini" }, nomeEtapa(t.etapa)),
    );

  return [
    // O projeto: um botão só, que leva para a troca de projeto.
    h(
      "button",
      { class: `lateral-projeto ${estado.tela === "inicio" ? "ativo" : ""}`, onclick: () => irPara("inicio"), title: `${projeto.pasta}\nTrocar de projeto` },
      h("span", { class: "nome" }, h("strong", null, projeto.nome), projeto.branch ? h("span", { class: "mono" }, projeto.branch) : null),
      icone("trocar", 16),
    ),
    h(
      "nav",
      { class: "lateral-grupo" },
      item("Visão geral", estado.tela === "projeto", () => irPara("projeto")),
      item("Ajustes do projeto", emAjustes(), () => irPara("equipe")),
    ),
    projeto.preparado
      ? h(
          "div",
          { class: "lateral-grupo lateral-tasks" },
          h(
            "div",
            { class: "lateral-titulo" },
            "Tasks",
            h("button", { class: "icone-botao", onclick: novaTask, title: "Nova task", "aria-label": "Nova task" }, icone("mais", 16)),
          ),
          ativas.length ? ativas.map(linhaTask) : h("p", { class: "lateral-vazio" }, "Nenhuma task em andamento."),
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
                `Concluídas (${concluidas.length})`,
              )
            : null,
          verConcluidas ? concluidas.map(linhaTask) : null,
        )
      : null,
    rodape,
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
  const atual = estado.tela === "funcionario" ? "equipe" : estado.tela;
  return h(
    "nav",
    { class: "abas-ajustes", "aria-label": "Ajustes do projeto" },
    ABAS_AJUSTES.map((a) =>
      h("button", { class: `aba ${a.tela === atual ? "ativa" : ""}`, onclick: () => irPara(a.tela as Exclude<Tela, "task" | "funcionario">) }, a.rotulo),
    ),
  );
}
