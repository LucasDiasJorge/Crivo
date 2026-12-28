/** O que o Crivo fala com o resto: Jira, GitHub, avisos, celular, widget e outro PC. */

import type { Etapa, OrigemExterna } from "./task.js";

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
  /** Dá para procurar no Jira inteiro ou no repositório, mesmo sem fonte no projeto. */
  procura: boolean;
  intervalo_segundos: number;
}

/** O que a pesquisa achou fora da Entrada (entrada.rs › Achados). */
export interface Achados {
  itens: ItemDaEntrada[];
  erros: string[];
}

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

export interface SituacaoRemoto {
  ligado: boolean;
  /** Ex.: 192.168.0.12:7420 (o que se digita no celular). */
  endereco: string;
  codigo: string;
  aviso: string;
  /** QR code (SVG em data URI) com endereço e código: o celular lê e conecta. */
  qr: string;
}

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
  custo_incompleto: boolean;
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
  /** O que o agente está pensando, do mais novo para o mais antigo. */
  pensamentos: string[];
  historico: LinhaHistorico[];
}

/** Uma release mais nova que o app (atualizacao.rs). */
export interface NovaVersao {
  versao: string;
  /** `true` no Windows com o instalador na release: o app baixa e abre. */
  instala: boolean;
}

export interface SituacaoOutroPc {
  endereco: string;
}

/** O andamento da execução no outro PC (diario.rs › EstadoDiario). */
export interface EstadoDiario {
  executando: string | null;
  task_id: string;
  linhas: string[];
  erro: string;
  geracao: number;
}

/** Um pedido esperando o chat do Copilot no VS Code (copilot/ › EsperaVsCode). */
export interface EsperaVsCode {
  pasta: string;
  arquivo_pedido: string;
  arquivo_resposta: string;
  desde: string;
  /** O último problema visto (ex.: resposta sem JSON válido). */
  aviso: string;
  prompt: string;
}
