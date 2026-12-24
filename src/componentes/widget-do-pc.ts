/**
 * O widget do desktop, visto da janela principal: o ícone no pé da barra lateral
 * mostra ou esconde a janelinha, sem diálogo. O que há nela fica nela (ficar na
 * frente das outras janelas, fechar).
 *
 * É uma janela à parte (widget.rs) que carrega `ui/widget.html` e mostra a task
 * aberta aqui (src/widget.ts). A janela principal avisa o Rust do projeto e da
 * task abertos (`iniciarContextoDoWidget`).
 */

import { aoEventoCom, api } from "../api.js";
import { aoMudar, estado } from "../estado.js";
import { avisarErro } from "./avisos.js";

/** Mostra o widget, ou esconde se ele já está na tela. */
export function alternarWidget(): void {
  api.widgetAlternar().catch(avisarErro);
}

/**
 * Mantém o Rust sabendo o projeto e a task abertos (o widget mostra estes) e
 * atende o "Abrir no Crivo" dele. Chamado uma vez, no main.ts.
 */
export async function iniciarContextoDoWidget(abrir: (pasta: string, taskId: string) => Promise<void>): Promise<void> {
  let ultimo: unknown[] = [];
  aoMudar(() => {
    const pasta = estado.projeto?.pasta ?? null;
    const taskId = estado.tela === "task" ? estado.visao?.task.id ?? null : null;
    // Uma visão nova = a task ou o projeto mudou: o widget se atualiza na hora,
    // sem precisar perguntar de tempos em tempos.
    const agora = [pasta, taskId, estado.projeto, estado.visao, estado.executando];
    if (agora.every((x, i) => x === ultimo[i])) return;
    ultimo = agora;
    api.definirContexto(pasta, taskId).catch(() => {});
  });
  await aoEventoCom<{ pasta: string; task_id: string }>("widget-abrir", (e) => void abrir(e.pasta, e.task_id));
}
