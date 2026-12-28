import assert from "node:assert/strict";
import { beforeEach, test } from "node:test";
import { paginaLimpa, respirar } from "./apoio.mjs";
import { cartaoAnexosDaTask } from "../ui/js/componentes/anexos-task.js";

const nada = { arquivos: [], buscados_em: null, faltam: [] };
const trazidos = {
  arquivos: [
    { nome: "tela.png", caminho: ".memoria/tasks/001/anexos/tela.png", bytes: 2048, legivel: true },
    { nome: "contrato.docx", caminho: "c", bytes: 10, legivel: false },
  ],
  buscados_em: "2026-12-20T10:00:00-03:00",
  faltam: [{ nome: "video.mp4", motivo: "Passa de 10 MB." }],
};
let n = 0;
const nova = (etapa, anexos = nada) => ({ task: { id: `00${n++}`, etapa, origem: { origem: "jira", chave: "LOJA-1", url: "https://j/browse/LOJA-1" } }, anexos });
const cartao = () => document.getElementById("cartao-anexos");
const botao = (texto) => [...cartao().querySelectorAll("button")].find((b) => b.textContent === texto);

beforeEach(paginaLimpa);

test("numa task nova, busca sozinho e uma vez só", async () => {
  let buscas = 0;
  let responder;
  const abertos = [];
  const acoes = { carregar: () => (buscas++, new Promise((ok) => (responder = ok))), abrir: (a) => abertos.push(a.nome) };
  const v = nova("especificar");
  document.body.append(cartaoAnexosDaTask(v, acoes));
  await respirar();
  assert.match(cartao().textContent, /buscando/);
  // A tela inteira se redesenha no meio da busca.
  cartao().replaceWith(cartaoAnexosDaTask(v, acoes));
  await respirar();
  responder(trazidos);
  await respirar();
  assert.equal(buscas, 1);
  assert.match(cartao().querySelector("summary").textContent, /Anexos do Jira · 2.*1 não veio/);
  assert.match(cartao().textContent, /video\.mp4.*Passa de 10 MB/);
  assert.match(cartao().textContent, /contrato\.docx.*os agentes não leem/);
  botao("Abrir").click();
  assert.deepEqual(abertos, ["tela.png"]);
});

test("se a busca falha, dá para tentar de novo, sem insistir sozinho", async () => {
  let buscas = 0;
  const acoes = { carregar: async () => (buscas++, null) };
  const v = nova("especificar");
  document.body.append(cartaoAnexosDaTask(v, acoes));
  await respirar();
  cartao().replaceWith(cartaoAnexosDaTask(v, acoes));
  await respirar();
  assert.equal(buscas, 1);
  botao("Buscar anexos").click();
  await respirar();
  assert.equal(buscas, 2);
});

test("task antiga só busca se você pedir, e a que não veio de fora não tem o cartão", async () => {
  document.body.append(cartaoAnexosDaTask(nova("qa"), { carregar: () => assert.fail("buscou sozinho") }));
  await respirar();
  assert.ok(botao("Buscar anexos"));
  assert.equal(cartaoAnexosDaTask({ task: { id: "1", etapa: "qa", origem: null }, anexos: nada }, {}), null);
});

test("a resposta de uma task não aparece na outra", async () => {
  let responder;
  document.body.append(cartaoAnexosDaTask(nova("especificar"), { carregar: () => new Promise((ok) => (responder = ok)) }));
  await respirar();
  cartao().replaceWith(cartaoAnexosDaTask(nova("qa"), { carregar: async () => null }));
  responder(trazidos);
  await respirar();
  assert.doesNotMatch(cartao().textContent, /tela\.png/);
});
