/**
 * Voltar e avançar entre as telas, como num navegador: ‹ › na barra de título,
 * Alt+← / Alt+→ e os botões laterais do mouse.
 *
 * Cada mudança de lugar (tela, projeto, task, agente ou etapa aberta para
 * ver) entra numa pilha. Voltar e avançar reabrem o lugar lendo do disco de
 * novo (a task pode ter mudado desde então), sem empilhar outra vez.
 */

import { abrirAgente, abrirProjeto, irPara } from "./acoes/projeto.js";
import { abrirTask, verEtapa } from "./acoes/task.js";
import { definir, estado, type Tela } from "./estado.js";
import type { Etapa, Papel } from "./tipos.js";

/** Um lugar do app: o bastante para voltar a ele. */
interface Lugar {
  tela: Tela;
  pasta: string | null;
  taskId: string | null;
  agente: Papel | null;
  /** Etapa aberta para ver (só na tela da task). */
  etapa: Etapa | null;
}

const LIMITE = 100;
const pilha: Lugar[] = [];
let indice = -1;
/** Enquanto reabre um lugar, as mudanças de estado não entram na pilha. */
let restaurando = false;

function lugarAtual(): Lugar {
  const naTask = estado.tela === "task";
  return {
    tela: estado.tela,
    pasta: estado.projeto?.pasta ?? null,
    taskId: naTask ? estado.visao?.task.id ?? null : null,
    agente: estado.tela === "agente" ? estado.agente : null,
    etapa: naTask ? estado.etapaVista?.task.etapa ?? null : null,
  };
}

const chave = (l: Lugar): string => [l.tela, l.pasta, l.taskId, l.agente, l.etapa].join("|");

/** Anota o lugar atual. O main.ts chama a cada mudança de estado. */
export function anotarLugar(): void {
  if (restaurando) return;
  const l = lugarAtual();
  if (indice >= 0 && chave(pilha[indice]) === chave(l)) return;
  // Um lugar novo depois de voltar apaga o "avançar" (como no navegador).
  pilha.splice(indice + 1);
  pilha.push(l);
  if (pilha.length > LIMITE) pilha.shift();
  indice = pilha.length - 1;
}

/** Uma task excluída sai da pilha: voltar para ela só daria erro. */
export function esquecerTask(pasta: string | null, taskId: string): void {
  const ficam: Lugar[] = [];
  let novoIndice = -1;
  pilha.forEach((l, i) => {
    const dela = l.pasta === pasta && l.taskId === taskId;
    // Sem ela no meio, dois lugares iguais podem ficar vizinhos: vira um só.
    const repetido = ficam.length > 0 && chave(ficam[ficam.length - 1]) === chave(l);
    if (!dela && !repetido) ficam.push(l);
    if (i === indice) novoIndice = ficam.length - 1;
  });
  pilha.splice(0, pilha.length, ...ficam);
  indice = novoIndice;
}

export const podeVoltar = (): boolean => indice > 0;
export const podeAvancar = (): boolean => indice < pilha.length - 1;

export async function voltarNoHistorico(): Promise<void> {
  if (podeVoltar()) await irParaIndice(indice - 1);
}

export async function avancarNoHistorico(): Promise<void> {
  if (podeAvancar()) await irParaIndice(indice + 1);
}

async function irParaIndice(i: number): Promise<void> {
  if (restaurando) return;
  const l = pilha[i];
  indice = i;
  restaurando = true;
  try {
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
  } finally {
    restaurando = false;
    // Redesenha: os botões ‹ › mudam de estado.
    definir({});
  }
}

/** Liga os atalhos (uma vez, no main.ts). */
export function iniciarNavegacao(): void {
  window.addEventListener("keydown", (e) => {
    if (!e.altKey || e.ctrlKey || e.shiftKey || e.metaKey) return;
    if (e.key === "ArrowLeft") {
      e.preventDefault();
      void voltarNoHistorico();
    } else if (e.key === "ArrowRight") {
      e.preventDefault();
      void avancarNoHistorico();
    }
  });
  // Botões laterais do mouse (3 = voltar, 4 = avançar).
  window.addEventListener("mouseup", (e) => {
    if (e.button === 3) {
      e.preventDefault();
      void voltarNoHistorico();
    } else if (e.button === 4) {
      e.preventDefault();
      void avancarNoHistorico();
    }
  });
}
