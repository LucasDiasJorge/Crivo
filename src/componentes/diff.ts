/**
 * POC: o painel da direita com o diff do que está aberto (a task ou o projeto),
 * no editor do VS Code (Monaco).
 *
 * - O Rust (diff.rs) diz quais arquivos mudaram e dá o texto antes e depois; o
 *   Monaco compara e pinta.
 * - O Monaco só carrega na primeira vez que o painel abre. Ele vem de
 *   `ui/vendor/monaco/` (copiado por scripts/monaco.mjs), nunca da internet.
 * - O painel é um elemento só, fora do redesenho das telas: a rolagem e o arquivo
 *   aberto não se perdem quando a task muda.
 *
 * Para tirar a POC, reverta o commit dela: o que é só dela está aqui, em
 * ui/styles/diff.css, em scripts/monaco.mjs e em src-tauri/src/diff.rs.
 */

import type * as Monaco from "monaco-editor";
import { api } from "../api.js";
import { h, porId, trocar } from "../dom.js";
import { aoMudar, estado } from "../estado.js";
import { t, traduzir } from "../i18n.js";
import type { ArquivoMudado, ListaDiff } from "../tipos.js";
import { avisarErro } from "./avisos.js";
import { icone } from "./icones.js";

type EditorDeDiff = Monaco.editor.IStandaloneDiffEditor;

const CHAVE = "crivo-diff";
const LARGURA_MINIMA = 360;
/** Abaixo disto o conteúdo vira uma coluna só (o mesmo efeito do @media do layout.css). */
const CONTEUDO_ESTREITO = 850;
/** Abaixo disto, só a etapa atual mostra o nome (como no celular). */
const CONTEUDO_APERTADO = 560;

let aberto = false;
let lista: ListaDiff | null = null;
let escolhido: ArquivoMudado | null = null;
/** Cresce a cada leitura: uma resposta que chega depois de outra mais nova é ignorada. */
let leitura = 0;

const preferencias = lerPreferencias();

// --- As peças do painel --------------------------------------------------------

const resumo = h("span", { class: "pequeno-texto" });
const nomes = h("nav", { class: "diff-arquivos", "aria-label": t("Arquivos mudados") });
const recado = h("p", { class: "diff-recado", role: "status" });
const lugarDoEditor = h("div", { class: "diff-editor", hidden: true });
const puxador = h("div", { class: "diff-puxador", role: "separator", "aria-orientation": "vertical", tabindex: "0", title: t("Arraste para mudar a largura"), "aria-label": t("Largura do diff") });
const modos = h("div", { class: "segmentado", role: "group", "aria-label": t("Jeito de mostrar o diff") });

/** O botão da barra de título. É um elemento só, reaproveitado a cada redesenho. */
export const botaoDiff = h("button", { class: "icone-botao botao-diff", title: t("Diff do código"), "aria-label": t("Diff do código"), "aria-controls": "diff", hidden: true, onclick: () => (aberto ? fecharDiff() : abrirDiff()) }, icone("diff"));

// --- Abrir e fechar ------------------------------------------------------------

/** Há um projeto para comparar? (O diff não passa pela rede: não vale para outro PC.) */
export const podeVerDiff = (): boolean => estado.projeto !== null && estado.outroPc === null;

/** Com um `arquivo`, já abre nele. */
export function abrirDiff(arquivo?: ArquivoMudado): void {
  if (!podeVerDiff()) return;
  if (arquivo) escolhido = arquivo;
  mostrar(true);
  void atualizar();
}

export function fecharDiff(): void {
  mostrar(false);
}

function mostrar(abrir: boolean): void {
  aberto = abrir;
  porId("diff").hidden = !abrir;
  botaoDiff.classList.toggle("ativo", abrir);
  botaoDiff.setAttribute("aria-expanded", String(abrir));
}

/** Chamado uma vez, no main.ts. */
export function iniciarDiff(): void {
  trocar(
    porId("diff"),
    puxador,
    h(
      "header",
      { class: "diff-topo" },
      h("strong", null, t("Diff")),
      resumo,
      h(
        "div",
        { class: "diff-acoes" },
        modos,
        h("button", { class: "icone-botao", title: t("Atualizar"), "aria-label": t("Atualizar"), onclick: () => void atualizar() }, icone("atualizar", 16)),
        h("button", { class: "icone-botao", title: t("Fechar"), "aria-label": t("Fechar"), onclick: fecharDiff }, icone("fechar", 16)),
      ),
    ),
    nomes,
    recado,
    lugarDoEditor,
  );
  desenharModos();
  mudarLargura(preferencias.largura || Math.round(window.innerWidth * 0.5));
  ligarPuxador();

  // Outra task ou projeto, uma ação que terminou, a volta para a janela: lê de novo.
  let antes: unknown[] = [];
  aoMudar(() => {
    botaoDiff.hidden = !podeVerDiff();
    if (aberto && !podeVerDiff()) fecharDiff();
    const agora = [estado.projeto?.pasta, taskAberta(), estado.visao, estado.executando];
    const mudou = agora.some((valor, i) => valor !== antes[i]);
    antes = agora;
    if (aberto && mudou && !estado.executando) void atualizar();
  });
  window.addEventListener("focus", () => {
    if (aberto) void atualizar();
  });

  const conteudo = porId("conteudo");
  new ResizeObserver(() => {
    conteudo.classList.toggle("estreito", aberto && conteudo.clientWidth < CONTEUDO_ESTREITO);
    conteudo.classList.toggle("apertado", aberto && conteudo.clientWidth < CONTEUDO_APERTADO);
  }).observe(conteudo);
}

const taskAberta = (): string | null => (estado.tela === "task" ? (estado.visao?.task.id ?? null) : null);

// --- A lista de arquivos -------------------------------------------------------

const mesmo = (a: ArquivoMudado, b: ArquivoMudado): boolean => a.projeto === b.projeto && a.caminho === b.caminho;

async function atualizar(): Promise<void> {
  const pasta = estado.projeto?.pasta;
  if (!pasta) return;
  const task = taskAberta();
  const esta = ++leitura;
  if (!lista) dizer(t("Lendo as mudanças…"));
  try {
    const nova = await api.listarDiff(pasta, task);
    if (esta !== leitura) return;
    lista = nova;
  } catch (erro) {
    if (esta !== leitura) return;
    lista = null;
    escolhido = null;
    desenharLista();
    dizer(mensagem(erro));
    return;
  }
  // Fica no mesmo arquivo, se ele ainda estiver no diff.
  const anterior = escolhido;
  escolhido = (anterior && lista.arquivos.find((a) => mesmo(a, anterior))) ?? lista.arquivos[0] ?? null;
  desenharLista();
  if (escolhido) await abrirArquivo(escolhido);
  else dizer(t("Nada mudou desde que a branch saiu da principal."));
}

const LETRAS = { novo: ["A", t("Arquivo novo")], alterado: ["M", t("Arquivo alterado")], apagado: ["D", t("Arquivo apagado")] } as const;

function desenharLista(): void {
  const arquivos = lista?.arquivos ?? [];
  const soma = (campo: "mais" | "menos") => arquivos.reduce((total, a) => total + a[campo], 0);
  trocar(resumo, arquivos.length ? [t("{n} arquivo(s)", { n: arquivos.length }), " ", contagem(soma("mais"), soma("menos"))] : null);

  const varios = new Set(arquivos.map((a) => a.projeto)).size > 1;
  let projeto = "";
  const rolagem = nomes.scrollTop;
  nomes.hidden = arquivos.length === 0;
  trocar(
    nomes,
    arquivos.map((a) => {
      const titulo = varios && a.projeto !== projeto ? h("div", { class: "lateral-titulo" }, a.projeto_nome) : null;
      projeto = a.projeto;
      return [titulo, linhaDoArquivo(a, { class: escolhido && mesmo(a, escolhido) ? "ativo" : "", onclick: () => escolher(a) })];
    }),
    lista?.omitidos ? h("p", { class: "pequeno-texto" }, t("E mais {n} arquivo(s), que não cabem aqui.", { n: lista.omitidos })) : null,
  );
  nomes.scrollTop = rolagem;
}

/** Um arquivo mudado: nome, pasta, linhas e situação. Também no cartão "Mudanças no código". */
export function linhaDoArquivo(a: ArquivoMudado, props: { class?: string; disabled?: boolean; onclick: () => void }, extra: HTMLElement | null = null): HTMLElement {
  const corte = a.caminho.lastIndexOf("/") + 1;
  const [letra, dica] = LETRAS[a.situacao];
  return h(
    "button",
    { type: "button", ...props, class: `diff-arquivo ${props.class ?? ""}`, title: `${a.caminho}\n${dica}` },
    h("span", { class: "nome" }, a.caminho.slice(corte), h("small", null, a.caminho.slice(0, Math.max(0, corte - 1)))),
    extra,
    contagem(a.mais, a.menos),
    h("span", { class: `diff-letra ${a.situacao}`, "aria-label": dica }, letra),
  );
}

export function contagem(mais: number, menos: number): HTMLElement {
  return h("span", { class: "diff-contagem" }, mais ? h("span", { class: "mais" }, `+${mais}`) : null, menos ? h("span", { class: "menos" }, `−${menos}`) : null);
}

function escolher(arquivo: ArquivoMudado): void {
  escolhido = arquivo;
  desenharLista();
  void abrirArquivo(arquivo);
}

/** Um recado no lugar do editor. */
function dizer(texto: string): void {
  recado.textContent = texto;
  recado.hidden = false;
  lugarDoEditor.hidden = true;
}

const mensagem = (erro: unknown): string => traduzir(erro instanceof Error ? erro.message : String(erro));

// --- O editor (Monaco) ---------------------------------------------------------

let carregando: Promise<EditorDeDiff> | null = null;
let monaco: typeof Monaco;

async function abrirArquivo(arquivo: ArquivoMudado): Promise<void> {
  const pasta = estado.projeto?.pasta;
  if (!pasta) return;
  const esta = ++leitura;
  try {
    const [conteudo, editor] = await Promise.all([api.lerDiff(pasta, taskAberta(), arquivo.projeto, arquivo.caminho), (carregando ??= carregarEditor())]);
    if (esta !== leitura) return;
    if (conteudo.aviso) {
      dizer(traduzir(conteudo.aviso));
      return;
    }
    recado.hidden = true;
    lugarDoEditor.hidden = false;
    mostrarNoEditor(editor, arquivo, conteudo.antes, conteudo.depois);
  } catch (erro) {
    if (esta === leitura) dizer(mensagem(erro));
  }
}

function mostrarNoEditor(editor: EditorDeDiff, arquivo: ArquivoMudado, antes: string, depois: string): void {
  // O endereço diz a linguagem (pela extensão) e se já é este arquivo que está aberto.
  const endereco = (lado: string) => monaco.Uri.from({ scheme: "crivo", authority: lado, path: `/${arquivo.projeto}/${arquivo.caminho}`.replace(/[\\/]+/g, "/") });
  const atual = editor.getModel();
  if (atual?.modified.uri.toString() === endereco("depois").toString()) {
    // Nada mudou: não mexe, para não perder a rolagem.
    if (atual.original.getValue() !== antes) atual.original.setValue(antes);
    if (atual.modified.getValue() !== depois) atual.modified.setValue(depois);
    return;
  }
  editor.setModel({
    original: monaco.editor.createModel(antes, undefined, endereco("antes")),
    modified: monaco.editor.createModel(depois, undefined, endereco("depois")),
  });
  // O editor não apaga os textos que deixou de mostrar.
  atual?.original.dispose();
  atual?.modified.dispose();
}

async function carregarEditor(): Promise<EditorDeDiff> {
  try {
    monaco = await carregarMonaco();
  } catch (erro) {
    carregando = null; // Deixa tentar de novo.
    throw erro;
  }
  aplicarTema();
  new MutationObserver(aplicarTema).observe(document.documentElement, { attributes: true, attributeFilter: ["data-tema", "data-modo"] });
  return monaco.editor.createDiffEditor(lugarDoEditor, {
    readOnly: true,
    automaticLayout: true,
    renderSideBySide: preferencias.ladoALado,
    useInlineViewWhenSpaceIsLimited: false, // Quem escolhe é o botão.
    hideUnchangedRegions: { enabled: true },
    minimap: { enabled: false },
    scrollBeyondLastLine: false,
    fontSize: 12,
    fontFamily: getComputedStyle(document.documentElement).getPropertyValue("--fonte-mono"),
  });
}

/** O carregador que vem com o Monaco (AMD): é ele que dispensa um bundler aqui. */
interface CarregadorAmd {
  (modulos: string[], pronto: () => void, falhou: (erro: unknown) => void): void;
  config(opcoes: { paths: Record<string, string> }): void;
}

async function carregarMonaco(): Promise<typeof Monaco> {
  const base = new URL("vendor/monaco/", document.baseURI).href;
  const falha = () => new Error(t("Não consegui carregar o editor do diff. Rode npm install e abra o app de novo."));
  await new Promise<void>((pronto, falhou) => {
    document.head.append(h("script", { src: `${base}vs/loader.js`, onload: () => pronto(), onerror: () => falhou(falha()) }));
  });
  const carregador = (window as unknown as { require: CarregadorAmd }).require;
  carregador.config({ paths: { vs: `${base}vs` } });
  await new Promise<void>((pronto, falhou) => carregador(["vs/editor/editor.main"], pronto, () => falhou(falha())));

  // Só o cálculo do diff roda à parte. (O que o Monaco usaria sozinho é um `blob:`, que a CSP não aceita.)
  const janela = window as unknown as { monaco: typeof Monaco; MonacoEnvironment: Monaco.Environment };
  janela.MonacoEnvironment = { getWorker: () => new Worker(`${base}editor.worker.js`) };

  // Aqui o código é só para ler: sem os serviços de cada linguagem (erros, autocompletar), só as cores.
  const m = janela.monaco;
  m.typescript.typescriptDefaults.setModeConfiguration({});
  m.typescript.javascriptDefaults.setModeConfiguration({});
  m.json.jsonDefaults.setModeConfiguration({ tokens: true });
  for (const padrao of [m.css.cssDefaults, m.css.scssDefaults, m.css.lessDefaults]) padrao.setModeConfiguration({});
  for (const padrao of [m.html.htmlDefaults, m.html.handlebarDefaults, m.html.razorDefaults]) padrao.setModeConfiguration({});
  return m;
}

/** As cores do VS Code, claro ou escuro, sobre o fundo do tema do Crivo. */
function aplicarTema(): void {
  const raiz = document.documentElement;
  const fundo = getComputedStyle(raiz).getPropertyValue("--fundo-solido").trim();
  monaco.editor.defineTheme("crivo", { base: raiz.dataset.modo === "escuro" ? "vs-dark" : "vs", inherit: true, rules: [], colors: { "editor.background": fundo } });
  monaco.editor.setTheme("crivo");
}

function desenharModos(): void {
  const botao = (ladoALado: boolean, rotulo: string) =>
    h(
      "button",
      {
        type: "button",
        class: preferencias.ladoALado === ladoALado ? "escolhido" : "",
        "aria-pressed": String(preferencias.ladoALado === ladoALado),
        onclick: () => {
          preferencias.ladoALado = ladoALado;
          guardarPreferencias();
          desenharModos();
          void carregando?.then((editor) => editor.updateOptions({ renderSideBySide: ladoALado })).catch(avisarErro);
        },
      },
      rotulo,
    );
  trocar(modos, botao(true, t("Lado a lado")), botao(false, t("Em linha")));
}

// --- A largura -----------------------------------------------------------------

/** Quem não deixa o painel engolir o conteúdo é o diff.css (ele sabe a largura da lateral). */
function mudarLargura(largura: number): void {
  preferencias.largura = Math.max(LARGURA_MINIMA, Math.min(largura, window.innerWidth));
  document.documentElement.style.setProperty("--largura-diff-pedida", `${preferencias.largura}px`);
}

function ligarPuxador(): void {
  puxador.addEventListener("pointerdown", (e) => {
    e.preventDefault();
    puxador.setPointerCapture(e.pointerId);
    const mover = (m: PointerEvent) => mudarLargura(window.innerWidth - m.clientX);
    puxador.addEventListener("pointermove", mover);
    puxador.addEventListener(
      "lostpointercapture",
      () => {
        puxador.removeEventListener("pointermove", mover);
        guardarPreferencias();
      },
      { once: true },
    );
  });
  puxador.addEventListener("keydown", (e) => {
    if (e.altKey || (e.key !== "ArrowLeft" && e.key !== "ArrowRight")) return;
    e.preventDefault();
    mudarLargura(porId("diff").offsetWidth + (e.key === "ArrowLeft" ? 40 : -40));
    guardarPreferencias();
  });
}

function lerPreferencias(): { largura: number; ladoALado: boolean } {
  const padrao = { largura: 0, ladoALado: true };
  try {
    return { ...padrao, ...(JSON.parse(localStorage.getItem(CHAVE) ?? "{}") as Partial<typeof padrao>) };
  } catch {
    return padrao;
  }
}

function guardarPreferencias(): void {
  try {
    localStorage.setItem(CHAVE, JSON.stringify(preferencias));
  } catch {
    // Sem localStorage: vale só até fechar.
  }
}
