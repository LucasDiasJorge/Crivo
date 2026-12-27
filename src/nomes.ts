/** Como a tela escreve o que o Rust manda: etapas, tipos de task, severidades e provas. */

import { t } from "./i18n.js";
import type { Etapa, Execucao, Prova, Severidade, TipoDaTask } from "./tipos.js";

/** As etapas na ordem, com o nome e quem trabalha em cada uma. */
export const ETAPAS: ReadonlyArray<{ id: Etapa; nome: string; quem: string }> =
  [
    { id: "especificar", nome: t("Especificar"), quem: t("Especificador") },
    { id: "planejar", nome: t("Planejar"), quem: t("Planejador") },
    { id: "implementar", nome: t("Implementar"), quem: t("Desenvolvedor") },
    { id: "revisar", nome: t("Revisar"), quem: t("Revisor") },
    { id: "qa", nome: t("QA"), quem: t("QA") },
    { id: "concluida", nome: t("Concluída"), quem: t("Você") },
  ];

/** As etapas de uma task: a pequena não tem Planejar. */
export function etapasDa(task: { pequena: boolean }): typeof ETAPAS {
  return task.pequena ? ETAPAS.filter((e) => e.id !== "planejar") : ETAPAS;
}

/** A etapa vizinha de uma task: 1 é a próxima, -1 a anterior. */
export function etapaVizinha(task: { etapa: Etapa; pequena: boolean }, passo: 1 | -1): (typeof ETAPAS)[number] | undefined {
  const etapas = etapasDa(task);
  return etapas[etapas.findIndex((e) => e.id === task.etapa) + passo];
}

export function indiceEtapa(etapa: Etapa): number {
  return ETAPAS.findIndex((e) => e.id === etapa);
}

export function nomeEtapa(etapa: Etapa): string {
  return ETAPAS[indiceEtapa(etapa)]?.nome ?? etapa;
}

export const NOME_TIPO: Record<TipoDaTask, string> = { geral: t("Geral"), bug: t("Bug"), tela: t("Tela"), endpoint: t("Endpoint"), refatoracao: t("Refatoração") };

/** Como cada severidade aparece na tela (o id não tem acento; o nome tem). */
export const NOME_SEVERIDADE: Record<Severidade, string> = { bloqueia: "bloqueia", importante: "importante", sugestao: t("sugestão") };

export const NOME_PROVA: Record<Prova, string> = {
  livre: t("o QA escolhe"),
  comando: t("comando"),
  http: "HTTP",
  tela: t("tela"),
  playwright: "Playwright",
};

/** O custo da task é só uma parte? (Uma ferramenta que não é o Claude Code não diz quanto gastou.) */
export function custoIncompleto(task: { execucoes: Pick<Execucao, "ferramenta" | "custo_usd">[] }): boolean {
  return task.execucoes.some((e) => e.ferramenta !== "claude_code" && e.custo_usd === 0);
}
