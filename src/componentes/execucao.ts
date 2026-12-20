/**
 * O painel do canto inferior direito que acompanha uma execução (Claude ou testes):
 * o que está rodando, há quanto tempo, cada passo e o botão Parar.
 *
 * As linhas chegam pelo evento "progresso" que o Rust emite (veja `main.ts`).
 */

import { intervir } from "../acoes.js";
import { api } from "../api.js";
import { duracao, h, porId, trocar } from "../dom.js";
import { estado } from "../estado.js";
import { avisar } from "./avisos.js";

let inicio = 0;
let relogio: number | undefined;
let log: HTMLOListElement | null = null;
let tempo: HTMLSpanElement | null = null;

/** Abre o painel para uma execução nova. */
export function abrirPainel(titulo: string): void {
  const painel = porId("execucao");
  inicio = Date.now();
  log = h("ol", { class: "execucao-log" });
  tempo = h("span", { class: "pequeno-texto" }, "0s");
  const parar = h(
    "button",
    {
      class: "botao perigo pequeno",
      onclick: async () => {
        if (await api.pararExecucao()) avisar("Execução interrompida.");
      },
    },
    "Parar",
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
        estado.visao ? h("button", { class: "botao secundario pequeno", onclick: intervir, title: "Mudou algo? Para, registra e roda de novo com isso" }, "Intervir") : null,
        parar,
      ),
    ),
    log,
  );
  painel.hidden = false;
  clearInterval(relogio);
  relogio = window.setInterval(() => {
    if (tempo) tempo.textContent = duracao(Date.now() - inicio);
  }, 1000);
}

/** Acrescenta uma linha de progresso (e rola para ela). */
export function adicionarLinha(linha: string): void {
  if (!log) return;
  log.appendChild(h("li", null, linha));
  log.scrollTop = log.scrollHeight;
}

/** Fecha o painel. */
export function fecharPainel(): void {
  clearInterval(relogio);
  porId("execucao").hidden = true;
  log = null;
  tempo = null;
}
