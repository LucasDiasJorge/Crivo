/**
 * O painel do canto inferior direito que acompanha uma execução (Claude ou testes):
 * o que está rodando, há quanto tempo, cada passo, o que o agente pensa e o botão Parar.
 *
 * As linhas chegam pelo evento "progresso" que o Rust emite (veja `main.ts`).
 */

import { intervir } from "../acoes.js";
import { api } from "../api.js";
import { duracao, h, porId, trocar } from "../dom.js";
import { estado } from "../estado.js";
import type { EsperaVsCode } from "../tipos.js";
import { avisar, avisarErro } from "./avisos.js";
import { perguntar } from "./dialogo.js";
import { linhaDaExecucao } from "./pensamento.js";
import { t } from "../i18n.js";

let inicio = 0;
let relogio: number | undefined;
let log: HTMLOListElement | null = null;
let tempo: HTMLSpanElement | null = null;
/** O bloco do Copilot no VS Code (aparece só quando uma execução espera o chat). */
let blocoVsCode: HTMLElement | null = null;
let ultimaEspera = "";

/** Abre o painel para uma execução nova. */
export function abrirPainel(titulo: string): void {
  const painel = porId("execucao");
  inicio = Date.now();
  log = h("ol", { class: "execucao-log" });
  tempo = h("span", { class: "pequeno-texto" }, t("0s"));
  const parar = h(
    "button",
    {
      class: "botao perigo pequeno",
      onclick: async () => {
        if (await api.pararExecucao()) avisar(t("Execução interrompida."));
      },
    },
    t("Parar"),
  );
  trocar(
    painel,
    h(
      "div",
      { class: "execucao-topo" },
      h("div", { class: "botoes" }, h("span", { class: "giro" }), h("strong", null, titulo), tempo),
      h(
        "div",
        { class: "botoes" },
        // Só faz sentido dentro de uma task (a análise do projeto não tem task).
        estado.visao ? h("button", { class: "botao secundario pequeno", onclick: intervir, title: t("Mudou algo? Para, registra e roda de novo com isso") }, t("Intervir")) : null,
        parar,
      ),
    ),
    (blocoVsCode = h("div")),
    log,
  );
  pendentes = [];
  ultimaEspera = "";
  painel.hidden = false;
  clearInterval(relogio);
  let tique = 0;
  relogio = window.setInterval(() => {
    if (tempo) tempo.textContent = duracao(Date.now() - inicio);
    // A cada 2 s: alguma execução está esperando o chat do VS Code?
    if (++tique % 2 === 0) void atualizarVsCode();
  }, 1000);
}

/** Pergunta ao Rust se há um pedido esperando o VS Code e desenha os botões. */
async function atualizarVsCode(): Promise<void> {
  if (!blocoVsCode) return;
  let espera: EsperaVsCode | null = null;
  try {
    espera = await api.vscodeSituacao();
  } catch {
    return;
  }
  // Só redesenha quando muda (não perde o foco de um botão a cada 2 s).
  const chave = espera ? `${espera.arquivo_resposta}|${espera.aviso}` : "";
  if (chave === ultimaEspera || !blocoVsCode) return;
  ultimaEspera = chave;
  blocoVsCode.replaceChildren(espera ? desenharEsperaVsCode(espera) : "");
}

function desenharEsperaVsCode(e: EsperaVsCode): HTMLElement {
  const agir = (fazer: () => Promise<unknown>, ok?: string) => async () => {
    try {
      await fazer();
      if (ok) avisar(ok);
    } catch (erro) {
      avisarErro(erro);
    }
  };
  const colar = async () => {
    const texto = await perguntar({
      titulo: t("Colar a resposta do Copilot"),
      texto: t("Cole a resposta que o Copilot deu no chat (com ou sem o bloco ```json). O Crivo usa o último JSON que achar."),
      campo: t("Resposta"),
      multilinha: true,
      confirmar: t("Usar esta resposta"),
    });
    if (texto) await agir(() => api.vscodeColarResposta(texto), t("Resposta recebida."))();
  };
  return h(
    "div",
    { class: "vscode-espera" },
    h("strong", null, t("Copilot no VS Code")),
    h("span", { class: "pequeno-texto" }, t("Esperando a resposta em "), h("code", { class: "mono" }, e.arquivo_resposta)),
    e.aviso ? h("span", { class: "pequeno-texto aviso-texto" }, e.aviso) : null,
    h(
      "div",
      { class: "botoes" },
      h("button", { class: "botao secundario pequeno", onclick: agir(() => api.vscodeAbrir(false)) }, t("Abrir o VS Code")),
      h("button", { class: "botao secundario pequeno", onclick: agir(() => api.vscodeReenviar(), t("Pedido enviado de novo ao chat.")) }, t("Mandar de novo")),
      h("button", { class: "botao fantasma pequeno", onclick: agir(() => api.vscodeAbrir(true)) }, t("Abrir o pedido")),
      h("button", { class: "botao fantasma pequeno", onclick: agir(() => navigator.clipboard.writeText(e.prompt), t("Pedido copiado.")) }, t("Copiar o pedido")),
      h("button", { class: "botao primario pequeno", onclick: colar }, t("Colar a resposta…")),
    ),
  );
}

/** Quantas linhas ficam no painel: as mais antigas saem. */
const MAXIMO_DE_LINHAS = 1000;
let pendentes: string[] = [];
let quadroPedido = false;

/**
 * Acrescenta uma linha de progresso (e rola para ela).
 *
 * As linhas que chegam juntas entram de uma vez, no próximo quadro: rolar até o
 * fim obriga a refazer o layout, e uma vez por linha travava a tela.
 */
export function adicionarLinha(linha: string): void {
  if (!log) return;
  pendentes.push(linha);
  // Minimizado, não há quadros: não deixa a fila crescer sem limite.
  if (pendentes.length > 2 * MAXIMO_DE_LINHAS) pendentes = pendentes.slice(-MAXIMO_DE_LINHAS);
  if (!quadroPedido) requestAnimationFrame(mostrarPendentes);
  quadroPedido = true;
}

function mostrarPendentes(): void {
  quadroPedido = false;
  const linhas = pendentes.slice(-MAXIMO_DE_LINHAS);
  pendentes = [];
  if (!log) return;
  log.append(...linhas.map(linhaDaExecucao));
  while (log.childElementCount > MAXIMO_DE_LINHAS) log.firstElementChild?.remove();
  log.scrollTop = log.scrollHeight;
}

/** Fecha o painel. */
export function fecharPainel(): void {
  clearInterval(relogio);
  porId("execucao").hidden = true;
  log = null;
  tempo = null;
  blocoVsCode = null;
}
