/**
 * Voltar e avançar entre as telas, como num navegador: ‹ › na barra de título,
 * Alt+← / Alt+→ e os botões laterais do mouse.
 *
 * Voltar e avançar reabrem o lugar (`lugares.ts`) lendo do disco de novo: a task pode
 * ter mudado desde então.
 */

import { abrirAgente, abrirProjeto, irPara } from "./acoes/projeto.js";
import { abrirTask, verEtapa } from "./acoes/task.js";
import { definir, estado } from "./estado.js";
import { andar, type Lugar } from "./lugares.js";

async function reabrir(l: Lugar): Promise<void> {
  if (l.pasta && estado.projeto?.pasta !== l.pasta) await abrirProjeto(l.pasta);
  if (l.tela === "task" && l.taskId) {
    await abrirTask(l.taskId);
    if (l.etapa) await verEtapa(l.etapa);
  } else if (l.tela === "agente" && l.agente) {
    abrirAgente(l.agente);
  } else if (l.tela === "inicio") {
    definir({ tela: "inicio", visao: null, etapaVista: null });
  } else if (l.tela !== "task" && l.tela !== "agente") {
    irPara(l.tela);
  }
}

export const voltarNoHistorico = () => andar(-1, reabrir);
export const avancarNoHistorico = () => andar(1, reabrir);

/** Liga os atalhos (uma vez, no main.ts). */
export function iniciarNavegacao(): void {
  const ligar = (e: Event, ir: (() => Promise<void>) | undefined) => {
    if (!ir) return;
    e.preventDefault();
    void ir();
  };
  window.addEventListener("keydown", (e) => {
    if (!e.altKey || e.ctrlKey || e.shiftKey || e.metaKey) return;
    ligar(e, { ArrowLeft: voltarNoHistorico, ArrowRight: avancarNoHistorico }[e.key]);
  });
  // Botões laterais do mouse (3 = voltar, 4 = avançar).
  window.addEventListener("mouseup", (e) => ligar(e, { 3: voltarNoHistorico, 4: avancarNoHistorico }[e.button]));
}
