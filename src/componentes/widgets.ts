/**
 * O diálogo "Widgets" (ícone de quadradinhos, no pé da barra lateral): liga e
 * desliga as janelinhas do desktop e, nas ligadas, escolhe se ficam na frente.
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
      const alternar = async () => {
        try {
          await api.widgetAlternar(w.tipo);
          desenhar(await api.widgetsSituacao());
          // Redesenhou: o foco volta para a mesma chave.
          dialogo.querySelector<HTMLElement>(`[data-widget="${w.tipo}"]`)?.focus();
        } catch (erro) {
          avisarErro(erro);
        }
      };
      return h(
        "li",
        { class: `widget-opcao ${aberto ? "ligado" : ""}` },
        miniatura(w.tipo),
        h(
          "div",
          { class: "widget-opcao-texto" },
          h("strong", null, w.nome),
          h("p", { class: "pequeno-texto" }, w.descricao),
          // Só com o widget aberto: fechado, não há janela para pôr na frente.
          aberto
            ? h(
                "label",
                { class: "marcar pequeno-texto" },
                h("input", {
                  type: "checkbox",
                  checked: s?.sempre_na_frente ?? true,
                  onchange: (e: Event) => void api.widgetFixar(w.tipo, (e.target as HTMLInputElement).checked).catch(avisarErro),
                }),
                t("Manter na frente das outras janelas"),
              )
            : null,
        ),
        h("button", {
          type: "button",
          class: "chave",
          role: "switch",
          "aria-checked": String(aberto),
          "aria-label": w.nome,
          "data-widget": w.tipo,
          title: aberto ? t("Fechar") : t("Mostrar"),
          onclick: () => void alternar(),
        }),
      );
    };
    trocar(
      dialogo,
      h(
        "form",
        { method: "dialog" },
        h("h2", null, t("Widgets")),
        h("p", { class: "suave-texto" }, t("Janelinhas na área de trabalho que acompanham o projeto aberto aqui. Ligue as que quiser e arraste pelo topo.")),
        h("ul", { class: "widget-opcoes" }, WIDGETS.map(linha)),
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

/** Um desenho do widget, com as cores do tema: barras, etapas ou linhas do tempo. */
function miniatura(tipo: TipoWidget): HTMLElement {
  return h("span", { class: `widget-mini mini-${tipo}`, "aria-hidden": "true" }, h("i"), h("i"), h("i"));
}

/**
 * Mantém o Rust sabendo o projeto e a task abertos (os widgets mostram estes)
 * e atende o "Abrir no Crivo" dos widgets. Chamado uma vez, no main.ts.
 */
export async function iniciarContextoDosWidgets(abrir: (pasta: string, taskId: string) => Promise<void>): Promise<void> {
  let ultimo: unknown[] = [];
  aoMudar(() => {
    const pasta = estado.projeto?.pasta ?? null;
    const taskId = estado.tela === "task" ? estado.visao?.task.id ?? null : null;
    // Uma visão nova = a task ou o projeto mudou: os widgets se atualizam na hora,
    // sem precisar perguntar de tempos em tempos.
    const agora = [pasta, taskId, estado.projeto, estado.visao, estado.executando];
    if (agora.every((x, i) => x === ultimo[i])) return;
    ultimo = agora;
    api.definirContexto(pasta, taskId).catch(() => {});
  });
  await aoEventoCom<{ pasta: string; task_id: string }>("widget-abrir", (e) => void abrir(e.pasta, e.task_id));
}
