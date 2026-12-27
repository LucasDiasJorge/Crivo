/**
 * Por onde você passou: a pilha de lugares (tela, projeto, task, agente ou etapa aberta
 * para ver). Quem reabre um lugar é a `navegacao.ts`.
 */

import { definir, estado, type Tela } from "./estado.js";
import type { Etapa, Papel } from "./tipos.js";

/** Um lugar do app: o bastante para voltar a ele. */
export interface Lugar {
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

/** Vai para o lugar anterior (-1) ou o seguinte (1), sem empilhar outra vez. */
export async function andar(passo: -1 | 1, reabrir: (l: Lugar) => Promise<void>): Promise<void> {
  if (restaurando || !(passo < 0 ? podeVoltar() : podeAvancar())) return;
  indice += passo;
  restaurando = true;
  try {
    await reabrir(pilha[indice]);
  } finally {
    restaurando = false;
    definir({}); // redesenha: os botões ‹ › mudam de estado
  }
}
