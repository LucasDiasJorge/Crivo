/**
 * A ponte do celular com o Crivo do PC.
 *
 * Dois caminhos, conforme onde a tela está rodando:
 * - **no app Android** (`window.__TAURI__` existe): `invoke` nos comandos do Rust
 *   do celular (mobile/src-tauri/src/lib.rs), que fazem o HTTP até o PC;
 * - **num navegador** (para testar no PC, ou abrir no celular sem instalar):
 *   `fetch` direto no PC, com a conexão guardada no localStorage.
 *
 * Os comandos têm os mesmos nomes e argumentos do app de mesa (src/api.ts);
 * o PC só aceita a lista fechada de src-tauri/src/remoto.rs › despachar.
 */

import type {
  Acao,
  AjusteCriterio,
  DecisaoAchado,
  Etapa,
  ItemExterno,
  ItemMemoria,
  ItemWorkspace,
  Marca,
  ProvaDaMarca,
  RespostaPergunta,
  ResumoProjeto,
  TipoPendencia,
  VisaoAnalises,
  VisaoConstituicao,
  VisaoEntrada,
  VisaoAgente,
  VisaoTask,
} from "../../src/tipos.js";
import { t } from "../../src/i18n.js";

/** A aparência do PC (aparencia.rs): o celular fica igual. */
export interface AparenciaPc {
  tema: "preto_branco" | "minimo_plus" | "vidro" | "aurora";
  modo: "sistema" | "claro" | "escuro";
  efeito: string;
  /** O idioma do PC: o celular usa o mesmo. */
  idioma?: "pt" | "en" | "es" | "de";
}

export interface Conexao {
  endereco: string;
  /** O código de pareamento ou, com `manter`, o token deste aparelho (cliente.rs › Conexao). */
  codigo: string;
  /** "Manter conectado". */
  manter?: boolean;
}

/** O diário das execuções no PC (remoto.rs › EstadoDiario). */
export interface EstadoDiario {
  executando: string | null;
  task_id: string;
  linhas: string[];
  erro: string;
  geracao: number;
}

const CHAVE_NAVEGADOR = "crivo-conexao";

/** O que o PC responde quando o código não confere (remoto.rs, status 401). */
const CODIGO_RECUSADO = "Código de pareamento errado."; // a mensagem do PC, em português: não traduzir
/** O que o PC responde quando o token de "Manter conectado" foi apagado lá (Desconectar). */
const TOKEN_RECUSADO = "Este aparelho foi desconectado no PC."; // idem: não traduzir

/** O que fazer quando o PC recusa o código guardado (main.ts registra: volta para Conectar). */
let aoRecusarCodigo: () => void = () => {};

export function quandoRecusarCodigo(acao: () => void): void {
  aoRecusarCodigo = acao;
}

/**
 * Toda chamada depois de conectado passa por aqui. O código muda sempre que o PC
 * liga o acesso de novo (ou o Crivo de lá é reaberto): o código guardado deixa
 * de valer e o app volta sozinho para a tela de conectar.
 */
async function comCodigoValido<T>(chamada: Promise<T>): Promise<T> {
  try {
    return await chamada;
  } catch (erro) {
    if (erro instanceof Error && erro.message === CODIGO_RECUSADO) {
      aoRecusarCodigo();
      throw new Error(t("O PC tem um código novo (o acesso foi religado lá). Leia o QR code de novo ou digite o código."));
    }
    if (erro instanceof Error && erro.message === TOKEN_RECUSADO) {
      aoRecusarCodigo();
      throw new Error(t("Este celular foi desconectado no PC. Conecte de novo."));
    }
    throw erro;
  }
}

function noApp(): boolean {
  return Boolean(window.__TAURI__);
}

async function invocar<T>(comando: string, argumentos: Record<string, unknown> = {}): Promise<T> {
  try {
    return await window.__TAURI__!.core.invoke<T>(comando, argumentos);
  } catch (erro) {
    throw new Error(String(erro));
  }
}

// --- Modo navegador ------------------------------------------------------------

function conexaoDoNavegador(): Conexao | null {
  const texto = localStorage.getItem(CHAVE_NAVEGADOR);
  return texto ? (JSON.parse(texto) as Conexao) : null;
}

/** "192.168.0.12" → "http://192.168.0.12:7420" (igual a cliente.rs). */
function base(c: Conexao): string {
  const e = c.endereco.trim().replace(/^http:\/\//, "").replace(/\/+$/, "");
  return `http://${e.includes(":") ? e : `${e}:7420`}`;
}

async function http<T>(metodo: "GET" | "POST", caminho: string, corpo?: unknown, conexao = conexaoDoNavegador()): Promise<T> {
  if (!conexao) throw new Error(t("Conecte ao PC primeiro."));
  let resposta: Response;
  try {
    resposta = await fetch(base(conexao) + caminho, {
      method: metodo,
      headers: { Authorization: `Bearer ${conexao.codigo.trim()}`, "Content-Type": "application/json" },
      body: corpo === undefined ? undefined : JSON.stringify(corpo),
    });
  } catch {
    throw new Error(t("Não alcancei o PC. Confira: o Crivo está aberto no PC, com Celular › Ligar, e os dois estão no mesmo Wi-Fi."));
  }
  const json = (await resposta.json().catch(() => ({}))) as { erro?: string };
  if (!resposta.ok) throw new Error(json.erro ?? t("O PC respondeu com erro {status}.", { status: resposta.status }));
  return json as T;
}

// --- O que as telas usam ---------------------------------------------------------

export async function conexaoSalva(): Promise<Conexao | null> {
  return noApp() ? invocar<Conexao | null>("conexao_salva") : conexaoDoNavegador();
}

/**
 * O nome deste aparelho, para a lista de celulares conectados no PC.
 * "Mozilla/5.0 (Linux; Android 14; motorola edge 40 neo Build/…)" → "motorola edge 40 neo".
 */
function nomeDoAparelho(): string {
  const modelo = /Android [\d.]+; ([^;)]+?)(?: Build|;|\))/.exec(navigator.userAgent)?.[1]?.trim();
  return modelo && modelo !== "K" ? modelo : t("Celular");
}

/**
 * Confere com o PC e guarda. Falhou? Nada é guardado.
 * Com `manter`, troca o código por um token que continua valendo quando o PC
 * gerar um código novo (até você desconectar este celular no PC).
 */
export async function conectar(endereco: string, codigo: string, manter = false): Promise<void> {
  const nome = nomeDoAparelho();
  if (noApp()) {
    await invocar("conectar", { endereco, codigo, manter, nome });
    return;
  }
  const conexao: Conexao = { endereco, codigo };
  await http("GET", "/api/ping", undefined, conexao);
  if (manter) {
    const { token } = await http<{ token: string }>("POST", "/api/manter_conectado", { nome }, conexao);
    conexao.codigo = token;
    conexao.manter = true;
  }
  localStorage.setItem(CHAVE_NAVEGADOR, JSON.stringify(conexao));
}

/** Diz aos widgets da tela inicial qual projeto e task mostrar (só no app Android). */
export async function contextoWidget(pasta: string | null, taskId: string | null): Promise<void> {
  if (noApp()) await invocar("contexto_widget", { pasta, task_id: taskId }).catch(() => {});
}

/** As notificações deste celular (Avisos.kt). `null` = não há aqui (navegador, ou app antigo). */
export interface SituacaoAvisos {
  ligado: boolean;
  /** O Android deixa o app notificar? */
  permitido: boolean;
}

export async function avisosDoCelular(acao: "situacao" | "ligar" | "desligar" | "acompanhar"): Promise<SituacaoAvisos | null> {
  return noApp() ? invocar<SituacaoAvisos | null>("avisos", { acao }).catch(() => null) : null;
}

export async function esquecer(): Promise<void> {
  if (noApp()) {
    await invocar("esquecer");
    return;
  }
  // Com "Manter conectado", pede ao PC que apague o token (se ele não responder, tudo bem).
  if (conexaoDoNavegador()?.manter) await http("POST", "/api/esquecer_este_aparelho", {}).catch(() => {});
  localStorage.removeItem(CHAVE_NAVEGADOR);
}

async function chamar<T>(comando: string, args: Record<string, unknown> = {}): Promise<T> {
  return comCodigoValido(noApp() ? invocar<T>("chamar", { comando, args }) : http<T>("POST", `/api/${comando}`, args));
}

export async function progresso(desde: number): Promise<EstadoDiario> {
  return comCodigoValido(noApp() ? invocar<EstadoDiario>("progresso", { desde }) : http<EstadoDiario>("GET", `/api/progresso?desde=${desde}`));
}

/** Os comandos do PC, tipados (mesmos nomes do app de mesa). */
export const pc = {
  listarWorkspaces: () => chamar<ItemWorkspace[]>("listar_workspaces"),
  projetosRecentes: () => chamar<string[]>("projetos_recentes"),
  abrirProjeto: (pasta: string) => chamar<ResumoProjeto>("abrir_projeto", { pasta }),
  listarEquipe: (pasta: string) => chamar<VisaoAgente[]>("listar_equipe", { pasta }),
  lerConstituicao: (pasta: string) => chamar<VisaoConstituicao>("ler_constituicao", { pasta }),
  criarTask: (pasta: string, titulo: string) => chamar<VisaoTask>("criar_task", { pasta, titulo }),
  abrirTask: (pasta: string, task_id: string) => chamar<VisaoTask>("abrir_task", { pasta, task_id }),
  definirTags: (pasta: string, task_id: string, tags: string[]) => chamar<VisaoTask>("definir_tags", { pasta, task_id, tags }),
  salvarSpec: (pasta: string, task_id: string, texto: string) => chamar<VisaoTask>("salvar_spec", { pasta, task_id, texto }),
  aprovarPlano: (pasta: string, task_id: string, aprovado: boolean) => chamar<VisaoTask>("aprovar_plano", { pasta, task_id, aprovado }),
  avancar: (pasta: string, task_id: string, justificativa: string) => chamar<VisaoTask>("avancar", { pasta, task_id, justificativa }),
  voltar: (pasta: string, task_id: string) => chamar<VisaoTask>("voltar", { pasta, task_id }),
  executar: (pasta: string, task_id: string, acao: Acao, instrucao: string) => chamar<{ iniciado: boolean }>("executar", { pasta, task_id, acao, instrucao }),
  rodarVerificacao: (pasta: string, task_id: string) => chamar<{ iniciado: boolean }>("rodar_verificacao", { pasta, task_id }),
  rodarScriptsQa: (pasta: string, task_id: string, criterio_id = "") => chamar<{ iniciado: boolean }>("rodar_scripts_qa", { pasta, task_id, criterio_id }),
  reiniciar: (pasta: string, task_id: string, etapa: Etapa, com_codigo: boolean, spec_do_zero: boolean) =>
    chamar<VisaoTask>("reiniciar", { pasta, task_id, etapa, com_codigo, spec_do_zero }),
  desfazerReinicio: (pasta: string, task_id: string) => chamar<VisaoTask>("desfazer_reinicio", { pasta, task_id }),
  seguirSozinho: (pasta: string, task_id: string) => chamar<{ iniciado: boolean }>("seguir_sozinho", { pasta, task_id }),
  liberarTeto: (pasta: string, task_id: string, teto_usd: number) => chamar<VisaoTask>("liberar_teto", { pasta, task_id, teto_usd }),
  esquecerInterrompida: (pasta: string, task_id: string) => chamar<VisaoTask>("esquecer_interrompida", { pasta, task_id }),
  pararExecucao: () => chamar<boolean>("parar_execucao"),
  aplicarProposta: (pasta: string, task_id: string) => chamar<VisaoTask>("aplicar_proposta", { pasta, task_id }),
  descartarProposta: (pasta: string, task_id: string) => chamar<VisaoTask>("descartar_proposta", { pasta, task_id }),
  decidirAchado: (pasta: string, task_id: string, achado_id: string, decisao: DecisaoAchado, motivo: string, tipo: TipoPendencia = "externa") =>
    chamar<VisaoTask>("decidir_achado", { pasta, task_id, achado_id, decisao, motivo, tipo }),
  // Ajustes das rejeições, pendências e intervenções (os mesmos do PC)
  orientar: (pasta: string, task_id: string, item_id: string, texto: string) => chamar<VisaoTask>("orientar", { pasta, task_id, item_id, texto }),
  ajustarCriterio: (pasta: string, task_id: string, criterio_id: string, ajuste: AjusteCriterio, texto: string, tipo: TipoPendencia = "externa") =>
    chamar<VisaoTask>("ajustar_criterio", { pasta, task_id, criterio_id, ajuste, texto, tipo }),
  adiarChecagem: (pasta: string, task_id: string, descricao: string, tipo: TipoPendencia, texto: string) =>
    chamar<VisaoTask>("adiar_checagem", { pasta, task_id, descricao, tipo, texto }),
  novaPendencia: (pasta: string, task_id: string, tipo: TipoPendencia, texto: string) => chamar<VisaoTask>("nova_pendencia", { pasta, task_id, tipo, texto }),
  resolverPendencia: (pasta: string, task_id: string, pendencia_id: string, resolucao: string) =>
    chamar<VisaoTask>("resolver_pendencia", { pasta, task_id, pendencia_id, resolucao }),
  marcarCriterio: (pasta: string, task_id: string, criterio_id: string, marca: Marca, prova: ProvaDaMarca) =>
    chamar<VisaoTask>("marcar_criterio", { pasta, task_id, criterio_id, marca, ...prova }),
  registrarReject: (pasta: string, task_id: string, texto: string, criterio_id: string, esperado: string) =>
    chamar<VisaoTask>("registrar_reject", { pasta, task_id, texto, criterio_id, esperado }),
  intervir: (pasta: string, task_id: string, texto: string, na_spec: boolean) => chamar<VisaoTask>("intervir", { pasta, task_id, texto, na_spec }),
  responderPerguntas: (pasta: string, task_id: string, respostas: RespostaPergunta[]) => chamar<VisaoTask>("responder_perguntas", { pasta, task_id, respostas }),
  desativarNota: (pasta: string, task_id: string, nota_id: string) => chamar<VisaoTask>("desativar_nota", { pasta, task_id, nota_id }),
  // O projeto: Entrada (Jira/GitHub), análises e a aparência do PC
  /** A Entrada (Jira/GitHub) deste projeto; o PC busca na hora se a janela dele estiver em outro. */
  lerEntrada: (pasta: string) => chamar<VisaoEntrada>("ler_entrada", { pasta }),
  criarTaskDeItem: (pasta: string, item: ItemExterno) => chamar<VisaoTask>("criar_task_de_item", { pasta, item }),
  lerAnalises: (pasta: string) => chamar<VisaoAnalises>("ler_analises", { pasta }),
  lerAparencia: () => chamar<AparenciaPc>("ler_aparencia"),
  gravarMemoria: (pasta: string, task_id: string, itens: ItemMemoria[]) => chamar<VisaoTask>("gravar_memoria", { pasta, task_id, itens }),
};
