import assert from "node:assert/strict";
import { beforeEach, test } from "node:test";
import { clicar, paginaLimpa, respirar } from "./apoio.mjs";
import { editorVisual } from "../ui/js/componentes/editor-visual.js";
import { aplicarMudancas, cartaoComSalvar, formulario, manterTela } from "../ui/js/componentes/nao-salvo.js";
import { h } from "../ui/js/dom.js";

beforeEach(paginaLimpa);

/** Um editor na tela, com o cursor no fim da linha que tem `onde`. */
function abrirEditor(texto, onde) {
  const editor = editorVisual({ texto, rotulo: "Spec", aoMudar: () => {} });
  document.body.append(editor.elemento);
  const raiz = editor.elemento.querySelector("[contenteditable]");
  const linha = [...raiz.querySelectorAll("li,p,td,h2")].findLast((el) => el.textContent.includes(onde));
  const cursor = document.createRange();
  cursor.selectNodeContents(linha);
  cursor.collapse(false);
  const selecao = document.getSelection();
  selecao.removeAllRanges();
  selecao.addRange(cursor);
  const evento = (tipo, dados) => raiz.dispatchEvent(Object.assign(new Event(tipo, { bubbles: true, cancelable: true }), dados));
  return {
    texto: editor.texto,
    tecla: (key, mais = {}) => evento("keydown", { key, ctrlKey: false, metaKey: false, shiftKey: false, ...mais }),
    enter: () => evento("beforeinput", { inputType: "insertParagraph" }),
    colar: (texto) => evento("paste", { clipboardData: { getData: (tipo) => (tipo === "text/plain" ? texto : ""), types: ["text/plain"], files: [] } }),
  };
}

test("Enter numa lista cria o próximo item, e num vazio sai dela", () => {
  const editor = abrirEditor("- um\n- dois", "dois");
  editor.enter();
  editor.colar("três");
  assert.equal(editor.texto(), "- um\n- dois\n- três");
  editor.enter();
  editor.enter();
  editor.colar("fora");
  assert.equal(editor.texto(), "- um\n- dois\n- três\n\nfora\n");
});

test("Enter depois de um critério numera o próximo", () => {
  const editor = abrirEditor("## Critérios de aceite\n\n- CA-01: vale 10%", "CA-01");
  editor.enter();
  assert.match(editor.texto(), /- CA-01: vale 10%\n- CA-02:/);
});

test("Tab recua o item e Shift+Tab volta", () => {
  const editor = abrirEditor("- um\n- dois", "dois");
  editor.tecla("Tab");
  assert.equal(editor.texto(), "- um\n  - dois");
  editor.tecla("Tab", { shiftKey: true });
  assert.equal(editor.texto(), "- um\n- dois");
});

test("Ctrl+Z desfaz e Ctrl+Y refaz", () => {
  const editor = abrirEditor("- um\n- dois", "dois");
  editor.tecla("Tab");
  editor.tecla("z", { ctrlKey: true });
  assert.equal(editor.texto(), "- um\n- dois");
  editor.tecla("y", { ctrlKey: true });
  assert.equal(editor.texto(), "- um\n  - dois");
});

test("colar Markdown vira documento, não texto cru", () => {
  const editor = abrirEditor("começo", "começo");
  editor.enter();
  editor.colar("## Regras\n\n- uma\n- outra");
  assert.equal(editor.texto(), "começo\n\n## Regras\n- uma\n- outra\n");
});

// --- O que você escreveu e não salvou -------------------------------------------------

test("o que não foi salvo segura a tela e volta quando você reabre", async () => {
  const montar = (form) => [h("input", { class: "campo-teste" }), form.situacao];
  const cartao = cartaoComSalvar("teste/1", montar);
  document.body.append(cartao);
  assert.equal(manterTela(document.body), false);

  cartao.querySelector("input").dispatchEvent(new Event("input", { bubbles: true }));
  assert.equal(manterTela(document.body), true);
  assert.equal(cartaoComSalvar("teste/1", montar), cartao, "reabrir devolve o mesmo cartão");

  cartao.querySelector("button").click();
  await clicar("Descartar");
  await respirar();
  assert.equal(manterTela(document.body), false);
  assert.notEqual(cartaoComSalvar("teste/1", montar), cartao);
});

test("salvar só solta se nada mudou enquanto gravava", async () => {
  const form = formulario("teste/2");
  form.mudou();
  await form.gravar(async () => form.mudou());
  assert.equal(form.sujo(), true);
  await form.gravar(async () => {});
  assert.equal(form.sujo(), false);
  form.mudou();
  await assert.rejects(form.gravar(async () => Promise.reject(new Error("disco cheio"))));
  assert.equal(form.sujo(), true, "um erro não perde o que você escreveu");
  form.soltar();
});

test("aplicarMudancas grava só o que você mudou", () => {
  const antes = { nota: 8, equipe: { qa: "opus", dev: "sonnet" }, lista: [1] };
  const depois = { nota: 9, equipe: { qa: "opus", dev: "haiku" }, lista: [1] };
  const atual = { nota: 8, equipe: { qa: "sonnet", dev: "sonnet" }, lista: [1, 2] };
  assert.deepEqual(aplicarMudancas(antes, depois, atual), { nota: 9, equipe: { qa: "sonnet", dev: "haiku" }, lista: [1, 2] });
});
