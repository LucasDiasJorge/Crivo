import { localDoIdioma, numero, t } from "./i18n.js";
/**
 * Ajudantes para montar HTML com TypeScript, sem framework.
 *
 * A peça principal é `h(tag, propriedades, ...filhos)`, que cria um elemento:
 *
 *   h("button", { class: "botao", onclick: () => salvar() }, "Salvar")
 *
 * vira `<button class="botao">Salvar</button>` com o clique ligado. Texto é
 * sempre inserido como texto (nunca como HTML), então nada que venha do
 * projeto ou da IA consegue injetar código na página.
 */

/** O que pode ser filho de um elemento. `null`/`false` são ignorados (útil em `cond && h(...)`). */
export type Filho = Node | string | number | null | undefined | false | Filho[];

/** Propriedades: atributos HTML, `class`, e eventos `on<nome>`. */
export type Props = Record<string, unknown>;

/**
 * Cria um elemento. O tipo de retorno acompanha a tag: `h("input")` devolve
 * `HTMLInputElement`, então `.value` existe sem conversão.
 */
export function h<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  props: Props | null = null,
  ...filhos: Filho[]
): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  for (const [chave, valor] of Object.entries(props ?? {})) {
    if (valor === null || valor === undefined || valor === false) continue;
    if (chave.startsWith("on") && typeof valor === "function") {
      // onclick → addEventListener("click", ...)
      el.addEventListener(chave.slice(2), valor as EventListener);
    } else if (chave === "class") {
      el.className = String(valor);
    } else if (chave === "value" || chave === "checked") {
      // value/checked são propriedades vivas, não só atributos.
      (el as unknown as Record<string, unknown>)[chave] = valor;
    } else if (valor === true) {
      el.setAttribute(chave, "");
    } else {
      el.setAttribute(chave, String(valor));
    }
  }
  anexar(el, filhos);
  return el;
}

function anexar(pai: Node, filhos: Filho[]): void {
  for (const filho of filhos) {
    if (filho === null || filho === undefined || filho === false) continue;
    if (Array.isArray(filho)) anexar(pai, filho);
    else if (filho instanceof Node) pai.appendChild(filho);
    else pai.appendChild(document.createTextNode(String(filho)));
  }
}

/** Troca todo o conteúdo de um elemento. */
export function trocar(el: Element, ...filhos: Filho[]): void {
  el.replaceChildren();
  anexar(el, filhos);
}

/** Pega um elemento pelo id, ou falha cedo com uma mensagem clara. */
export function porId<T extends HTMLElement = HTMLElement>(id: string): T {
  const el = document.getElementById(id);
  if (!el) throw new Error(t("Elemento #{id} não existe no index.html", { id }));
  return el as T;
}

// --- Formatação --------------------------------------------------------------

// Datas e números seguem o idioma escolhido (veja `localDoIdioma` em i18n.ts).

/** "2026-12-20T10:31:00-03:00" → "20/12 10:31" (em inglês, "12/20, 10:31 AM"). */
export function dataCurta(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString(localDoIdioma(), { day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit" });
}

/** 0.4213 → "US$ 0,42" (em inglês, "$0.42"). */
export function custo(usd: number): string {
  if (usd === 0) usd = 0; // -0 (de somas) viraria "-0,00"
  return usd.toLocaleString(localDoIdioma(), { style: "currency", currency: "USD" });
}

/**
 * O custo de uma task. O Copilot não diz quanto gastou: sem o aviso, a task pareceria de
 * graça. `incompleto`: "não informado" ou, se uma parte é conhecida, "US$ 0,42+".
 */
export function custoDaTask(usd: number, incompleto = false): string {
  if (!incompleto) return custo(usd);
  return usd ? `${custo(usd)}+` : t("custo não informado");
}

/** A explicação, para o `title` de quem mostra o custo de uma task. */
export function dicaDoCusto(incompleto = false): string {
  return incompleto ? t("O que os agentes gastaram nesta task. O Copilot não informa quanto custou, então falta a parte dele.") : t("O que os agentes gastaram nesta task");
}

/** 128400 → "128,4 mil tokens". */
export function tokens(n: number): string {
  if (n < 1000) return `${n} tokens`;
  if (n < 1_000_000) return t("{v} mil tokens", { v: numero(n / 1000, 1) });
  return t("{v} mi tokens", { v: numero(n / 1_000_000, 2) });
}

/** 93500 → "1m33s". */
export function duracao(ms: number): string {
  const s = Math.round(ms / 1000);
  return s < 60 ? `${s}s` : `${Math.floor(s / 60)}m${String(s % 60).padStart(2, "0")}s`;
}

/** 2048 → "2,0 KB". */
export function tamanho(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  return bytes < 1024 * 1024 ? `${numero(bytes / 1024, 1)} KB` : `${numero(bytes / 1024 / 1024, 1)} MB`;
}
