/**
 * O estado da tela: qual projeto, qual task e qual tela estão abertos.
 *
 * Padrão simples de "store": um objeto + uma lista de ouvintes. Quem muda o
 * estado chama `definir()`; o `main.ts` é ouvinte e redesenha a tela.
 * Sem framework: dá para ler tudo em um minuto.
 */

import type { Papel, ResumoProjeto, SituacaoOutroPc, VisaoEntrada, VisaoAgente, VisaoTask } from "./tipos.js";
import { t } from "./i18n.js";

export type Tela = "inicio" | "projeto" | "equipe" | "agente" | "biblioteca" | "constituicao" | "ambiente" | "integracoes" | "analises" | "task";

export interface Estado {
  tela: Tela;
  projeto: ResumoProjeto | null;
  equipe: VisaoAgente[];
  /** A Entrada do projeto aberto (Jira e GitHub, ao vivo). */
  entrada: VisaoEntrada | null;
  /** O agente aberto (só na tela "agente"). */
  agente: Papel | null;
  /** A task aberta (só na tela "task"). */
  visao: VisaoTask | null;
  /**
   * Uma etapa que já passou, aberta para ver (clique na barra de etapas): a
   * mesma task com a etapa trocada só na tela. `null` = mostra a etapa atual.
   */
  etapaVista: VisaoTask | null;
  /** Texto do que está rodando (Claude ou testes), ou `null`. Trava os botões. */
  executando: string | null;
  /** O outro PC que este Crivo controla, ou `null` (trabalha com os próprios projetos). */
  outroPc: SituacaoOutroPc | null;
}

export const estado: Estado = {
  tela: "inicio",
  projeto: null,
  equipe: [],
  entrada: null,
  agente: null,
  visao: null,
  etapaVista: null,
  executando: null,
  outroPc: null,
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

/** O que está aberto é um workspace (vários projetos), e não um projeto só? */
export function noWorkspace(): boolean {
  return Boolean(estado.projeto?.workspace);
}

/** "Projeto" ou "Workspace", para o rótulo no topo das telas. */
export function rotuloDoEscopo(): string {
  return noWorkspace() ? t("Workspace") : t("Projeto");
}

/** A pasta do projeto aberto. Só chame em telas que exigem projeto. */
export function pastaAtual(): string {
  if (!estado.projeto) throw new Error(t("Nenhum projeto aberto."));
  return estado.projeto.pasta;
}

/** A task aberta. Só chame na tela da task. */
export function visaoAtual(): VisaoTask {
  if (!estado.visao) throw new Error(t("Nenhuma task aberta."));
  return estado.visao;
}
