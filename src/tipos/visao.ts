/** A task como a tela a recebe, com o gate e o que se pode fazer (fluxo/visao.rs, gates/). */

import type { ArquivoDado, NomeVariavel } from "./projeto.js";
import type { Acao, Etapa, Task } from "./task.js";

export type Nivel = "bloqueia" | "aviso";

export interface Checagem {
  descricao: string;
  ok: boolean;
  nivel: Nivel;
  detalhe: string;
  /** A pendência que deixou esta checagem de travar. */
  pendencia: string | null;
}

export interface Gate {
  etapa: Etapa;
  passou: boolean;
  checagens: Checagem[];
  /** Os testes do projeto travam: não rodaram, falharam ou são de antes da última mudança. */
  falta_verificar: boolean;
  /** O código mudou depois da última verificação, tenha ela passado ou não. */
  verificacao_velha: boolean;
  /** O código mudou depois do último QA. */
  qa_velho: boolean;
}

/** `livre` = o QA escolhe. */
export type Prova = "livre" | "comando" | "http" | "tela" | "playwright";

export interface Criterio {
  id: string;
  texto: string;
  /** Como você quer que ele seja provado. */
  prova: Prova;
}

export interface CriterioEmCampos {
  dado: string;
  quando: string;
  entao: string;
  prova: Prova;
}

/** Uma parte de uma task dividida: a primeira continua na própria task. */
export interface ParteDaTask {
  titulo: string;
  criterios: string[];
}

export interface VisaoProjetoDaTask {
  pasta: string;
  nome: string;
  papel: string;
  existe: boolean;
  branch: string | null;
  comando_teste: string;
}

/** Outro lugar onde a memória da task pode ser gravada (um workspace ou um projeto). */
export interface DestinoMemoria {
  pasta: string;
  nome: string;
  workspace: boolean;
}

/** Um erro que já apareceu em várias tasks, com o artigo que o evitaria (erros_repetidos.rs). */
export interface ErroRepetido {
  tipo: string;
  regra: string;
  casos: { task: string; titulo: string; problema: string }[];
}

/** Os testes do QA levados para o projeto (exportar.rs). */
export interface Exportados {
  pasta: string;
  arquivos: string[];
  comando: string;
}

/** Um arquivo que veio da task do Jira ou da issue (anexos_da_task.rs). */
export interface AnexoDaTask {
  nome: string;
  caminho: string;
  bytes: number;
  /** Os agentes conseguem ler? */
  legivel: boolean;
}

export interface AnexosDaTask {
  arquivos: AnexoDaTask[];
  /** `null`: ainda não buscou. */
  buscados_em: string | null;
  /** O que não veio na última busca, e por quê. */
  faltam: { nome: string; motivo: string }[];
}

export interface VisaoTask {
  task: Task;
  spec_md: string;
  criterios: Criterio[];
  gate: Gate;
  custo_usd: number;
  tokens: number;
  branch: string | null;
  comando_teste: string;
  ambiente: NomeVariavel[];
  dados: ArquivoDado[];
  /** Os que vieram da task do Jira ou da issue. */
  anexos: AnexosDaTask;
  projetos: VisaoProjetoDaTask[];
  destinos_da_memoria: DestinoMemoria[];
  /** Em Revisar: os erros desta task que já se repetiram em outras. */
  erros_repetidos: ErroRepetido[];
  /** Do Implementar ao QA: a última execução que mudou o código (voltar_atras/). */
  voltar_atras: { acao: Acao; em: string; desfeito: boolean; total: number; arquivos: string[] } | null;
  /** Quanto a task pode gastar (0 = sem teto). */
  teto_usd: number;
  /** Os nomes das checagens que rodam junto dos testes. */
  checagens: string[];
  /** As tasks que esperam esta terminar. */
  partes_seguintes: { id: string; titulo: string; etapa: Etapa }[];
  branch_sugerida: string;
  branch_base: string;
  /** O que mudou no código, em todos os projetos da task, arquivo por arquivo. */
  mudancas: ListaDiff;
  /** Enquanto ninguém implementou pelo app: quantos arquivos a branch já mudou. */
  arquivos_na_branch: number;
  /** O comando que roda à mão o script de cada critério do último QA, e em que pasta. */
  comandos_qa: Record<string, string>;
  pasta_dos_testes: string;
  /** O reinício que ainda dá para desfazer (reinicio.rs). */
  reinicio: { em: string; etapa: Etapa; codigo: boolean } | null;
  /** O que "Reiniciar" pode devolver do código. */
  codigo_inicial: { total: number; arquivos: string[] } | null;
}

/** Um arquivo mudado, na lista do painel do diff (diff.rs). */
export interface ArquivoMudado {
  /** A pasta e o nome do projeto dele (uma task pode ter vários). */
  projeto: string;
  projeto_nome: string;
  caminho: string;
  situacao: "novo" | "alterado" | "apagado";
  mais: number;
  menos: number;
  /** Só na lista da task: foi o Desenvolvedor que mudou. */
  do_agente: boolean;
}

export interface ListaDiff {
  arquivos: ArquivoMudado[];
  /** Quantos ficaram de fora por passar do limite. */
  omitidos: number;
}

/** Os dois lados de um arquivo. Com `aviso`, não há texto para comparar. */
export interface ConteudoDiff {
  antes: string;
  depois: string;
  aviso: string;
}
