/**
 * A barra de título embutida na tela: a marca (leva ao Início), ‹ ›, o campo do Ctrl+K no
 * centro, que diz onde você está (projeto › task), a pílula das branches principais
 * (principais.ts), o botão do diff e os botões de minimizar, maximizar/restaurar e fechar.
 *
 * A janela não tem a moldura do Windows (`decorations(false)` em main.rs).
 * - Arrastar e duplo clique (maximizar): o próprio Tauri cuida, pelo atributo
 *   `data-tauri-drag-region="deep"` do <header> no index.html.
 * - Os botões chamam comandos do Rust (comandos/ → `janela_*`).
 * - O ícone de maximizar troca para "restaurar" quando a janela está maximizada;
 *   o evento "tauri://resize" avisa quando isso muda por fora (Win+↑, duplo clique).
 */

import { irPara } from "../acoes/projeto.js";
import { api, ouvir } from "../api.js";
import { h, porId, trocar } from "../dom.js";
import { estado } from "../estado.js";
import { podeAvancar, podeVoltar } from "../lugares.js";
import { avancarNoHistorico, voltarNoHistorico } from "../navegacao.js";
import { avisarErro } from "./avisos.js";
import { confirmar } from "./dialogo.js";
import { botaoDiff } from "./diff.js";
import { campoPaleta, mostrarLugar } from "./paleta.js";
import { pilulaPrincipais } from "./principais.js";
import { botaoLateral } from "./recolher-lateral.js";
import { t, traduzir } from "../i18n.js";

let maximizada = false;

/** Ícones de 10×10 desenhados em SVG (iguais em qualquer sistema). */
const ICONES = {
  minimizar: "M0 5.5H10",
  maximizar: "M0.5 0.5H9.5V9.5H0.5Z",
  restaurar: "M2.5 2.5H9.5V9.5H2.5Z M0.5 7.5V0.5H7.5",
  fechar: "M0 0L10 10M10 0L0 10",
  voltar: "M6.5 1L2.5 5L6.5 9",
  avancar: "M3.5 1L7.5 5L3.5 9",
};

function icone(caminho: string): SVGSVGElement {
  // SVG precisa do namespace próprio: `document.createElement("svg")` não desenha.
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 10 10");
  const path = document.createElementNS(ns, "path");
  path.setAttribute("d", caminho);
  svg.appendChild(path);
  return svg;
}

/** Liga os eventos uma vez (main.ts). */
export async function iniciarBarraTitulo(): Promise<void> {
  const atualizar = async () => {
    try {
      const agora = await api.janelaMaximizada();
      if (agora !== maximizada) {
        maximizada = agora;
        desenharBarraTitulo();
      }
    } catch {
      // Fora do app (navegador comum) não há janela para perguntar.
    }
  };
  await ouvir("tauri://resize", () => void atualizar());
  await atualizar();
}

/** Desenha a barra (chamado a cada mudança de estado, para o lugar ficar em dia). */
export function desenharBarraTitulo(): void {
  const barra = porId("barra-titulo");
  const noApp = Boolean(window.__TAURI__);

  // Onde você está: projeto › tela (› task ou agente).
  const trilha: (HTMLElement | string)[] = [];
  if (estado.projeto && estado.tela !== "inicio") trilha.push(h("span", null, estado.projeto.nome));
  const agente = estado.equipe.find((f) => f.papel === estado.agente);
  const pedacos: Partial<Record<typeof estado.tela, string[]>> = {
    inicio: [t("Início")],
    task: estado.visao ? [estado.visao.task.titulo] : [],
    equipe: [t("Equipe e configuração")],
    agente: [t("Equipe"), traduzir(agente?.nome ?? "")],
    constituicao: [t("Constituição")],
    ambiente: [t("Ambiente e dados de teste")],
    integracoes: [t("Jira e GitHub")],
    analises: [t("Harness e regras")],
    biblioteca: [t("Biblioteca de conceitos")],
  };
  const daTela = (pedacos[estado.tela] ?? []).filter(Boolean);
  daTela.forEach((pedaco, i) => {
    if (trilha.length) trilha.push("›");
    trilha.push(h(i === daTela.length - 1 ? "strong" : "span", null, pedaco));
  });
  mostrarLugar(trilha);

  const fechar = async () => {
    // Fechar para o que estiver rodando: melhor perguntar antes.
    if (estado.executando && !(await confirmar(t("Fechar o Crivo?"), t("Há uma execução em andamento ({executando}). Fechar vai pará-la.", { executando: estado.executando }), t("Fechar")))) {
      return;
    }
    api.janelaFechar().catch(avisarErro);
  };
  const alternar = async () => {
    try {
      maximizada = await api.janelaAlternarMaximizar();
      desenharBarraTitulo();
    } catch (erro) {
      avisarErro(erro);
    }
  };

  trocar(
    barra,
    // Só os botões são clicáveis: o resto do espaço da marca continua arrastando a janela.
    h("div", { class: "marca" }, h("button", { class: "marca-botao", title: t("Ir para o Início"), onclick: () => irPara("inicio") }, h("span", { class: "ponto" }), t("Crivo")), botaoLateral),
    h(
      "div",
      { class: "barra-meio" },
      // Voltar e avançar entre as telas (também Alt+←/→ e os botões do mouse).
      h(
        "div",
        { class: "barra-lado navegacao" },
        h("button", { title: t("Voltar (Alt+←)"), "aria-label": t("Voltar"), disabled: !podeVoltar(), onclick: () => void voltarNoHistorico() }, icone(ICONES.voltar)),
        h("button", { title: t("Avançar (Alt+→)"), "aria-label": t("Avançar"), disabled: !podeAvancar(), onclick: () => void avancarNoHistorico() }, icone(ICONES.avancar)),
      ),
      campoPaleta,
      h(
        "div",
        { class: "barra-lado direito" },
        // Controlando outro PC: sempre à vista, para não confundir com os projetos daqui.
        estado.outroPc ? h("span", { class: "selo destaque selo-outro-pc", title: `${estado.outroPc.endereco}\n${t("Os comandos vão para este PC; desconecte no Início")}` }, t("Outro PC · {endereco}", { endereco: estado.outroPc.endereco })) : null,
        pilulaPrincipais,
        botaoDiff,
      ),
    ),
    noApp
      ? h(
          "div",
          { class: "controles-janela" },
          h("button", { title: t("Minimizar"), "aria-label": t("Minimizar"), onclick: () => api.janelaMinimizar().catch(avisarErro) }, icone(ICONES.minimizar)),
          h(
            "button",
            { title: maximizada ? t("Restaurar") : t("Maximizar"), "aria-label": maximizada ? t("Restaurar") : t("Maximizar"), onclick: alternar },
            icone(maximizada ? ICONES.restaurar : ICONES.maximizar),
          ),
          h("button", { class: "fechar", title: t("Fechar"), "aria-label": t("Fechar"), onclick: fechar }, icone(ICONES.fechar)),
        )
      : h("div"),
  );
}
