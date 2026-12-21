/**
 * O diálogo "Widgets" (ícone de quadradinhos, no pé da barra lateral): liga e
 * desliga as janelinhas do desktop e escolhe se ficam na frente das outras.
 *
 * Cada widget é uma janela à parte (widgets.rs) que carrega `ui/widget.html`
 * e mostra o projeto aberto aqui (src/widget.ts). A janela principal avisa o
 * Rust do projeto e da task abertos (`iniciarContextoDosWidgets`).
 */

import { aoEventoCom, api } from "../api.js";
import { h, porId, trocar } from "../dom.js";
import { aoMudar, estado } from "../estado.js";
import type { SituacaoWidget, TipoWidget } from "../tipos.js";
import { avisarErro } from "./avisos.js";
import { t } from "../i18n.js";

const WIDGETS: ReadonlyArray<{ tipo: TipoWidget; nome: string; descricao: string }> = [
  { tipo: "progresso", nome: t("Progresso"), descricao: t("As tasks em andamento, a etapa e o gate de cada uma, e o que está rodando.") },
  { tipo: "etapas", nome: t("Avançar etapa"), descricao: t("A task aberta, o gate dela e o botão de avançar.") },
  { tipo: "historico", nome: t("Histórico geral"), descricao: t("O que aconteceu em todas as tasks do projeto, das mais novas.") },
];

export function abrirWidgets(): void {
  const dialogo = porId<HTMLDialogElement>("dialogo");

  const desenhar = (situacao: SituacaoWidget[]): void => {
    const linha = (w: (typeof WIDGETS)[number]) => {
      const s = situacao.find((x) => x.tipo === w.tipo);
      const aberto = s?.aberto ?? false;
      return h(
        "div",
        { class: "widget-opcao" },
        h("div", null, h("strong", null, w.nome), h("p", { class: "pequeno-texto" }, w.descricao)),
        h(
          "div",
          { class: "botoes" },
          h(
            "label",
            { class: "marcar pequeno-texto", title: t("Fica por cima das outras janelas") },
            h("input", {
              type: "checkbox",
              checked: s?.sempre_na_frente ?? true,
              onchange: (e: Event) => void api.widgetFixar(w.tipo, (e.target as HTMLInputElement).checked).catch(avisarErro),
            }),
            t("Na frente"),
          ),
          h(
            "button",
            {
              type: "button",
              class: `botao ${aberto ? "secundario" : "primario"} pequeno`,
              onclick: async () => {
                try {
                  await api.widgetAlternar(w.tipo);
                  desenhar(await api.widgetsSituacao());
                } catch (erro) {
                  avisarErro(erro);
                }
              },
            },
            aberto ? t("Fechar") : t("Mostrar"),
          ),
        ),
      );
    };
    trocar(
      dialogo,
      h(
        "form",
        { method: "dialog" },
        h("h2", null, t("Widgets")),
        h("p", { class: "suave-texto" }, t("Janelinhas que ficam na área de trabalho, com o projeto aberto aqui. Arraste pelo topo; voltam onde estavam na próxima vez.")),
        WIDGETS.map(linha),
        h("div", { class: "botoes", style: "justify-content:flex-end" }, h("button", { type: "submit", class: "botao primario" }, t("Pronto"))),
      ),
    );
  };

  api
    .widgetsSituacao()
    .then((s) => {
      desenhar(s);
      dialogo.showModal();
    })
    .catch(avisarErro);
}

/**
 * Mantém o Rust sabendo o projeto e a task abertos (os widgets mostram estes)
 * e atende o "Abrir no Crivo" dos widgets. Chamado uma vez, no main.ts.
 */
export async function iniciarContextoDosWidgets(abrir: (pasta: string, taskId: string) => Promise<void>): Promise<void> {
  let ultimo = "";
  aoMudar(() => {
    const pasta = estado.projeto?.pasta ?? null;
    const taskId = estado.tela === "task" ? estado.visao?.task.id ?? null : null;
    const chave = `${pasta}|${taskId}`;
    if (chave === ultimo) return;
    ultimo = chave;
    api.definirContexto(pasta, taskId).catch(() => {});
  });
  await aoEventoCom<{ pasta: string; task_id: string }>("widget-abrir", (e) => void abrir(e.pasta, e.task_id));
}
