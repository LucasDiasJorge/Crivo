import assert from "node:assert/strict";
import { test } from "node:test";
import "./apoio.mjs";
import { renderizarMarkdown } from "../ui/js/markdown.js";
import { carregarMarkdown, escreverMarkdown } from "../ui/js/markdown-escrever.js";

const html = (md) => renderizarMarkdown(md).innerHTML;

/** O texto depois de abrir e salvar no editor visual. */
function idaEVolta(md) {
  const raiz = document.createElement("div");
  carregarMarkdown(raiz, md);
  return escreverMarkdown(raiz);
}

test("desenha títulos, listas, tabelas e código", () => {
  const el = renderizarMarkdown("# Cupom\n\n- um\n  - dentro\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```ts\nconst x = 1;\n```\n\n**forte** e `código`");
  const conta = (seletor) => el.querySelectorAll(seletor).length;
  assert.deepEqual([conta("h1"), conta("ul ul li"), conta("tr"), conta("pre"), conta("strong")], [1, 1, 2, 1, 1]);
});

test("o que vem da IA nunca vira HTML nem link perigoso", () => {
  assert.doesNotMatch(html('<img src=x onerror="alert(1)">'), /<img/);
  assert.doesNotMatch(html("[clique](javascript:alert(1))"), /href="javascript/);
});

const SPEC = `# Cupom de desconto

> Só para clientes novos

## Critérios de aceite

- CA-01: um cupom válido dá 10%
- CA-02: um vencido não dá nada
  - e avisa por quê

1. Abra o carrinho
2. Digite o cupom

- [ ] falta
- [x] feito

| Cupom | Desconto |
|---|---|
| NOVO10 | 10% |

\`\`\`json
{ "cupom": "NOVO10" }
\`\`\`

Um parágrafo com **forte**, *leve* e \`código\`.`;

test("abrir e salvar no editor visual não muda a spec", () => {
  assert.equal(idaEVolta(SPEC), SPEC);
});

for (const linha of SPEC.split("\n\n")) {
  test(`ida e volta: ${linha.split("\n")[0]}`, () => assert.equal(idaEVolta(linha), linha));
}
