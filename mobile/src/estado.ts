/**
 * O estado da tela do celular. Mesmo padrão do app do PC (src/estado.ts):
 * um objeto + ouvintes; `definir` muda e redesenha.
 */

import type { ResumoProjeto, VisaoTask } from "../../src/tipos.js";
import { t } from "../../src/i18n.js";

export type Tela = "conectar" | "projetos" | "tasks" | "task";

export interface Estado {
  tela: Tela;
  /** Endereço do PC, para mostrar no topo. */
  endereco: string;
  projeto: ResumoProjeto | null;
  visao: VisaoTask | null;
  /** Há uma execução de IA acompanhada pela folha de progresso. */
  acompanhando: boolean;
}

export const estado: Estado = { tela: "conectar", endereco: "", projeto: null, visao: null, acompanhando: false };

const ouvintes = new Set<() => void>();

export function definir(mudanca: Partial<Estado>): void {
  Object.assign(estado, mudanca);
  ouvintes.forEach((o) => o());
}

export function aoMudar(o: () => void): void {
  ouvintes.add(o);
}

export function pasta(): string {
  if (!estado.projeto) throw new Error(t("Nenhum projeto aberto."));
  return estado.projeto.pasta;
}
