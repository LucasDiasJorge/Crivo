/** A task e o que acontece nela (src-tauri/src/modelo/). */

import type { Ferramenta } from "./equipe.js";

export type Etapa =
  "especificar" | "planejar" | "implementar" | "revisar" | "qa" | "concluida";

export type Papel =
  | "entrevistador"
  | "especificador"
  | "planejador"
  | "conferente"
  | "desenvolvedor"
  | "revisor"
  | "qa"
  | "arquivista"
  | "roteirista"
  | "harness"
  | "analista";

export type Acao =
  | "perguntar"
  | "especificar"
  | "planejar"
  | "atualizar"
  | "implementar"
  | "corrigir_verificacao"
  | "revisar"
  | "corrigir_revisao"
  | "qa"
  | "retestar_qa"
  | "corrigir_qa"
  | "memoria"
  | "scripts";

/** O tipo da task: diz que seções e que provas a spec pede. */
export type TipoDaTask = "geral" | "bug" | "tela" | "endpoint" | "refatoracao";

export interface Task {
  id: string;
  titulo: string;
  criada_em: string;
  etapa: Etapa;
  plano_aprovado: boolean;
  codigo_alterado_em: string | null;
  verificacao: Verificacao | null;
  implementacao: RelatoImplementacao | null;
  revisoes: Revisao[];
  qa: RodadaQa[];
  proposta: Proposta | null;
  execucoes: Execucao[];
  historico: Evento[];
  /** Os outros projetos desta task (o principal é o que tem a .memoria). */
  projetos: ProjetoDaTask[];
  /** A task do Jira ou a issue do GitHub de onde esta nasceu. */
  origem: VinculoExterno | null;
  pendencias: Pendencia[];
  notas: Nota[];
  /** O que os agentes perguntaram sobre o escopo (Q1, Q2…). */
  perguntas: Pergunta[];
  /** O que o Entrevistador entendeu da task ("" se ainda não rodou). */
  entendimento: string;
  /** Os scripts que você pediu no fim da task. */
  scripts: ScriptDaTask[];
  /** Um ajuste de poucas linhas: spec curta e sem a etapa Planejar. */
  pequena: boolean;
  tipo: TipoDaTask;
  interrompida: Interrompida | null;
  /** A task que tem que terminar antes desta ir para o código. */
  depende_de: string | null;
  copias: CopiaDoCodigo[];
  /** O que o QA do time devolveu depois da entrega. */
  rejects: Reject[];
  /** As categorias que você deu a ela. */
  tags: string[];
  /** Como cada agente chegou à solução, da primeira execução à última. */
  raciocinios: Raciocinio[];
}

/** Uma execução que não terminou: a próxima da mesma ação continua dela. */
export interface Interrompida {
  acao: Acao;
  em: string;
  motivo: string;
  passos: string[];
  arquivos: string[];
}

/** O código de um projeto da task numa pasta só dela (copia.rs). */
export interface CopiaDoCodigo {
  projeto: string;
  pasta: string;
  raiz: string;
  branch: string;
}

export interface ProjetoDaTask {
  pasta: string;
  /** O que ele é na task (ex.: "API do backend"). */
  papel: string;
}

export type OrigemExterna = "jira" | "github";

export interface VinculoExterno {
  origem: OrigemExterna;
  chave: string;
  url: string;
}

export interface Execucao {
  papel: Papel;
  ferramenta: Ferramenta;
  acao: string;
  em: string;
  modelo: string;
  ok: boolean;
  custo_usd: number;
  tokens_entrada: number;
  tokens_saida: number;
  duracao_ms: number;
  erro: string;
}

export interface Evento {
  em: string;
  texto: string;
}

export interface Verificacao {
  comando: string;
  ok: boolean;
  codigo_saida: number | null;
  saida: string;
  em: string;
  duracao_ms: number;
  /** Os testes e cada checagem, quando há checagens. */
  partes: ParteDaVerificacao[];
}

export interface ParteDaVerificacao {
  nome: string;
  comando: string;
  ok: boolean;
  codigo_saida: number | null;
  duracao_ms: number;
}

export interface RelatoImplementacao {
  resumo: string;
  arquivos_alterados: string[];
  testes_rodados: string;
  pendencias: string[];
  correcao: boolean;
  /** Não é o relato do Desenvolvedor: é o que o Conferente leu no código que a branch já tinha. */
  da_branch: boolean;
  em: string;
}

export type Severidade = "bloqueia" | "importante" | "sugestao";

export type DecisaoAchado = "pendente" | "aceito" | "descartado" | "corrigido" | "adiado";

export interface Achado {
  id: string;
  severidade: Severidade;
  arquivo: string;
  linha: number | null;
  problema: string;
  cenario: string;
  sugestao: string;
  regra: string;
  /** A classe do erro ("" se só faz sentido nesta task) e a regra que o evitaria. */
  tipo: string;
  licao: string;
  decisao: DecisaoAchado;
  motivo_descarte: string;
  /** Sua dica para a correção (vai para o Desenvolvedor). */
  orientacao: string;
}

export interface Revisao {
  rodada: number;
  em: string;
  nota: number;
  resumo: string;
  achados: Achado[];
}

export type StatusCriterio = "passou" | "falhou" | "nao_testado";

/** O seu ajuste num critério que o QA não aprovou. */
export type AjusteCriterio = "nenhum" | "conferido_a_mao" | "adiado";

/** A sua marca num critério, na tabela do QA. `nenhuma` = desfazer. */
export type Marca = "passou" | "ressalva" | "nao_passou" | "nenhuma";

/** O que acompanha a marca. `como_rodar: null` deixa os passos que a linha já tinha. */
export interface ProvaDaMarca {
  evidencia: string;
  ressalva: string;
  como_rodar: string | null;
}

export interface ResultadoCriterio {
  id: string;
  criterio: string;
  status: StatusCriterio;
  como: string;
  evidencia: string;
  observacao: string;
  /** O script que decidiu o resultado (`ca-01.mjs`, em `.memoria/tasks/<id>/testes/`). Vazio = testado de outro jeito. */
  script: string;
  orientacao: string;
  ajuste: AjusteCriterio;
  /** A sua prova (conferido à mão) ou o motivo (adiado). */
  nota_ajuste: string;
  /** Sem script: os passos para uma pessoa repetir o teste, um por linha. */
  como_rodar: string;
  /** Passou, mas quem recebe a entrega precisa saber disto. */
  ressalva: string;
  /** Como a linha era antes da sua marca. */
  antes_da_marca?: ResultadoCriterio;
}

export interface RodadaQa {
  rodada: number;
  em: string;
  resultados: ResultadoCriterio[];
}

/** O QA do time testou a entrega e devolveu (fluxo/criterios.rs › registrar_reject). */
export interface Reject {
  id: string;
  em: string;
  texto: string;
  /** O critério que ele derrubou. */
  criterio: string;
  /** A rodada de QA em que ele entrou. */
  rodada: number;
}

/** Uma dúvida de escopo que um agente mandou para você. */
export interface Pergunta {
  id: string;
  papel: Papel;
  etapa: Etapa;
  texto: string;
  /** O que muda na entrega conforme a resposta. */
  motivo: string;
  /** Respostas prontas, a recomendada primeiro. */
  opcoes: string[];
  situacao: "aberta" | "respondida" | "delegada";
  resposta: string;
  criada_em: string;
  respondida_em: string | null;
}

/** A sua resposta (`delegar`: o agente decide, e `resposta` é ignorada). */
export interface RespostaPergunta {
  id: string;
  resposta: string;
  delegar: boolean;
}

/** Como um agente chegou à solução, para você aprender com ela (regra 7 de skills/_estudo.md). */
export interface Raciocinio {
  em: string;
  papel: Papel;
  /** Ex.: `corrigir_qa`. */
  acao: string;
  /** A etapa em que ele aparece. */
  etapa: Etapa;
  /** Para você pensar antes de ver o resto. */
  pergunta: string;
  problema: string;
  caminho: string[];
  alternativas: { opcao: string; por_que_nao: string }[];
  solucao: string;
  estudar: { conceito: string; onde: string }[];
}

/** De onde vem uma pendência: algo de fora ou uma decisão de negócio. */
export type TipoPendencia = "externa" | "negocio";

/** Algo que ficou para depois sem travar a task (P1, P2…). */
export interface Pendencia {
  id: string;
  tipo: TipoPendencia;
  texto: string;
  /** "R1-03", "CA-02", "gate:<checagem>" ou "" (avulsa). */
  refere: string;
  etapa: Etapa;
  criada_em: string;
  resolvida_em: string | null;
  resolucao: string;
}

/** Uma intervenção sua no meio da task (N1, N2…). */
export interface Nota {
  id: string;
  em: string;
  etapa: Etapa;
  texto: string;
  na_spec: boolean;
  ativa: boolean;
}

/**
 * União discriminada: o campo `tipo` diz qual das formas é. Depois de um
 * `if (p.tipo === "spec")`, o TypeScript sabe que `p.mudancas` existe.
 * (No Rust é o enum `Proposta` com `#[serde(tag = "tipo")]`.)
 */
export type Proposta =
  | { tipo: "spec"; texto: string; mudancas: string[] }
  | { tipo: "plano"; texto: string }
  | ({ tipo: "progresso" } & ProgressoDaBranch)
  | { tipo: "memoria"; itens: ItemMemoria[] };

/** A task em dia com o código que a branch já tem: a spec com o plano e a situação de cada critério. */
export interface ProgressoDaBranch {
  texto: string;
  mudancas: string[];
  resumo: string;
  criterios: CriterioNoCodigo[];
}

export interface CriterioNoCodigo {
  id: string;
  criterio: string;
  situacao: "feito" | "parcial" | "falta";
  onde: string;
  falta: string;
}

export type TipoMemoria = "decisao" | "aprendizado";

export interface ItemMemoria {
  tipo: TipoMemoria;
  titulo: string;
  texto: string;
  motivo: string;
  /** Em que memória gravar: uma pasta de `VisaoTask.destinos_da_memoria`. Vazio = onde a task mora. */
  destino: string;
}

/** Um script que o Roteirista escreveu a seu pedido (scripts_da_task.rs). */
export interface ScriptDaTask {
  nome: string;
  titulo: string;
  descricao: string;
  arquivo: string;
  argumentos: ArgumentoScript[];
  /** Os nomes das variáveis de ambiente que ele lê. */
  variaveis: string[];
  observacao: string;
  /** Sabe mostrar o que faria, sem mudar nada? */
  simula: boolean;
  /** Por que ele não roda ("" se está certo). */
  problema: string;
  criado_em: string;
  ultima: ExecucaoScript | null;
}

export interface ArgumentoScript {
  nome: string;
  descricao: string;
  tipo: "texto" | "numero" | "sim_nao" | "escolha";
  opcoes: string[];
  padrao: string;
  obrigatorio: boolean;
}

export interface ExecucaoScript {
  em: string;
  simulacao: boolean;
  valores: Record<string, string>;
  ok: boolean;
  parada: boolean;
  codigo_saida: number | null;
  saida: string;
  duracao_ms: number;
}
