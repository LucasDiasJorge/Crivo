/** O documento aberto no editor: a área editável, o cursor e a seleção. Quem muda algo termina com `mudou`. */

import { ehBloco, parteInline, textoPuro } from "../../markdown-escrever.js";
import { arrumarLinha, LINHAS } from "./linhas.js";

export type TipoDeMudanca = "digitar" | "apagar" | "outra";

/** Onde está o cursor: o caminho de índices a partir da raiz, e a posição no nó. */
export interface Cursor {
  caminho: number[];
  posicao: number;
}

const tamanho = (no: Node) => (no.nodeType === Node.TEXT_NODE ? no.nodeValue!.length : no.childNodes.length);

export class Documento {
  /** Um comando do navegador está rodando: o evento `input` dele é ignorado. */
  interno = false;
  /** A última seleção dentro do documento (clicar num botão pode tirar o foco). */
  private guardada: Range | null = null;

  constructor(
    readonly raiz: HTMLElement,
    /** Fecha uma mudança: arruma o documento, guarda o passo do desfazer e avisa. */
    readonly mudou: (tipo: TipoDeMudanca) => void,
  ) {}

  // --- Seleção ---

  intervalo(): Range | null {
    const s = getSelection();
    if (!s?.rangeCount) return null;
    const r = s.getRangeAt(0);
    return this.raiz.contains(r.startContainer) && this.raiz.contains(r.endContainer) ? r : null;
  }

  guardarSelecao(): boolean {
    const r = this.intervalo();
    if (r) this.guardada = r.cloneRange();
    return r !== null;
  }

  /** Volta o foco e a seleção para o documento antes de um botão agir. */
  retomar(): boolean {
    if (!this.intervalo() && this.guardada && this.raiz.contains(this.guardada.startContainer)) {
      this.raiz.focus({ preventScroll: true });
      const s = getSelection();
      s?.removeAllRanges();
      s?.addRange(this.guardada);
    }
    if (!this.intervalo()) this.cursorNoFim(this.raiz.lastElementChild as HTMLElement);
    return this.linhaAtual() !== null;
  }

  /** As linhas que a seleção pega (sem as de tabela). */
  linhasSelecionadas(): HTMLElement[] {
    const r = this.intervalo();
    if (!r) return [];
    const atual = this.linhaDe(r.startContainer);
    if (r.collapsed) return atual ? [atual] : [];
    return [...this.raiz.querySelectorAll<HTMLElement>("p,h1,h2,h3,h4,li,pre")].filter((el) => {
      const texto = document.createRange();
      const nos = parteInline(el);
      if (!nos.length) return r.intersectsNode(el);
      texto.setStartBefore(nos[0]);
      texto.setEndAfter(nos[nos.length - 1]);
      return r.compareBoundaryPoints(Range.END_TO_START, texto) < 0 && r.compareBoundaryPoints(Range.START_TO_END, texto) > 0;
    });
  }

  // --- Cursor ---

  porCursor(no: Node, posicao: number): void {
    this.raiz.focus({ preventScroll: true });
    getSelection()?.collapse(no, Math.min(posicao, tamanho(no)));
  }

  cursorNoInicio(el: HTMLElement): void {
    this.porCursor(document.createTreeWalker(el, NodeFilter.SHOW_TEXT).nextNode() ?? el, 0);
  }

  cursorNoFim(el: HTMLElement): void {
    const nos = parteInline(el);
    const ultimo = nos[nos.length - 1] as Node | undefined;
    if (!ultimo) this.porCursor(el, 0);
    else if (ultimo.nodeType === Node.TEXT_NODE) this.porCursor(ultimo, tamanho(ultimo));
    else this.porCursor(el, nos.length - (ultimo.nodeName === "BR" ? 1 : 0));
  }

  lerCursor(): Cursor | null {
    const r = this.intervalo();
    if (!r) return null;
    const caminho: number[] = [];
    for (let no: Node = r.startContainer; no !== this.raiz; no = no.parentNode!) caminho.unshift([...no.parentNode!.childNodes].indexOf(no as ChildNode));
    return { caminho, posicao: r.startOffset };
  }

  reporCursor({ caminho, posicao }: Cursor): void {
    let no: Node | undefined = this.raiz;
    for (const i of caminho) no = no?.childNodes[i];
    if (no) this.porCursor(no, posicao);
  }

  /** Faz uma mudança na estrutura e devolve o cursor ao mesmo texto (ou ao fim de `fn()`). */
  mantendoCursor(fn: () => HTMLElement | null): void {
    const r = this.intervalo();
    const antes = r && { a: r.startContainer, ai: r.startOffset, b: r.endContainer, bi: r.endOffset };
    const destino = fn();
    if (antes && antes.a.nodeType === Node.TEXT_NODE && antes.b.nodeType === Node.TEXT_NODE && this.raiz.contains(antes.a) && this.raiz.contains(antes.b)) {
      this.raiz.focus({ preventScroll: true });
      getSelection()?.setBaseAndExtent(antes.a, antes.ai, antes.b, antes.bi);
    } else if (destino) this.cursorNoFim(destino);
  }

  // --- Onde o cursor está ---

  linhaDe(no: Node | null | undefined): HTMLElement | null {
    const el = no instanceof HTMLElement ? no : (no?.parentElement ?? null);
    const linha = el?.closest<HTMLElement>(LINHAS) ?? null;
    return linha && linha !== this.raiz && this.raiz.contains(linha) ? linha : null;
  }

  linhaAtual(): HTMLElement | null {
    return this.linhaDe(this.intervalo()?.startContainer);
  }

  celulaAtual(): HTMLTableCellElement | null {
    const linha = this.linhaAtual();
    return linha?.matches("td,th") ? (linha as HTMLTableCellElement) : null;
  }

  /** O bloco direto do documento que contém o elemento. */
  blocoDe(el: HTMLElement): HTMLElement {
    let b = el;
    while (b.parentElement && b.parentElement !== this.raiz) b = b.parentElement;
    return b;
  }

  /** Do começo da linha até o cursor (sem seleção). */
  antesDoCursor(linha: HTMLElement): Range | null {
    const r = this.intervalo();
    if (!r?.collapsed) return null;
    const antes = document.createRange();
    antes.selectNodeContents(linha);
    antes.setEnd(r.startContainer, r.startOffset);
    return antes;
  }

  noInicio(linha: HTMLElement): boolean {
    const antes = this.antesDoCursor(linha);
    return antes !== null && textoPuro(antes.cloneContents()) === "";
  }

  noFim(linha: HTMLElement): boolean {
    const r = this.intervalo();
    if (!r?.collapsed) return false;
    const depois = document.createRange();
    depois.selectNodeContents(linha);
    depois.setStart(r.startContainer, r.startOffset);
    const corte = [...linha.childNodes].find(ehBloco);
    if (corte && depois.comparePoint(linha, [...linha.childNodes].indexOf(corte)) >= 0) depois.setEndBefore(corte);
    return textoPuro(depois.cloneContents()).trim() === "";
  }

  // --- Escrita ---

  inserirTexto(texto: string): void {
    const r = this.intervalo();
    if (!r) return;
    r.deleteContents();
    const no = document.createTextNode(texto);
    r.insertNode(no);
    this.porCursor(no, texto.length);
  }

  apagarSelecao(): void {
    if (this.intervalo()?.collapsed === false) this.comandoDoNavegador("delete");
  }

  /** Divide a linha no cursor: o que está depois dele vai para `nova`. */
  dividir(linha: HTMLElement, nova: HTMLElement): void {
    const r = document.createRange();
    r.selectNodeContents(linha);
    const s = this.intervalo()!;
    r.setStart(s.startContainer, s.startOffset);
    nova.replaceChildren(r.extractContents());
    linha.after(nova);
    arrumarLinha(linha);
    arrumarLinha(nova);
  }

  /** Um comando do navegador (negrito, apagar seleção), sem disparar o nosso `input`. */
  comandoDoNavegador(nome: string): void {
    this.interno = true;
    document.execCommand("styleWithCSS", false, "false");
    document.execCommand(nome);
    this.interno = false;
    this.tirarEstilos();
  }

  /** O navegador põe `style` nos elementos ao juntar linhas; no Markdown não há estilo. */
  tirarEstilos(): void {
    this.raiz.querySelectorAll("[style]").forEach((el) => el.removeAttribute("style"));
  }
}
