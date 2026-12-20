/**
 * A barra de título embutida na tela: a marca, onde você está (projeto › task)
 * e os botões de minimizar, maximizar/restaurar e fechar.
 *
 * A janela não tem a moldura do Windows (`decorations(false)` em main.rs).
 * - Arrastar e duplo clique (maximizar): o próprio Tauri cuida, pelo atributo
 *   `data-tauri-drag-region="deep"` do <header> no index.html.
 * - Os botões chamam comandos do Rust (comandos.rs → `janela_*`).
 * - O ícone de maximizar troca para "restaurar" quando a janela está maximizada;
 *   o evento "tauri://resize" avisa quando isso muda por fora (Win+↑, duplo clique).
 */

import { aoEvento, api } from "../api.js";
import { h, porId, trocar } from "../dom.js";
import { estado } from "../estado.js";
import { avisarErro } from "./avisos.js";
import { confirmar } from "./dialogo.js";

let maximizada = false;

/** Ícones de 10×10 desenhados em SVG (iguais em qualquer sistema). */
const ICONES = {
  minimizar: "M0 5.5H10",
  maximizar: "M0.5 0.5H9.5V9.5H0.5Z",
  restaurar: "M2.5 2.5H9.5V9.5H2.5Z M0.5 7.5V0.5H7.5",
  fechar: "M0 0L10 10M10 0L0 10",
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
  await aoEvento("tauri://resize", () => void atualizar());
  await atualizar();
}

/** Desenha a barra (chamado a cada mudança de estado, para a trilha ficar em dia). */
export function desenharBarraTitulo(): void {
  const barra = porId("barra-titulo");
  const noApp = Boolean(window.__TAURI__);

  // Onde você está: projeto › tela (› task ou funcionário).
  const trilha: (HTMLElement | string)[] = [];
  if (estado.projeto) trilha.push(h("span", null, estado.projeto.nome));
  const funcionario = estado.equipe.find((f) => f.papel === estado.funcionario);
  const pedacos: Partial<Record<typeof estado.tela, string[]>> = {
    task: estado.visao ? [estado.visao.task.titulo] : [],
    equipe: ["Equipe e configuração"],
    funcionario: ["Equipe", funcionario?.nome ?? ""],
    constituicao: ["Constituição"],
    ambiente: ["Ambiente e dados de teste"],
    biblioteca: ["Biblioteca de conceitos"],
  };
  const daTela = (pedacos[estado.tela] ?? []).filter(Boolean);
  daTela.forEach((pedaco, i) => {
    if (trilha.length) trilha.push("›");
    trilha.push(i === daTela.length - 1 ? h("strong", null, pedaco) : h("span", null, pedaco));
  });

  const fechar = async () => {
    // Fechar para o que estiver rodando: melhor perguntar antes.
    if (estado.executando && !(await confirmar("Fechar o Crivo?", `Há uma execução em andamento (${estado.executando}). Fechar vai pará-la.`, "Fechar"))) {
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
    h("div", { class: "marca" }, h("span", { class: "ponto" }), "Crivo"),
    h("div", { class: "trilha" }, trilha),
    noApp
      ? h(
          "div",
          { class: "controles-janela" },
          h("button", { title: "Minimizar", "aria-label": "Minimizar", onclick: () => api.janelaMinimizar().catch(avisarErro) }, icone(ICONES.minimizar)),
          h(
            "button",
            { title: maximizada ? "Restaurar" : "Maximizar", "aria-label": maximizada ? "Restaurar" : "Maximizar", onclick: alternar },
            icone(maximizada ? ICONES.restaurar : ICONES.maximizar),
          ),
          h("button", { class: "fechar", title: "Fechar", "aria-label": "Fechar", onclick: fechar }, icone(ICONES.fechar)),
        )
      : h("div"),
  );
}
