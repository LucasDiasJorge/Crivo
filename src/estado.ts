/**
 * O estado da tela: qual projeto, qual task e qual tela estão abertos.
 *
 * Padrão simples de "store": um objeto + uma lista de ouvintes. Quem muda o
 * estado chama `definir()`; o `main.ts` é ouvinte e redesenha a tela.
 * Sem framework: dá para ler tudo em um minuto.
 */

import type { Papel, ResumoProjeto, VisaoEntrada, VisaoFuncionario, VisaoTask } from "./tipos.js";

export type Tela = "inicio" | "projeto" | "equipe" | "funcionario" | "biblioteca" | "constituicao" | "ambiente" | "integracoes" | "analises" | "task";

export interface Estado {
  tela: Tela;
  projeto: ResumoProjeto | null;
  equipe: VisaoFuncionario[];
  /** A Entrada do projeto aberto (Jira e GitHub, ao vivo). */
  entrada: VisaoEntrada | null;
  /** O funcionário aberto (só na tela "funcionario"). */
  funcionario: Papel | null;
  /** A task aberta (só na tela "task"). */
  visao: VisaoTask | null;
  /** Texto do que está rodando (Claude ou testes), ou `null`. Trava os botões. */
  executando: string | null;
}

export const estado: Estado = {
  tela: "inicio",
  projeto: null,
  equipe: [],
  entrada: null,
  funcionario: null,
  visao: null,
  executando: null,
};

type Ouvinte = () => void;
const ouvintes = new Set<Ouvinte>();

/**
 * Muda parte do estado e avisa os ouvintes.
 * `renderizar = false` muda sem redesenhar: usado pelo editor da spec, para o
 * cursor não pular enquanto você digita.
 */
export function definir(mudanca: Partial<Estado>, renderizar = true): void {
  Object.assign(estado, mudanca);
  if (renderizar) {
    ouvintes.forEach((ouvinte) => ouvinte());
  }
}

export function aoMudar(ouvinte: Ouvinte): void {
  ouvintes.add(ouvinte);
}

/** A pasta do projeto aberto. Só chame em telas que exigem projeto. */
export function pastaAtual(): string {
  if (!estado.projeto) throw new Error("Nenhum projeto aberto.");
  return estado.projeto.pasta;
}

/** A task aberta. Só chame na tela da task. */
export function visaoAtual(): VisaoTask {
  if (!estado.visao) throw new Error("Nenhuma task aberta.");
  return estado.visao;
}
