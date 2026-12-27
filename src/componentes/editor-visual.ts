/**
 * O editor visual de Markdown: você escreve direto no documento formatado, sem
 * ver a sintaxe. Usado na spec (PC e celular) e na Constituição.
 *
 * Como funciona:
 * - o texto vira elementos (markdown.ts) dentro de uma área `contenteditable`;
 * - o navegador cuida do cursor e da digitação; Enter, Backspace no começo da
 *   linha, colar e os botões são tratados em editor-visual/, para o resultado ser
 *   sempre um documento que sabemos escrever de volta;
 * - a cada mudança, o documento vira Markdown de novo (markdown-escrever.ts), e o
 *   que você não tocou sai idêntico ao arquivo.
 *
 * Aqui ficam só a montagem e os eventos.
 */

import { h } from "../dom.js";
import { carregarMarkdown, escreverMarkdown, INVISIVEL } from "../markdown-escrever.js";
import { apagarNoInicio } from "./editor-visual/apagar.js";
import { atalhoAoDigitar } from "./editor-visual/atalhos.js";
import { barraDoEditor } from "./editor-visual/barra.js";
import { formatar } from "./editor-visual/blocos.js";
import { colar, copiar } from "./editor-visual/colar.js";
import { Desfazer } from "./editor-visual/desfazer.js";
import { Documento, type TipoDeMudanca } from "./editor-visual/documento.js";
import { novaLinhaNoCursor } from "./editor-visual/enter.js";
import { arrumarLinha, ehDica, linhasDe, textoDaLinha } from "./editor-visual/linhas.js";
import { aumentarRecuo, diminuirRecuo } from "./editor-visual/listas.js";
import { atualizarFantasmas, garantirLugares } from "./editor-visual/lugares.js";
import type { AtalhoDeSecao } from "./editor-visual/secoes.js";
import { irParaCelula } from "./editor-visual/tabelas.js";

export interface OpcoesVisual {
  texto: string;
  rotulo: string;
  aoMudar(): void;
  atalhos?: AtalhoDeSecao[];
}

export interface EditorVisual {
  elemento: HTMLElement;
  texto(): string;
  definirTexto(md: string): void;
}

export function editorVisual({ texto, rotulo, aoMudar, atalhos = [] }: OpcoesVisual): EditorVisual {
  const raiz = h("div", { class: "markdown documento", contenteditable: "true", role: "textbox", "aria-multiline": "true", "aria-label": rotulo, spellcheck: "false" });
  let ultimoTexto = "";

  const avisar = () => {
    atualizarFantasmas(raiz);
    atualizar();
    const agora = escreverMarkdown(raiz);
    if (agora === ultimoTexto) return;
    ultimoTexto = agora;
    aoMudar();
  };
  const mudou = (tipo: TipoDeMudanca) => {
    garantirLugares(doc);
    passos.guardar(tipo);
    avisar();
  };
  const andar = (sentido: -1 | 1) => {
    if (passos.andar(sentido)) avisar();
  };
  const doc = new Documento(raiz, mudou);
  const passos = new Desfazer(doc);
  const { barra, atualizar } = barraDoEditor(doc, passos, andar, atalhos);

  // O evento é do documento inteiro: o editor para de ouvir quando sai da tela.
  const aoSelecionar = () => {
    if (!raiz.isConnected) document.removeEventListener("selectionchange", aoSelecionar);
    else if (doc.guardarSelecao()) atualizar();
  };
  raiz.addEventListener("focus", () => document.addEventListener("selectionchange", aoSelecionar));
  raiz.addEventListener("beforeinput", (e) => antesDeEscrever(doc, e, andar));
  raiz.addEventListener("input", (e) => {
    if (!doc.interno) aoEscrever(doc, e as InputEvent);
  });
  raiz.addEventListener("keydown", (e) => aoTeclar(doc, e, andar));
  raiz.addEventListener("mousedown", (e) => aoClicar(doc, e));
  raiz.addEventListener("copy", (e) => copiar(doc, e));
  raiz.addEventListener("cut", (e) => copiar(doc, e));
  raiz.addEventListener("paste", (e) => colar(doc, e));

  const definirTexto = (md: string) => {
    carregarMarkdown(raiz, md);
    // "CA-01:" ainda sem texto: o espaço faz a escrita começar no lugar certo.
    raiz.querySelectorAll("li").forEach((li) => {
      if (/^CA-\d+:$/i.test(textoDaLinha(li))) li.append(" ");
    });
    raiz.querySelectorAll<HTMLElement>("li,td,th").forEach(arrumarLinha);
    garantirLugares(doc);
    ultimoTexto = escreverMarkdown(raiz);
    passos.guardar("outra");
    atualizarFantasmas(raiz);
    atualizar();
  };
  definirTexto(texto);

  return { elemento: h("div", { class: "editor-visual" }, barra, raiz), texto: () => escreverMarkdown(raiz), definirTexto };
}

/** O que o navegador ia fazer sozinho e aqui tem regra própria. */
function antesDeEscrever(doc: Documento, e: InputEvent, andar: (sentido: -1 | 1) => void): void {
  const tipo = e.inputType;
  const linha = doc.linhaAtual();
  if (tipo === "insertParagraph" || (tipo === "insertLineBreak" && linha?.matches("pre,td,th"))) {
    e.preventDefault();
    novaLinhaNoCursor(doc);
  } else if (tipo === "historyUndo" || tipo === "historyRedo") {
    e.preventDefault();
    andar(tipo === "historyUndo" ? -1 : 1);
  } else if (/^delete.*Backward$/.test(tipo) && linha && doc.noInicio(linha)) {
    e.preventDefault();
    apagarNoInicio(doc, linha);
  } else if (/^delete.*Forward$/.test(tipo) && linha && doc.noFim(linha)) {
    // Delete no fim de uma linha não engole uma dica, uma tabela ou a célula ao lado.
    const proximo = linha.nextElementSibling;
    if (linha.matches("td,th,pre") || ehDica(proximo) || proximo?.matches(".tabela-envoltorio,pre")) e.preventDefault();
  } else if (tipo === "formatBold" || tipo === "formatItalic") {
    e.preventDefault();
    formatar(doc, tipo === "formatBold" ? "bold" : "italic");
  } else if (tipo.startsWith("format") || tipo === "insertFromDrop" || tipo === "deleteByDrag") {
    e.preventDefault(); // sublinhado, cor, arrastar: não existem no Markdown
  }
}

function aoEscrever(doc: Documento, e: InputEvent): void {
  doc.tirarEstilos();
  const linha = doc.linhaAtual();
  const digitou = linha && !e.isComposing && e.inputType.startsWith("insert");
  const transformou = digitou && atalhoAoDigitar(doc, linha, e.data?.slice(-1) ?? "");
  doc.mudou(transformou ? "outra" : e.inputType.startsWith("delete") ? "apagar" : "digitar");
}

function aoTeclar(doc: Documento, e: KeyboardEvent, andar: (sentido: -1 | 1) => void): void {
  const ctrl = e.ctrlKey || e.metaKey;
  const tecla = e.key.toLowerCase();
  if (ctrl && (tecla === "z" || tecla === "y")) {
    e.preventDefault();
    andar(tecla === "y" || e.shiftKey ? 1 : -1);
  } else if (ctrl && e.key === "Enter") {
    const li = doc.linhaAtual();
    if (!li?.classList.contains("tarefa")) return;
    e.preventDefault();
    marcarTarefa(doc, li);
  } else if (e.key === "Tab") {
    // Só numa célula ou num item: fora deles, Tab continua indo para o próximo campo.
    if (!recuarOuAndar(doc, e.shiftKey)) return;
    e.preventDefault();
    doc.mudou("outra");
  } else if (e.key === "ArrowRight" && !ctrl && !e.shiftKey) {
    // No fim de um `código`, a seta sai dele (senão o texto seguinte entraria no código).
    const r = doc.intervalo();
    const code = r?.startContainer.parentElement?.closest("code");
    if (!r?.collapsed || !code || code.closest("pre") || r.startOffset !== r.startContainer.nodeValue?.length || code.nextSibling?.nodeValue) return;
    e.preventDefault();
    code.after(INVISIVEL);
    doc.porCursor(code.nextSibling!, 1);
  }
}

/** Tab: a célula ao lado, ou o recuo do item. Devolve se fez algo. */
function recuarOuAndar(doc: Documento, voltando: boolean): boolean {
  const linha = doc.linhaAtual();
  const celula = doc.celulaAtual();
  if (celula) irParaCelula(doc, celula, voltando ? "anterior" : "proxima");
  if (linha?.nodeName !== "LI") return celula !== null;
  let mexeu = false;
  doc.mantendoCursor(() => ((mexeu = voltando ? diminuirRecuo(linha) : aumentarRecuo(linha)), linha));
  return mexeu;
}

function marcarTarefa(doc: Documento, li: HTMLElement): void {
  li.classList.toggle("feita");
  doc.mudou("outra");
}

/** Cliques na dica e na caixa ☐/☑ (desenhada pelo CSS no recuo do item: marca e desmarca). */
function aoClicar(doc: Documento, e: MouseEvent): void {
  const alvo = e.target as HTMLElement;
  const dica = alvo.closest<HTMLElement>(".dica");
  if (dica) {
    // Clicar na orientação da seção leva para onde se escreve: a linha logo abaixo.
    e.preventDefault();
    const abaixo = dica.nextElementSibling as HTMLElement | null;
    const linha = abaixo && linhasDe(abaixo)[0];
    if (linha && doc.blocoDe(dica) === dica) doc.cursorNoFim(linha);
  } else if (alvo.matches("li.tarefa") && e.clientX - alvo.getBoundingClientRect().left <= Number.parseFloat(getComputedStyle(alvo).paddingLeft)) {
    e.preventDefault();
    marcarTarefa(doc, alvo);
  }
}
