/**
 * Um leitor de Markdown pequeno, para ver a spec (e outros .md) formatados.
 *
 * Cobre o que as specs usam: títulos, parágrafos, listas (com caixas [ ] e [x],
 * numeradas e uma dentro da outra), citações, blocos de código, tabelas, linha
 * horizontal, `código`, **negrito**, *itálico* e [links](url). Comentários
 * <!-- --> somem (são dicas do modelo da spec).
 *
 * Seguro por construção: monta elementos com `h()` e põe texto como texto. Nada
 * do arquivo vira HTML, então um .md não consegue injetar script na tela.
 *
 * Dois usos, a mesma leitura:
 * - `renderizarMarkdown`: só para ver (spec da task, propostas; PC e celular);
 * - `lerBlocos` com uma `Leitura`: para o editor visual. Aí os comentários
 *   aparecem como dica, a quebra de linha é mantida e cada bloco é anotado com o
 *   trecho do arquivo de onde veio (veja markdown-escrever.ts).
 */

import { type Filho, h } from "./dom.js";

/** Desenha o Markdown dentro de um `<div class="markdown">`. */
export function renderizarMarkdown(md: string): HTMLElement {
  const linhas = semComentarios(md).replace(/\r\n/g, "\n").split("\n");
  return h("div", { class: "markdown" }, lerBlocos(linhas));
}

function semComentarios(md: string): string {
  return md.replace(/<!--[\s\S]*?(-->|$)/g, "");
}

// ---------------------------------------------------------------------------
// A leitura para editar
// ---------------------------------------------------------------------------

/** De onde um elemento veio no arquivo. */
export interface Trecho {
  el: HTMLElement;
  /** O texto exato, como está no arquivo. */
  fonte: string;
  /** A posição entre os irmãos (0 = o primeiro). */
  ordem: number;
  /** O que separa este bloco do anterior (quebras e linhas vazias). */
  espaco: string;
}

/**
 * O que a leitura para editar guarda. Cada comentário vira uma marca de um
 * caractere especial + número: assim ele passa inteiro pela leitura linha a
 * linha, mesmo ocupando várias.
 */
export interface Leitura {
  comentarios: string[];
  trechos: Trecho[];
  /** O que sobra depois do último bloco (normalmente só a quebra final). */
  cauda: string;
}

const MARCA = /\uE000(\d+)\uE001/g;
const SO_MARCAS = /^(\uE000\d+\uE001\s*)+$/;

/** Lê o Markdown para o editor visual. */
export function lerParaEditar(md: string): { blocos: HTMLElement[]; leitura: Leitura } {
  const leitura: Leitura = { comentarios: [], trechos: [], cauda: "" };
  const marcado = md.replace(/\r\n/g, "\n").replace(/<!--[\s\S]*?(-->|$)/g, (c) => `\uE000${leitura.comentarios.push(c) - 1}\uE001`);
  return { blocos: lerBlocos(marcado.split("\n"), leitura, true), leitura };
}

/** Devolve os comentários ao lugar das marcas. */
function restaurar(texto: string, leitura: Leitura | null): string {
  return leitura ? texto.replace(MARCA, (marca, n: string) => leitura.comentarios[Number(n)] ?? marca) : texto;
}

// ---------------------------------------------------------------------------
// Blocos (uma passada pelas linhas)
// ---------------------------------------------------------------------------

/** O marcador de um item de lista: "- ", "* ", "1. "… (vazio também: "-"). */
const MARCADOR = /^([-*+]|\d{1,9}[.)])(\s+|$)/;
/** Abre um bloco de código: ``` e a linguagem (com outra crase na linha, é texto). */
const CERCA = /^(`{3,})([^`]*)$/;
/** A segunda linha de uma tabela: "|---|:--:|". */
const SEPARADOR = /^\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?$/;
const LINHA_HORIZONTAL = /^(-{3,}|\*{3,}|_{3,})$/;

function lerBlocos(linhas: string[], leitura: Leitura | null = null, raiz = false): HTMLElement[] {
  const saida: HTMLElement[] = [];
  let i = 0;
  let fimAnterior = 0;

  /** Guarda o bloco das linhas `inicio` até `i` (sem ela). */
  const guardar = (inicio: number, el: HTMLElement) => {
    if (leitura) {
      const vazias = linhas.slice(fimAnterior, inicio).map((l) => `${l}\n`).join("");
      leitura.trechos.push({
        el,
        fonte: restaurar(linhas.slice(inicio, i).join("\n"), leitura),
        ordem: saida.length,
        espaco: saida.length ? `\n${vazias}` : vazias,
      });
    }
    fimAnterior = i;
    saida.push(el);
  };

  while (i < linhas.length) {
    const inicio = i;
    const atual = linhas[i].trim();

    if (atual === "") {
      i++;
      continue;
    }

    // Comentário numa linha só dele (só ao editar; ao ver, já saiu): vira uma dica.
    if (leitura && SO_MARCAS.test(atual)) {
      i++;
      guardar(inicio, dica("div", atual, leitura));
      continue;
    }

    // Bloco de código: ``` até o próximo ```
    const cerca = CERCA.exec(atual);
    if (cerca) {
      i = fimDaCerca(linhas, i);
      const fechou = i - 1 > inicio && fechaCerca(linhas[i - 1], cerca[1]);
      const codigo = linhas.slice(inicio + 1, fechou ? i - 1 : i).join("\n");
      guardar(inicio, h("pre", leitura ? { "data-lingua": cerca[2].trim() || null } : null, h("code", null, restaurar(codigo, leitura))));
      continue;
    }

    // Título: # a ######
    const titulo = /^(#{1,6})(?:\s+(.*))?$/.exec(atual);
    if (titulo) {
      const nivel = Math.min(titulo[1].length, 4) as 1 | 2 | 3 | 4;
      i++;
      guardar(inicio, h(`h${nivel}` as "h1", titulo[1].length > 4 ? { "data-nivel": titulo[1].length } : null, inline(titulo[2] ?? "", leitura)));
      continue;
    }

    // Linha horizontal
    if (LINHA_HORIZONTAL.test(atual)) {
      i++;
      guardar(inicio, h("hr"));
      continue;
    }

    // Tabela: linha com | seguida de |---|
    if (atual.startsWith("|") && i + 1 < linhas.length && SEPARADOR.test(linhas[i + 1].trim())) {
      const separador = linhas[i + 1].trim();
      i += 2;
      const corpo: string[] = [];
      while (i < linhas.length && linhas[i].trim().startsWith("|")) corpo.push(linhas[i++].trim());
      const linhaDaTabela = (linha: string, tag: "th" | "td") => {
        const tr = h("tr", null, celulas(linha).map((c) => h(tag, null, inline(c, leitura))));
        leitura?.trechos.push({ el: tr, fonte: restaurar(linha, leitura), ordem: 0, espaco: "" });
        return tr;
      };
      guardar(
        inicio,
        h(
          "div",
          { class: "tabela-envoltorio" },
          h(
            "table",
            { class: "tabela", "data-separador": leitura ? separador : null },
            h("thead", null, linhaDaTabela(atual, "th")),
            h("tbody", null, corpo.map((l) => linhaDaTabela(l, "td"))),
          ),
        ),
      );
      continue;
    }

    // Citação: linhas com >
    if (atual.startsWith(">")) {
      const citacao: string[] = [];
      while (i < linhas.length && linhas[i].trim().startsWith(">")) citacao.push(linhas[i++].trim().replace(/^>\s?/, ""));
      guardar(inicio, h("blockquote", null, lerBlocos(citacao, leitura)));
      continue;
    }

    // Lista (com marcadores ou numerada). Linhas mais recuadas continuam o item.
    if (MARCADOR.test(atual)) {
      const recuo = recuoDe(linhas[i]);
      const numerada = /^\d/.test(atual);
      const itens: HTMLElement[] = [];
      while (i < linhas.length && ehItem(linhas[i], recuo) && /^\d/.test(linhas[i].trim()) === numerada) {
        const comeco = i++;
        while (i < linhas.length && linhas[i].trim() !== "" && recuoDe(linhas[i]) > 0 && !ehItem(linhas[i], recuo)) {
          i = CERCA.test(linhas[i].trim()) ? fimDaCerca(linhas, i) : i + 1;
        }
        const item = itemDeLista(linhas.slice(comeco, i), leitura);
        leitura?.trechos.push({ el: item, fonte: restaurar(linhas.slice(comeco, i).join("\n"), leitura), ordem: itens.length, espaco: "\n" });
        itens.push(item);
      }
      const primeiro = numerada ? Number.parseInt(atual, 10) : 1;
      guardar(inicio, h(numerada ? "ol" : "ul", { start: primeiro !== 1 ? primeiro : null }, itens));
      continue;
    }

    // Parágrafo: junta as linhas até uma vazia ou outro tipo de bloco.
    const paragrafo = [linhas[i++].trim()];
    while (i < linhas.length && linhas[i].trim() !== "" && !inicioDeBloco(linhas[i].trim())) paragrafo.push(linhas[i++].trim());
    // Ao editar, cada linha continua sendo uma linha (o app lê a spec linha a linha).
    guardar(inicio, h("p", null, leitura ? comQuebras(paragrafo, leitura) : inline(paragrafo.join(" "), null)));
  }
  if (leitura && raiz) leitura.cauda = saida.length ? linhas.slice(fimAnterior).map((l) => `\n${l}`).join("") : linhas.join("\n");
  return saida;
}

/** O índice depois do ``` que fecha o bloco aberto na linha `i` (ou o fim do arquivo). */
function fimDaCerca(linhas: string[], i: number): number {
  const cerca = CERCA.exec(linhas[i++].trim())?.[1] ?? "```";
  while (i < linhas.length && !fechaCerca(linhas[i], cerca)) i++;
  return Math.min(i + 1, linhas.length);
}

function fechaCerca(linha: string, cerca: string): boolean {
  return /^`+$/.test(linha.trim()) && linha.trim().length >= cerca.length;
}

function recuoDe(linha: string): number {
  return linha.replace(/\t/g, "  ").search(/\S|$/);
}

/** É um item desta lista? (Um marcador mais recuado é de uma lista de dentro.) */
function ehItem(linha: string, recuo: number): boolean {
  const atual = linha.trim();
  return MARCADOR.test(atual) && !LINHA_HORIZONTAL.test(atual) && recuoDe(linha) <= recuo + 1;
}

function inicioDeBloco(atual: string): boolean {
  return /^(#{1,6}(\s|$)|>|[-*+]\s|\d+[.)]\s|\|)/.test(atual) || CERCA.test(atual) || LINHA_HORIZONTAL.test(atual) || SO_MARCAS.test(atual);
}

/** "| a | b |" → ["a", "b"] */
export function celulas(linha: string): string[] {
  return linha
    .replace(/^\|/, "")
    .replace(/(?<!\\)\|$/, "")
    .split(/(?<!\\)\|/)
    .map((c) => c.trim().replace(/\\\|/g, "|"));
}

/** Item de lista; `[ ]`/`[x]` viram caixas. Uma lista mais recuada fica dentro dele. */
function itemDeLista(linhas: string[], leitura: Leitura | null): HTMLElement {
  const [, marcador] = MARCADOR.exec(linhas[0].trim()) ?? ["", "-"];
  let primeira = linhas[0].trim().replace(MARCADOR, "");
  const caixa = /^\[( |x|X)\](\s+|$)/.exec(primeira);
  if (caixa) primeira = primeira.slice(caixa[0].length);

  // Até a primeira lista (ou código) de dentro é o texto do item; dali em diante, blocos.
  const resto = linhas.slice(1);
  const corte = resto.findIndex((l) => MARCADOR.test(l.trim()) || CERCA.test(l.trim()));
  const texto = [primeira, ...(corte < 0 ? resto : resto.slice(0, corte)).map((l) => l.trim())];
  const dentro = corte < 0 ? [] : resto.slice(corte);
  const recuo = Math.min(...dentro.filter((l) => l.trim()).map(recuoDe));
  const blocos = dentro.length ? lerBlocos(dentro.map((l) => l.replace(/\t/g, "  ").slice(Math.min(recuo, recuoDe(l)))), leitura) : [];

  const marcada = caixa?.[1].toLowerCase() === "x";
  // O marcador menos comum ("*", "1)") é lembrado, para um item editado não mudar de estilo.
  const estilo = leitura && !/^(-|\d+\.)$/.test(marcador) ? marcador.slice(-1) : null;
  return h(
    "li",
    { class: caixa ? `tarefa ${marcada ? "feita" : ""}`.trim() : null, "data-marcador": estilo },
    // Ao editar, a caixa é desenhada pelo CSS: um elemento no meio do texto atrapalharia o cursor.
    caixa && !leitura ? [h("span", { class: "caixa", "aria-hidden": "true" }, marcada ? "☑" : "☐"), " "] : null,
    comQuebras(texto, leitura),
    blocos,
  );
}

function comQuebras(linhas: string[], leitura: Leitura | null): Filho[] {
  return linhas.flatMap((linha, i) => (i === 0 ? inline(linha, leitura) : [h("br"), ...inline(linha, leitura)]));
}

/** Um comentário do arquivo, mostrado como dica (não se edita; o texto exato fica em `data-md`). */
function dica(tag: "div" | "span", marcas: string, leitura: Leitura): HTMLElement {
  const md = restaurar(marcas, leitura);
  const texto = md.replace(/<!--\s*|\s*-->/g, "").trim();
  return h(tag, { class: "dica", contenteditable: "false", "data-md": md }, texto);
}

// ---------------------------------------------------------------------------
// Dentro da linha: `código`, **negrito**, *itálico*, [link](url)
// ---------------------------------------------------------------------------

/**
 * Os padrões, do mais forte ao mais fraco. Cada um vira um elemento.
 *
 * O `*` só abre itálico ou negrito antes de texto, e o `_` só fora de uma
 * palavra: assim `migrations/**`, `*.lock` e `nome_da_variavel` ficam como são.
 */
const PADRAO_INLINE = new RegExp(
  [
    "(`[^`]+`)",
    "((?<!\\*)\\*\\*(?![\\s/,.;:)*])(?:[^*]|\\*(?!\\*))+(?<![\\s/])\\*\\*)",
    "((?<![\\d*/])\\*(?![\\s/,.;:)*])[^*]*(?<![\\s/])\\*(?!\\*)|(?<![\\p{L}\\p{N}_])_(?![\\s_])[^_]*(?<!\\s)_(?![\\p{L}\\p{N}_]))",
    "(\\[[^\\]]+\\]\\([^)\\s]+\\))",
    "(\\uE000\\d+\\uE001)",
  ].join("|"),
  "u",
);

export function inline(texto: string, leitura: Leitura | null = null): Filho[] {
  texto = texto.replace(/^\\(?=```)/, ""); // "\```" no começo da linha é texto (veja `textoDeBloco` em markdown-escrever.ts)
  const partes: Filho[] = [];
  let inicio = 0;
  while (inicio < texto.length) {
    // Procura no texto inteiro (não num pedaço), para o padrão ver o caractere anterior.
    const padrao = new RegExp(PADRAO_INLINE.source, "gu");
    padrao.lastIndex = inicio;
    const achado = padrao.exec(texto);
    if (!achado) {
      partes.push(texto.slice(inicio));
      break;
    }
    if (achado.index > inicio) partes.push(texto.slice(inicio, achado.index));
    const m = achado[0];
    if (achado[1]) partes.push(h("code", null, restaurar(m.slice(1, -1), leitura)));
    else if (achado[2]) partes.push(h("strong", null, inline(m.slice(2, -2), leitura)));
    else if (achado[3]) partes.push(h("em", { "data-m": leitura && m[0] === "_" ? "_" : null }, inline(m.slice(1, -1), leitura)));
    else if (achado[4]) {
      const [, rotulo, url] = /^\[([^\]]+)\]\(([^)]+)\)$/.exec(m) ?? ["", m, ""];
      // O link não navega dentro do app (sairia da tela); mostra o endereço ao passar o mouse.
      partes.push(h("span", { class: "link", title: restaurar(url, leitura) }, inline(rotulo, leitura)));
    } else if (leitura) partes.push(dica("span", m, leitura));
    inicio = achado.index + m.length;
  }
  return partes;
}
