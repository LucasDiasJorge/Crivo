/** Os ajustes do projeto, a equipe de agentes, os conceitos e as análises. */

import type { Acao, Papel } from "./task.js";

/** Espelho de `modelo::Ferramenta`. */
export type Ferramenta = "claude_code" | "copilot_cli" | "copilot_vscode";

export interface ConfigAgente {
  ferramenta: Ferramenta;
  modelo: string;
  esforco: string;
  /** A "constituição do agente": artigos só dele (DEV1, QA1…). */
  artigos: string[];
  /** Ids dos conceitos da biblioteca que ele aplica. */
  conceitos: string[];
  /** Outro modelo ou esforço numa ação só (vazio = o do agente). */
  por_acao?: Partial<Record<Acao, ModeloDaAcao>>;
}

export interface ModeloDaAcao {
  modelo: string;
  esforco: string;
}

/** Lint, tipos, formatação: um comando que roda junto dos testes. */
export interface ChecagemDoProjeto {
  nome: string;
  comando: string;
}

/** O QA com o projeto no ar (o app sobe e derruba; navegador opcional). */
export interface QaRodando {
  comando: string;
  url: string;
  navegador: boolean;
  navegador_visivel: boolean;
  espera_segundos: number;
}

export interface FontesDoProjeto {
  jira_quadro: string;
  jira_jql: string;
  github_repositorio: string;
  github_filtro: string;
}

export interface ConfigProjeto {
  versao: number;
  comando_teste: string;
  branch_base: string;
  nota_minima: number;
  limite_diff: number;
  executavel_claude: string;
  executavel_copilot: string;
  fontes: FontesDoProjeto;
  qa_rodando: QaRodando;
  checagens: ChecagemDoProjeto[];
  /** O arquivo OpenAPI do projeto (vazio = não compara). */
  contrato_api: string;
  /** Quanto cada task pode gastar (0 = sem teto). */
  teto_usd: number;
  /** Quantas vezes tentar de novo quando a rede ou o limite de uso caem. */
  tentativas: number;
  /** O que rodar na cópia do código de uma task, logo depois de criada. */
  comando_copia: string;
  /** `Partial<Record<...>>`: um objeto com as chaves de Papel, todas opcionais. */
  equipe: Partial<Record<Papel, ConfigAgente>>;
}

export interface InfoFerramenta {
  id: Ferramenta;
  nome: string;
  descricao: string;
  /** [id, rótulo] dos modelos sugeridos. */
  modelos: [string, string][];
  /** O que ela não garante (vazio = tudo). */
  limites: string;
  instalada: boolean;
}

export interface VisaoAgente {
  papel: Papel;
  nome: string;
  descricao: string;
  ferramentas: string[];
  edita_codigo: boolean;
  config: ConfigAgente;
  skill_personalizada: boolean;
  arquivo_skill: string;
}

export interface Conceito {
  id: string;
  titulo: string;
  fonte: string;
  texto: string;
}

/** Os conceitos do pacote inicial que um agente recebe. */
export interface ItemDoPacote {
  papel: Papel;
  nome: string;
  /** Ids dos conceitos. */
  conceitos: string[];
}

export interface VisaoBiblioteca {
  conceitos: Conceito[];
  /** Exemplos que ainda não estão na sua biblioteca. */
  exemplos: Conceito[];
  /** O pacote inicial: que conceitos cada agente recebe. */
  pacote: ItemDoPacote[];
}

export interface ParteDoPrompt {
  nome: string;
  tokens: number;
}

export interface PromptMontado {
  texto: string;
  tokens: number;
  partes: ParteDoPrompt[];
  conceitos_faltando: string[];
}

export type Analise = "harness" | "regras_de_negocio";

export interface PropostaHarness {
  resumo: string;
  stack: string;
  comandos: { build: string; testar: string; rodar: string; lint: string };
  baseline: {
    comando: string;
    resultado: "passou" | "falhou" | "nao_rodado";
    evidencia: string;
  }[];
  claude_md: string;
  permissoes: { permitir: string[]; negar: string[] };
  protegidos: string[];
  observacoes: string[];
}

export interface RegistroAnalise {
  em: string;
  ferramenta: Ferramenta;
  modelo: string;
  custo_usd: number;
  tokens: number;
  duracao_ms: number;
}

export interface HarnessSalvo {
  proposta: PropostaHarness;
  registro: RegistroAnalise;
  aplicado_em: string;
  aplicado: string[];
}

export interface ResumoRegras {
  em: string;
  titulo: string;
  fluxos: number;
  regras: number;
  atencao_alta: number;
  html: string;
}

export interface VisaoAnalises {
  harness: HarnessSalvo | null;
  regras: ResumoRegras | null;
}

export interface PartesHarness {
  claude_md: boolean;
  permissoes: boolean;
  comando_teste: boolean;
  protegidos: boolean;
}
