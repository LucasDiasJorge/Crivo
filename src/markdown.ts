/**
 * Um leitor de Markdown pequeno, para ver a spec (e outros .md) formatados.
 *
 * Cobre o que as specs usam: títulos, parágrafos, listas (com caixas [ ] e [x]),
 * listas numeradas, citações, blocos de código, tabelas, linha horizontal,
 * `código`, **negrito**, *itálico* e [links](url). Comentários <!-- --> somem
 * (são dicas do modelo da spec).
 *
 * Seguro por construção: monta elementos com `h()` e põe texto como texto. Nada
 * do arquivo vira HTML, então um .md não consegue injetar script na tela.
 *
 * Usado pelo app do PC (spec da task, propostas) e pelo do celular.
 */

import { type Filho, h } from "./dom.js";

/** Desenha o Markdown dentro de um `<div class="markdown">`. */
export function renderizarMarkdown(md: string): HTMLElement {
  const linhas = semComentarios(md).replace(/\r\n/g, "\n").split("\n");
  return h("div", { class: "markdown" }, blocos(linhas));
}

function semComentarios(md: string): string {
  return md.replace(/<!--[\s\S]*?(-->|$)/g, "");
}

// ---------------------------------------------------------------------------
// Blocos (uma passada pelas linhas)
// ---------------------------------------------------------------------------

function blocos(linhas: string[]): HTMLElement[] {
  const saida: HTMLElement[] = [];
  let i = 0;
  while (i < linhas.length) {
    const linha = linhas[i];
    const atual = linha.trim();

    if (atual === "") {
      i++;
      continue;
    }

    // Bloco de código: ``` até o próximo ```
    if (atual.startsWith("```")) {
      const codigo: string[] = [];
      i++;
      while (i < linhas.length && !linhas[i].trim().startsWith("```")) codigo.push(linhas[i++]);
      i++; // pula o ``` de fechamento
      saida.push(h("pre", null, h("code", null, codigo.join("\n"))));
      continue;
    }

    // Título: # a ######
    const titulo = /^(#{1,6})\s+(.*)$/.exec(atual);
    if (titulo) {
      const nivel = Math.min(titulo[1].length, 4) as 1 | 2 | 3 | 4;
      saida.push(h(`h${nivel}` as "h1", null, inline(titulo[2])));
      i++;
      continue;
    }

    // Linha horizontal
    if (/^(-{3,}|\*{3,}|_{3,})$/.test(atual)) {
      saida.push(h("hr"));
      i++;
      continue;
    }

    // Tabela: linha com | seguida de |---|
    if (atual.startsWith("|") && i + 1 < linhas.length && /^\|?\s*:?-{3,}/.test(linhas[i + 1].trim())) {
      const corpo: string[][] = [];
      const cabecalho = celulas(atual);
      i += 2;
      while (i < linhas.length && linhas[i].trim().startsWith("|")) corpo.push(celulas(linhas[i++].trim()));
      saida.push(
        h(
          "div",
          { class: "tabela-envoltorio" },
          h(
            "table",
            { class: "tabela" },
            h("thead", null, h("tr", null, cabecalho.map((c) => h("th", null, inline(c))))),
            h("tbody", null, corpo.map((linhaTabela) => h("tr", null, linhaTabela.map((c) => h("td", null, inline(c)))))),
          ),
        ),
      );
      continue;
    }

    // Citação: linhas com >
    if (atual.startsWith(">")) {
      const citacao: string[] = [];
      while (i < linhas.length && linhas[i].trim().startsWith(">")) citacao.push(linhas[i++].trim().replace(/^>\s?/, ""));
      saida.push(h("blockquote", null, blocos(citacao)));
      continue;
    }

    // Lista (com marcadores ou numerada). Linhas mais recuadas continuam o item.
    if (/^([-*+]|\d+[.)])\s/.test(atual)) {
      const numerada = /^\d/.test(atual);
      const itens: string[] = [];
      while (i < linhas.length) {
        const l = linhas[i];
        const lt = l.trim();
        if (/^([-*+]|\d+[.)])\s/.test(lt) && !/^\s{2,}/.test(l)) itens.push(lt.replace(/^([-*+]|\d+[.)])\s/, ""));
        else if (lt !== "" && /^\s+/.test(l) && itens.length) itens[itens.length - 1] += `\n${lt}`;
        else break;
        i++;
      }
      saida.push(h(numerada ? "ol" : "ul", null, itens.map(itemDeLista)));
      continue;
    }

    // Parágrafo: junta as linhas até uma vazia ou outro tipo de bloco.
    const paragrafo: string[] = [];
    while (i < linhas.length && linhas[i].trim() !== "" && !inicioDeBloco(linhas[i].trim())) paragrafo.push(linhas[i++].trim());
    saida.push(h("p", null, inline(paragrafo.join(" "))));
  }
  return saida;
}

function inicioDeBloco(atual: string): boolean {
  return /^(#{1,6}\s|```|>|[-*+]\s|\d+[.)]\s|\|)/.test(atual) || /^(-{3,}|\*{3,})$/.test(atual);
}

/** "| a | b |" → ["a", "b"] */
function celulas(linha: string): string[] {
  return linha
    .replace(/^\|/, "")
    .replace(/\|$/, "")
    .split(/(?<!\\)\|/)
    .map((c) => c.trim().replace(/\\\|/g, "|"));
}

/** Item de lista; `[ ]`/`[x]` viram caixas (só de ver). */
function itemDeLista(texto: string): HTMLElement {
  const caixa = /^\[( |x|X)\]\s*/.exec(texto);
  if (caixa) {
    const marcada = caixa[1].toLowerCase() === "x";
    return h(
      "li",
      { class: `tarefa ${marcada ? "feita" : ""}` },
      h("span", { class: "caixa", "aria-hidden": "true" }, marcada ? "☑" : "☐"),
      " ",
      linhasDoItem(texto.slice(caixa[0].length)),
    );
  }
  return h("li", null, linhasDoItem(texto));
}

function linhasDoItem(texto: string): Filho[] {
  return texto.split("\n").flatMap((parte, i) => (i === 0 ? inline(parte) : [h("br"), ...inline(parte)]));
}

// ---------------------------------------------------------------------------
// Dentro da linha: `código`, **negrito**, *itálico*, [link](url)
// ---------------------------------------------------------------------------

/** Os padrões, do mais forte ao mais fraco. Cada um vira um elemento. */
const PADRAO_INLINE = /(`[^`]+`)|(\*\*[^*]+\*\*)|(\*[^*\s][^*]*\*|_[^_\s][^_]*_)|(\[[^\]]+\]\([^)\s]+\))/;

function inline(texto: string): Filho[] {
  const partes: Filho[] = [];
  let resto = texto;
  while (resto) {
    const achado = PADRAO_INLINE.exec(resto);
    if (!achado) {
      partes.push(resto);
      break;
    }
    if (achado.index > 0) partes.push(resto.slice(0, achado.index));
    const m = achado[0];
    if (achado[1]) partes.push(h("code", null, m.slice(1, -1)));
    else if (achado[2]) partes.push(h("strong", null, inline(m.slice(2, -2))));
    else if (achado[3]) partes.push(h("em", null, inline(m.slice(1, -1))));
    else if (achado[4]) {
      const [, rotulo, url] = /^\[([^\]]+)\]\(([^)]+)\)$/.exec(m) ?? ["", m, ""];
      // O link não navega dentro do app (sairia da tela); mostra o endereço ao passar o mouse.
      partes.push(h("span", { class: "link", title: url }, inline(rotulo)));
    }
    resto = resto.slice(achado.index + m.length);
  }
  return partes;
}
