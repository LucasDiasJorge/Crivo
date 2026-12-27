/** O editor do VS Code (Monaco), só para ler: carrega na primeira vez que o painel abre. */

import type * as Monaco from "monaco-editor";
import { h } from "../../dom.js";
import { t } from "../../i18n.js";
import type { ArquivoMudado } from "../../tipos.js";
import { preferencias } from "./ajustes.js";

type EditorDeDiff = Monaco.editor.IStandaloneDiffEditor;

export const lugarDoEditor = h("div", { class: "diff-editor", hidden: true });

let monaco: typeof Monaco;
let carregando: Promise<EditorDeDiff> | null = null;

export const carregarEditor = (): Promise<EditorDeDiff> => (carregando ??= criarEditor());

/** Lado a lado ou em linha, se o editor já carregou (senão, ele nasce assim). */
export async function mudarModo(ladoALado: boolean): Promise<void> {
  (await carregando)?.updateOptions({ renderSideBySide: ladoALado });
}

/** Mostra um arquivo no editor (que precisa ter carregado). */
export function mostrarNoEditor(editor: EditorDeDiff, arquivo: ArquivoMudado, antes: string, depois: string): void {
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

async function criarEditor(): Promise<EditorDeDiff> {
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
