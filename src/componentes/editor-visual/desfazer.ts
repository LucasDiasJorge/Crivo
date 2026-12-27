/** O desfazer do editor: cópias do documento, porque o do navegador se perde quando o código mexe nos elementos. */

import { copiarFilhos } from "../../markdown-escrever.js";
import type { Cursor, Documento, TipoDeMudanca } from "./documento.js";

const MAXIMO = 200;
/** Digitação seguida na mesma linha, dentro deste tempo, é um passo só. */
const JUNTA_MS = 1000;

export class Desfazer {
  private passos: { copia: DocumentFragment; cursor: Cursor | null }[] = [];
  private atual = -1;
  private ultima: { tipo: TipoDeMudanca; quando: number; linha: HTMLElement | null } | null = null;

  constructor(private readonly doc: Documento) {}

  get temAntes(): boolean {
    return this.atual > 0;
  }
  get temDepois(): boolean {
    return this.atual < this.passos.length - 1;
  }

  guardar(tipo: TipoDeMudanca): void {
    const quando = Date.now();
    const linha = this.doc.linhaAtual();
    const { ultima } = this;
    const junta = tipo !== "outra" && this.temAntes && tipo === ultima?.tipo && linha === ultima.linha && quando - ultima.quando < JUNTA_MS;
    this.passos.length = junta ? this.atual : this.atual + 1;
    this.passos.push({ copia: copiarFilhos(this.doc.raiz), cursor: this.doc.lerCursor() });
    if (this.passos.length > MAXIMO) this.passos.shift();
    this.atual = this.passos.length - 1;
    this.ultima = { tipo, quando, linha };
  }

  /** Vai para o passo ao lado (-1 desfaz, 1 refaz). Devolve se havia um. */
  andar(sentido: -1 | 1): boolean {
    if (sentido < 0 ? !this.temAntes : !this.temDepois) return false;
    this.atual += sentido;
    const { copia, cursor } = this.passos[this.atual];
    this.doc.raiz.replaceChildren(copiarFilhos(copia));
    this.ultima = null;
    if (cursor) this.doc.reporCursor(cursor);
    return true;
  }
}
