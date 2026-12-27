/**
 * A ponte do celular com o Crivo do PC.
 *
 * Dois caminhos, conforme onde a tela está rodando:
 * - **no app Android** (`window.__TAURI__` existe): `invoke` nos comandos do Rust
 *   do celular (mobile/src-tauri/src/lib.rs), que fazem o HTTP até o PC;
 * - **num navegador** (para testar no PC, ou abrir no celular sem instalar):
 *   `fetch` direto no PC, com a conexão guardada no localStorage.
 *
 * Os comandos são os mesmos do app de mesa (src/comandos.ts).
 */

import { comandos } from "../../src/comandos.js";
import { t } from "../../src/i18n.js";
import type { EstadoDiario } from "../../src/tipos.js";

export interface Conexao {
  endereco: string;
  /** O código de pareamento ou, com `manter`, o token deste aparelho (cliente.rs › Conexao). */
  codigo: string;
  /** "Manter conectado". */
  manter?: boolean;
}

const CHAVE_NAVEGADOR = "crivo-conexao";
/** A versão desta tela: PC e celular só conversam na mesma (quem compara é o PC). No app, quem diz é o cliente.rs. */
const VERSAO = "2.0.0";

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
      headers: { Authorization: `Bearer ${conexao.codigo.trim()}`, "Content-Type": "application/json", "Crivo-Versao": VERSAO },
      body: corpo === undefined ? undefined : JSON.stringify(corpo),
    });
  } catch {
    throw new Error(t("Não alcancei o PC. Confira: o Crivo está aberto no PC, com Celular › Ligar, e os dois estão no mesmo Wi-Fi."));
  }
  if (!resposta.headers.has("Crivo-Versao")) throw new Error(t("O Crivo do PC é de uma versão antiga. Atualize o PC e o celular para a mesma versão."));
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

/** As notificações deste celular (Avisos.kt). `null` = não há aqui (navegador). */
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

/** Os comandos do PC. O que demora só começa: quem espera o fim é o progresso.ts. */
export const pc = comandos(chamar);
