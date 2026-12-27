import { t } from "./i18n.js";
/**
 * Espelho, em TypeScript, dos tipos que o Rust manda para a tela.
 *
 * A fonte da verdade é o Rust (`src-tauri/src/modelo.rs` e as structs `Visao*`).
 * Os nomes dos campos são iguais (snake_case) porque o serde grava assim.
 * Mudou um campo lá? Mude aqui também: o compilador do TS aponta onde quebrou.
 */

// --- Enums do Rust viram uniões de strings -----------------------------------

export type Etapa =
  "especificar" | "planejar" | "implementar" | "revisar" | "qa" | "concluida";
export type Papel =
  | "entrevistador"
  | "especificador"
  | "planejador"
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
  | "implementar"
  | "corrigir_verificacao"
  | "revisar"
  | "corrigir_revisao"
  | "qa"
  | "retestar_qa"
  | "corrigir_qa"
  | "memoria"
  | "scripts";
export type Severidade = "bloqueia" | "importante" | "sugestao";

// --- O widget (widget.rs) e o resumo que ele mostra (painel.rs) --------------

export interface SituacaoWidget {
  aberto: boolean;
  sempre_na_frente: boolean;
}

/** O projeto e a task abertos na janela principal. */
export interface ContextoAtual {
  pasta: string | null;
  task_id: string | null;
}

export interface TaskNoPainel {
  id: string;
  titulo: string;
  etapa: Etapa;
  nome_etapa: string;
  indice: number;
  pequena: boolean;
  gate_passou: boolean;
  pendentes: number;
  proxima: string | null;
  custo_usd: number;
  custo_incompleto?: boolean;
  mexida_em: string;
}

export interface LinhaHistorico {
  em: string;
  task: string;
  texto: string;
  tipo: "etapa" | "ia" | "erro" | "revisao" | "qa";
}

export interface ResumoPainel {
  projeto: string;
  pasta: string;
  tasks: TaskNoPainel[];
  concluidas: number;
  executando: string | null;
  ultima_linha: string;
  /** O que o agente está pensando, do mais novo para o mais antigo. Ausente num PC com um Crivo anterior. */
  pensamentos?: string[];
  historico: LinhaHistorico[];
}

/** O outro PC que este Crivo controla (outro_pc.rs). */
/** Uma release mais nova que o app (atualizacao.rs). */
export interface NovaVersao {
  versao: string;
  /** `true` no Windows com o instalador na release: o app baixa e abre. */
  instala: boolean;
}

export interface SituacaoOutroPc {
  endereco: string;
  versao: string;
}

/** O andamento da execução no outro PC (remoto.rs › EstadoDiario). */
export interface EstadoDiario {
  executando: string | null;
  task_id: string;
  linhas: string[];
  erro: string;
  geracao: number;
}

/** Um pedido esperando o chat do Copilot no VS Code (copilot.rs › EsperaVsCode). */
export interface EsperaVsCode {
  pasta: string;
  arquivo_pedido: string;
  arquivo_resposta: string;
  desde: string;
  /** O último problema visto (ex.: resposta sem JSON válido). */
  aviso: string;
  prompt: string;
}

/** Como cada severidade aparece na tela (o id não tem acento; o nome tem). */
export const NOME_SEVERIDADE: Record<Severidade, string> = { bloqueia: "bloqueia", importante: "importante", sugestao: t("sugestão") };
export type DecisaoAchado = "pendente" | "aceito" | "descartado" | "corrigido" | "adiado";
/** O seu ajuste num critério que o QA não aprovou. */
export type AjusteCriterio = "nenhum" | "conferido_a_mao" | "adiado";
/** De onde vem uma pendência: algo de fora ou uma decisão de negócio. */
export type TipoPendencia = "externa" | "negocio";
export type StatusCriterio = "passou" | "falhou" | "nao_testado";
/** A sua marca num critério, na tabela do QA. `nenhuma` = desfazer. */
export type Marca = "passou" | "ressalva" | "nao_passou" | "nenhuma";
/** O que acompanha a marca. `como_rodar: null` deixa os passos que a linha já tinha. */
export interface ProvaDaMarca {
  evidencia: string;
  ressalva: string;
  como_rodar: string | null;
}
export type TipoMemoria = "decisao" | "aprendizado";
/** Espelho de `modelo::Ferramenta`. */
export type Ferramenta = "claude_code" | "copilot_cli" | "copilot_vscode";
export type Nivel = "bloqueia" | "aviso";

// --- Configuração ------------------------------------------------------------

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

// --- Task ----------------------------------------------------------------------

export interface Verificacao {
  comando: string;
  ok: boolean;
  codigo_saida: number | null;
  saida: string;
  em: string;
  duracao_ms: number;
  /** Os testes e cada checagem, quando há checagens. */
  partes?: ParteDaVerificacao[];
}

export interface ParteDaVerificacao {
  nome: string;
  comando: string;
  ok: boolean;
  codigo_saida: number | null;
  duracao_ms: number;
}

/** O tipo da task: diz que seções e que provas a spec pede. */
export type TipoDaTask = "geral" | "bug" | "tela" | "endpoint" | "refatoracao";

export const NOME_TIPO: Record<TipoDaTask, string> = { geral: t("Geral"), bug: t("Bug"), tela: t("Tela"), endpoint: t("Endpoint"), refatoracao: t("Refatoração") };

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

export interface RelatoImplementacao {
  resumo: string;
  arquivos_alterados: string[];
  testes_rodados: string;
  pendencias: string[];
  correcao: boolean;
  em: string;
}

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
  // Ausentes num PC com um Crivo anterior à tabela com marcas.
  /** Sem script: os passos para uma pessoa repetir o teste, um por linha. */
  como_rodar?: string;
  /** Passou, mas quem recebe a entrega precisa saber disto. */
  ressalva?: string;
  /** Como a linha era antes da sua marca. */
  antes_da_marca?: ResultadoCriterio;
}

export interface RodadaQa {
  rodada: number;
  em: string;
  resultados: ResultadoCriterio[];
}

export interface ItemMemoria {
  tipo: TipoMemoria;
  titulo: string;
  texto: string;
  motivo: string;
  /** Em que memória gravar: uma pasta de `VisaoTask.destinos_da_memoria`. Vazio = onde a task mora. */
  destino?: string;
}

/** Outro lugar onde a memória da task pode ser gravada (um workspace ou um projeto). */
export interface DestinoMemoria {
  pasta: string;
  nome: string;
  workspace: boolean;
}

/**
 * União discriminada: o campo `tipo` diz qual das formas é. Depois de um
 * `if (p.tipo === "spec")`, o TypeScript sabe que `p.mudancas` existe.
 * (No Rust é o enum `Proposta` com `#[serde(tag = "tipo")]`.)
 */
export type Proposta =
  | { tipo: "spec"; texto: string; mudancas: string[] }
  | { tipo: "plano"; texto: string }
  | { tipo: "memoria"; itens: ItemMemoria[] };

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

/** O custo da task é só uma parte? (Uma ferramenta que não é o Claude Code não diz quanto gastou.) */
export function custoIncompleto(task: { execucoes: Pick<Execucao, "ferramenta" | "custo_usd">[] }): boolean {
  return task.execucoes.some((e) => (e.ferramenta ?? "claude_code") !== "claude_code" && e.custo_usd === 0);
}

export interface Evento {
  em: string;
  texto: string;
}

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
  // Os campos abaixo faltam ao controlar um PC com um Crivo anterior a eles.
  tipo?: TipoDaTask;
  interrompida?: Interrompida | null;
  /** A task que tem que terminar antes desta ir para o código. */
  depende_de?: string | null;
  copias?: CopiaDoCodigo[];
  /** O que o QA do time devolveu depois da entrega. */
  rejects?: Reject[];
  /** As categorias que você deu a ela. */
  tags?: string[];
  /** Como cada agente chegou à solução, da primeira execução à última. */
  raciocinios?: Raciocinio[];
}

/** Como um agente chegou à solução, para você aprender com ela (regra 7 de skills/_regras.md). */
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

/** O QA do time testou a entrega e devolveu (fluxo.rs › registrar_reject). */
export interface Reject {
  id: string;
  em: string;
  texto: string;
  /** O critério que ele derrubou. */
  criterio: string;
  /** A rodada de QA em que ele entrou. */
  rodada: number;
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

// --- Jira e GitHub ---------------------------------------------------------------------

export type OrigemExterna = "jira" | "github";

export interface VinculoExterno {
  origem: OrigemExterna;
  chave: string;
  url: string;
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

export interface ConfigIntegracoes {
  jira_url: string;
  jira_autenticacao: "bearer" | "basico";
  jira_email: string;
  intervalo_segundos: number;
}

export interface VisaoIntegracoes {
  config: ConfigIntegracoes;
  jira_token_guardado: boolean;
  github: string;
  github_pronto: boolean;
}

export interface ItemExterno {
  origem: OrigemExterna;
  chave: string;
  titulo: string;
  estado: string;
  tipo: string;
  responsavel: string;
  etiquetas: string[];
  atualizado_em: string;
  url: string;
  descricao: string;
}

/** Um item da Entrada: o item + a task que já nasceu dele + se mudou. */
export interface ItemDaEntrada extends ItemExterno {
  task_id: string | null;
  mudou: boolean;
}

export interface VisaoEntrada {
  pasta: string;
  itens: ItemDaEntrada[];
  erros: string[];
  atualizado_em: string;
  configurada: boolean;
  intervalo_segundos: number;
}

export interface ProjetoDaTask {
  pasta: string;
  /** O que ele é na task (ex.: "API do backend"). */
  papel: string;
}

export interface VisaoProjetoDaTask {
  pasta: string;
  nome: string;
  papel: string;
  existe: boolean;
  branch: string | null;
  diff_estatistica: string;
  comando_teste: string;
}

export interface TaskDeOutroProjeto {
  projeto_pasta: string;
  projeto_nome: string;
  id: string;
  titulo: string;
  etapa: Etapa;
  pequena: boolean;
  papel: string;
  tags?: string[];
  criada_em?: string;
  custo_usd?: number;
  custo_incompleto?: boolean;
  perguntas?: number;
}

// --- Visões montadas pelo Rust ---------------------------------------------------

export interface Criterio {
  id: string;
  texto: string;
  /** Como você quer que ele seja provado. */
  prova?: Prova;
}

/** `livre` = o QA escolhe. */
export type Prova = "livre" | "comando" | "http" | "tela" | "playwright";

export const NOME_PROVA: Record<Prova, string> = {
  livre: t("o QA escolhe"),
  comando: t("comando"),
  http: "HTTP",
  tela: t("tela"),
  playwright: "Playwright",
};

export interface CriterioEmCampos {
  dado: string;
  quando: string;
  entao: string;
  prova: Prova;
}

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

export interface VisaoTask {
  task: Task;
  spec_md: string;
  criterios: Criterio[];
  gate: Gate;
  custo_usd: number;
  tokens: number;
  branch: string | null;
  diff_estatistica: string;
  comando_teste: string;
  ambiente: NomeVariavel[];
  dados: ArquivoDado[];
  projetos: VisaoProjetoDaTask[];
  /** Ausente ao controlar outro PC com um Crivo anterior aos workspaces. */
  destinos_da_memoria?: DestinoMemoria[];
  /** Em Revisar: os erros desta task que já se repetiram em outras. */
  erros_repetidos?: ErroRepetido[];
  /** Do Implementar ao QA: a última execução que mudou o código (voltar_atras.rs). */
  voltar_atras?: { acao: Acao; em: string; desfeito: boolean; total: number; arquivos: string[] } | null;
  /** Quanto a task pode gastar (0 = sem teto). */
  teto_usd?: number;
  /** Os nomes das checagens que rodam junto dos testes. */
  checagens?: string[];
  /** As tasks que esperam esta terminar. */
  partes_seguintes?: { id: string; titulo: string; etapa: Etapa }[];
  branch_sugerida?: string;
  branch_base?: string;
  // Ausentes num PC com um Crivo anterior a elas.
  /** O que mudou no código, em todos os projetos da task (o `diff_estatistica`, arquivo por arquivo). */
  mudancas?: ListaDiff;
  /** O comando que roda à mão o script de cada critério do último QA, e em que pasta. */
  comandos_qa?: Record<string, string>;
  pasta_dos_testes?: string;
  /** O reinício que ainda dá para desfazer (reinicio.rs). */
  reinicio?: { em: string; etapa: Etapa; codigo: boolean } | null;
  /** O que "Reiniciar" pode devolver do código. */
  codigo_inicial?: { total: number; arquivos: string[] } | null;
}

/** Uma parte de uma task dividida: a primeira continua na própria task. */
export interface ParteDaTask {
  titulo: string;
  criterios: string[];
}

/** Os testes do QA levados para o projeto (exportar.rs). */
export interface Exportados {
  pasta: string;
  arquivos: string[];
  comando: string;
}

// --- Cópia de segurança da .memoria (copia_da_memoria.rs) --------------------------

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

// --- Avisos no Slack ou no Teams (avisos.rs) ----------------------------------------

export interface ConfigAvisos {
  perguntas: boolean;
  falhas: boolean;
  fins: boolean;
  /** Só com o Crivo fora da frente. */
  so_longe: boolean;
}

export interface VisaoAvisos {
  config: ConfigAvisos;
  /** "Slack" ou "Teams", se há um endereço guardado (ele nunca volta para a tela). */
  canal: string | null;
  ultimo_erro: string;
}

/** Um erro que já apareceu em várias tasks, com o artigo que o evitaria (erros_repetidos.rs). */
export interface ErroRepetido {
  tipo: string;
  regra: string;
  casos: { task: string; titulo: string; problema: string }[];
}

// --- Ferramentas de IA ------------------------------------------------------------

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

// --- Biblioteca de conceitos e prompt de cada agente ---------------------------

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

// --- Acesso pelo celular ----------------------------------------------------------

export interface SituacaoRemoto {
  ligado: boolean;
  /** Ex.: 192.168.0.12:7420 (o que se digita no celular). */
  endereco: string;
  codigo: string;
  aviso: string;
  /** QR code (SVG em data URI) com endereço e código: o celular lê e conecta. */
  qr: string;
}

/** O que o Rust avisa à janela quando algo acontece pelo celular. */
/** Um celular com "Manter conectado" (aparelhos.rs › AparelhoNaTela). */
export interface AparelhoConectado {
  id: string;
  nome: string;
  criado_em: string;
  usado_em: string;
}

export interface EventoRemoto {
  /** "aparelhos": um celular ficou conectado ou foi esquecido. */
  tipo: "inicio" | "fim" | "mudou" | "apagada" | "desligado" | "aparelhos";
  titulo?: string;
  task_id?: string;
  erro?: string;
}

// --- Constituição, ambiente e dados de teste ---------------------------------------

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
  anexos?: Anexo[];
  /** O que vem dos workspaces do projeto e também vale aqui. */
  herdados?: { workspace: string; artigos: string[]; protegidos: string[] }[];
  erros_repetidos?: ErroRepetido[];
}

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
  custo_incompleto?: boolean;
  /** Perguntas dos agentes esperando a sua resposta. */
  perguntas: number;
  /** Sem a etapa Planejar. */
  pequena: boolean;
  tags?: string[];
}

/** Um projeto ou workspace que o app conhece (projeto.rs › indice). */
export interface ProjetoConhecido {
  nome: string;
  pasta: string;
  workspace: boolean;
  /** Os workspaces de que ele faz parte, com o papel dele em cada um. */
  workspaces?: { nome: string; papel: string }[];
}

/** Tudo aonde o Ctrl+K leva. */
export interface IndiceDaBusca {
  projetos: ProjetoConhecido[];
  tasks: { pasta: string; id: string; titulo: string; etapa: Etapa; tags?: string[] }[];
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
  config_ilegivel?: ConfigIlegivel | null;
  decisoes: number;
  a_criar: string[];
  /** Tasks de outros projetos que também mexem neste. */
  tasks_de_outros: TaskDeOutroProjeto[];
  /** Arquivos da .memoria que já estão no Git (commitados antes do .gitignore). */
  memoria_no_git: string[];
  /** Preenchido quando o que está aberto é um workspace (workspace.rs). */
  workspace?: ResumoWorkspace | null;
  /** Os workspaces de que este projeto faz parte. */
  workspaces?: { nome: string; pasta: string }[];
}

// --- Workspaces -----------------------------------------------------------------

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

// --- Dados fixos da tela -----------------------------------------------------------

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

// --- Análises do projeto (analises.rs) --------------------------------------------------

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
  do_agente?: boolean;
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
