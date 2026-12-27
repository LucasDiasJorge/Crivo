/** O projeto aberto, os workspaces e o que há em cada um. */

import type { ConfigProjeto } from "./equipe.js";
import type { Etapa, ProjetoDaTask } from "./task.js";
import type { ErroRepetido } from "./visao.js";

export interface ArquivoContexto {
  caminho: string;
  descricao: string;
  existe: boolean;
  linhas: number;
}

export interface ItemTask {
  id: string;
  titulo: string;
  etapa: Etapa;
  criada_em: string;
  custo_usd: number;
  /** Alguma execução foi por uma ferramenta que não diz quanto custou (o Copilot). */
  custo_incompleto: boolean;
  /** Perguntas dos agentes esperando a sua resposta. */
  perguntas: number;
  /** Sem a etapa Planejar. */
  pequena: boolean;
  tags: string[];
}

/** Uma task que mora em outro projeto (ou num workspace) e também mexe neste. */
export interface TaskDeOutroProjeto extends ItemTask {
  projeto_pasta: string;
  projeto_nome: string;
  papel: string;
}

/** Por que o projeto.json não pôde ser lido (armazem.rs). */
export interface ConfigIlegivel {
  /** Linha e coluna do erro (0 = o arquivo nem é um texto que dê para ler). */
  linha: number;
  coluna: number;
  /** O erro como o Rust o descreve, em inglês. */
  detalhe: string;
}

export interface ResumoProjeto {
  nome: string;
  pasta: string;
  preparado: boolean;
  repositorio_git: boolean;
  branch: string | null;
  arquivos_contexto: ArquivoContexto[];
  tasks: ItemTask[];
  config: ConfigProjeto;
  /** O projeto.json tem um erro e não foi lido: a `config` acima é a padrão. */
  config_ilegivel: ConfigIlegivel | null;
  decisoes: number;
  a_criar: string[];
  /** Tasks de outros projetos que também mexem neste. */
  tasks_de_outros: TaskDeOutroProjeto[];
  /** Arquivos da .memoria que já estão no Git (commitados antes do .gitignore). */
  memoria_no_git: string[];
  /** Preenchido quando o que está aberto é um workspace (workspace.rs). */
  workspace: ResumoWorkspace | null;
  /** Os workspaces de que este projeto faz parte. */
  workspaces: { nome: string; pasta: string }[];
}

/** Um projeto ou workspace que o app conhece (projeto.rs › indice). */
export interface ProjetoConhecido {
  nome: string;
  pasta: string;
  workspace: boolean;
  /** Os workspaces de que ele faz parte, com o papel dele em cada um. */
  workspaces: { nome: string; papel: string }[];
}

/** Tudo aonde o Ctrl+K leva. */
export interface IndiceDaBusca {
  projetos: ProjetoConhecido[];
  tasks: { pasta: string; id: string; titulo: string; etapa: Etapa; tags?: string[] }[];
}

/** O que um workspace tem a mais que um projeto: os projetos dele. */
export interface ResumoWorkspace {
  projetos: ProjetoDoWorkspace[];
  /** O `.code-workspace` gerado para o VS Code. */
  arquivo_vscode: string;
}

export interface ProjetoDoWorkspace {
  pasta: string;
  nome: string;
  papel: string;
  /** A pasta ainda existe neste PC? */
  existe: boolean;
  preparado: boolean;
  branch: string | null;
  tasks: ItemTask[];
}

/** Um workspace na lista do Início. */
export interface ItemWorkspace {
  nome: string;
  pasta: string;
  projetos: string[];
  tasks_em_andamento: number;
}

/** O que veio de um `.code-workspace` (para conferir antes de criar). */
export interface WorkspaceImportado {
  nome: string;
  projetos: ProjetoDaTask[];
  ignoradas: string[];
}

/** Variável de ambiente sem o valor (vem na VisaoTask). */
export interface NomeVariavel {
  nome: string;
  segredo: boolean;
  da_task: boolean;
}

/** Variável com o valor (só na tela de Ambiente, para editar). */
export interface Variavel {
  nome: string;
  valor: string;
  segredo: boolean;
}

export interface ArquivoDado {
  caminho: string;
  bytes: number;
  da_task: boolean;
}

export interface VisaoAmbiente {
  texto: string;
  variaveis: Variavel[];
  erros: string[];
  herdadas: string[];
  dados: ArquivoDado[];
}

export interface ArtigoFixo {
  id: string;
  texto: string;
  garantido: boolean;
}

/** Um arquivo anexado à Constituição (anexos.rs). */
export interface Anexo {
  nome: string;
  caminho: string;
  bytes: number;
  /** Quando consultar: vai no prompt, ao lado do caminho. */
  descricao: string;
}

export interface VisaoConstituicao {
  texto: string;
  existe: boolean;
  fixos: ArtigoFixo[];
  artigos: string[];
  protegidos: string[];
  /** Ausente ao controlar outro PC com um Crivo anterior aos anexos. */
  anexos: Anexo[];
  /** O que vem dos workspaces do projeto e também vale aqui. */
  herdados: { workspace: string; artigos: string[]; protegidos: string[] }[];
  erros_repetidos: ErroRepetido[];
}

export type SituacaoAtualizacao = "atualizado" | "em_dia" | "pendente" | "conflito" | "falhou";

export type CorDoRepositorio = "verde" | "amarelo" | "vermelho" | "cinza";

/** Um repositório em relação à branch principal do remoto (sincronizar.rs). */
export interface SituacaoDoRepositorio {
  nome: string;
  pasta: string;
  /** O caminho a partir da pasta aberta ("" se é ela mesma). */
  dentro: string;
  branch: string;
  principal: string;
  cor: CorDoRepositorio;
  /** Quantos commits da principal faltam aqui. */
  atras: number;
  detalhe: string;
}

/** O que "Atualizar com a principal" fez em um projeto (sincronizar.rs). */
export interface ProjetoAtualizado {
  nome: string;
  pasta: string;
  branch: string;
  /** A principal usada, com o remoto ("origin/main"). */
  principal: string;
  situacao: SituacaoAtualizacao;
  commits: number;
  detalhe: string;
  /** Os arquivos em conflito. */
  arquivos: string[];
}

export interface ConfigCopia {
  /** Onde as cópias ficam (vazio = desligado). */
  pasta: string;
  /** Uma por dia, ao abrir o projeto. */
  automatica: boolean;
}

export interface VisaoCopias {
  config: ConfigCopia;
  /** As deste projeto, da mais nova para a mais antiga. */
  copias: { arquivo: string; em: string; bytes: number }[];
}
