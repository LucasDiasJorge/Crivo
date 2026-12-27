import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { afterEach, test } from "node:test";
import "./apoio.mjs";
import { custo, custoDaTask, duracao, h, tamanho, tokens } from "../ui/js/dom.js";
import { t, traduzir } from "../ui/js/i18n.js";

const PASTA = new URL("../ui/i18n/", import.meta.url);
const dicionarios = Object.fromEntries(readdirSync(PASTA).map((a) => [a.slice(0, 2), JSON.parse(readFileSync(new URL(a, PASTA), "utf8"))]));

function falar(idioma) {
  window.__IDIOMA__ = idioma;
  window.__I18N__ = dicionarios[idioma];
}
afterEach(() => falar("pt"));

/** O Intl separa com espaço que não quebra. */
const comEspaco = (texto) => texto.replace(/\u00a0/g, " ");

test("dinheiro, tokens, tempo e tamanho como se escreve em português", () => {
  assert.equal(comEspaco(custo(0.4213)), "US$ 0,42");
  assert.equal(comEspaco(custo(-0)), "US$ 0,00");
  assert.deepEqual([tokens(999), tokens(128_400), tokens(2_500_000)], ["999 tokens", "128,4 mil tokens", "2,50 mi tokens"]);
  assert.deepEqual([duracao(59_400), duracao(93_500)], ["59s", "1m34s"]);
  assert.deepEqual([tamanho(1023), tamanho(2048), tamanho(3 * 1024 * 1024)], ["1023 B", "2,0 KB", "3,0 MB"]);
});

test("sem o preço do Copilot, a task não parece de graça", () => {
  assert.equal(custoDaTask(0, true), "custo não informado");
  assert.equal(comEspaco(custoDaTask(0.42, true)), "US$ 0,42+");
  assert.equal(comEspaco(custoDaTask(0)), "US$ 0,00");
});

test("t() preenche os valores e, sem tradução, fica em português", () => {
  assert.equal(t("Rodando {v}", { v: "npm test" }), "Rodando npm test");
  falar("en");
  assert.equal(t("Geral"), "General");
  assert.equal(t("Frase que ninguém traduziu"), "Frase que ninguém traduziu");
});

test("traduzir() acha a frase do Rust pelo modelo e traduz as partes", () => {
  falar("en");
  window.__I18N__ = { "{0} → {1}.": "{0} → {1}.", "Concluída": "Done", "Nota {0}, mínima {1}.": "Score {0}, minimum {1}.", "Falhou {0}": "Failed {0}", "Falhou o teste {0}": "Test {0} failed" };
  assert.equal(traduzir("Nota 7.5, mínima 8."), "Score 7.5, minimum 8.");
  assert.equal(traduzir("QA → Concluída."), "QA → Done.");
  assert.equal(traduzir("Falhou o teste do cupom"), "Test do cupom failed", "vale o modelo com mais texto fixo");
  assert.equal(traduzir("Nota 7.5, mínima 8.\nConcluída"), "Score 7.5, minimum 8.\nDone");
});

test("cada tradução usa os mesmos marcadores da frase", () => {
  // O plural ("critério{v}") cada idioma faz do seu jeito.
  const marcadores = (texto) => [...new Set(texto.replace(/(?<=\p{L})\{v\}/gu, "").match(/\{\w+\}/g))].sort();
  for (const [idioma, frases] of Object.entries(dicionarios)) {
    for (const [frase, traducao] of Object.entries(frases)) assert.deepEqual(marcadores(traducao), marcadores(frase), `${idioma}: ${frase}`);
  }
});

test("h() põe texto como texto, liga eventos e ignora o que não existe", () => {
  let cliques = 0;
  const el = h("button", { class: "botao", disabled: false, title: null, onclick: () => cliques++ }, "<b>oi</b>", null, false, [1, ["dois"]]);
  el.click();
  assert.equal(cliques, 1);
  assert.equal(el.outerHTML, '<button class="botao">&lt;b&gt;oi&lt;/b&gt;1dois</button>');
});
