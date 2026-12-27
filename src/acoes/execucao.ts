/** O que demora: trava os botões, mostra o painel de progresso e avisa no fim. */

import { api } from "../api.js";
import { avisarNoSistema } from "../componentes/aviso-do-sistema.js";
import { type Aviso, avisar, avisarErro, mensagemDoErro } from "../componentes/avisos.js";
import { abrirPainel, fecharPainel } from "../componentes/execucao.js";
import { avisoDosTestes } from "../componentes/verificacao.js";
import { definir, estado, pastaAtual, visaoAtual } from "../estado.js";
import { t } from "../i18n.js";
import { custoIncompleto } from "../nomes.js";
import type { VisaoTask } from "../tipos.js";

/** Quantas perguntas dos agentes esperam você nesta task. */
const perguntasAbertas = (v: VisaoTask): number => v.task.perguntas.filter((p) => p.situacao === "aberta").length;

/** A linha da task na lista do projeto (a da barra lateral e a da Visão geral) fica em dia. */
function porNaLista(v: VisaoTask): void {
  const item = estado.projeto?.tasks.find((x) => x.id === v.task.id);
  const { etapa, pequena, tags } = v.task;
  if (item) Object.assign(item, { etapa, pequena, tags, custo_usd: v.custo_usd, custo_incompleto: custoIncompleto(v.task), perguntas: perguntasAbertas(v) });
}

/** Põe a task na tela. */
export function mostrarTask(visao: VisaoTask): void {
  porNaLista(visao);
  definir({ visao, tela: "task", etapaVista: null });
}

/** Guarda a task nova sem redesenhar, se ela ainda é a aberta. */
export function guardarTask(visao: VisaoTask, pasta: string): void {
  if (estado.projeto?.pasta !== pasta || estado.visao?.task.id !== visao.task.id) return;
  porNaLista(visao);
  definir({ visao }, false);
}

/** Trava os botões enquanto `fazer` roda. Num erro, a tela volta como estava. */
export async function ocupar<T>(titulo: string, fazer: () => Promise<T>): Promise<T> {
  definir({ executando: titulo });
  try {
    const feito = await fazer();
    definir({ executando: null }, false); // quem chamou redesenha com o resultado
    return feito;
  } catch (erro) {
    definir({ executando: null });
    throw erro;
  }
}

/** `ocupar`, com o painel de progresso aberto e o aviso do Windows no fim, se você estiver em outra janela. */
export async function comPainel<T>(titulo: string, quem: string, fazer: () => Promise<T>, aoTerminar: (feito: T) => string, intervir?: () => void): Promise<T> {
  abrirPainel(titulo, intervir);
  try {
    const feito = await ocupar(titulo, fazer);
    avisarNoSistema(quem, aoTerminar(feito));
    return feito;
  } catch (erro) {
    avisarNoSistema(quem, t("{titulo}: falhou. {erro}", { titulo, erro: mensagemDoErro(erro) }));
    throw erro;
  } finally {
    fecharPainel();
  }
}

/**
 * Roda algo da task aberta. O aviso no fim é o de `aviso`, as perguntas que esperam você,
 * como foram os testes do projeto ou "Pronto". Se falhar, recarrega a task: o Rust grava o
 * que aconteceu (custo, histórico) mesmo quando a execução não entrega. Devolve se deu certo.
 */
export async function acompanhar(titulo: string, pedir: () => Promise<VisaoTask>, aviso?: (v: VisaoTask) => Aviso | null, intervir?: () => void): Promise<boolean> {
  const antes = visaoAtual();
  const noFim = (v: VisaoTask) => {
    mostrarTask(v);
    const n = perguntasAbertas(v);
    const esperando = n ? { texto: t("Pronto. {perguntas} pergunta(s) esperando você.", { perguntas: n }), erro: false } : null;
    const r = aviso?.(v) ?? esperando ?? avisoDosTestes(antes, v) ?? { texto: t("Pronto."), erro: false };
    avisar(r.texto, r.erro ? "erro" : "info");
    return `${titulo}. ${r.texto}`;
  };
  try {
    await comPainel(titulo, antes.task.titulo, pedir, noFim, intervir);
    return true;
  } catch (erro) {
    avisarErro(erro);
    await api.abrirTask(pastaAtual(), antes.task.id).then(mostrarTask, avisarErro);
    return false;
  }
}
