import assert from "node:assert/strict";
import { beforeEach, test } from "node:test";
import { paginaLimpa } from "./apoio.mjs";
import { estado } from "../ui/js/estado.js";
import { secaoEntrada } from "../ui/js/componentes/entrada.js";

const item = (chave, titulo) => ({ origem: "jira", chave, titulo, estado: "Aberta", tipo: "", responsavel: "", etiquetas: [], atualizado_em: "", url: "", descricao: "", task_id: null, mudou: false });
const pausa = () => new Promise((ok) => setTimeout(ok, 450));
const tela = () => document.getElementById("secao-entrada");
const pesquisar = (texto) => {
  const campo = document.getElementById("pesquisa-entrada");
  campo.value = texto;
  campo.dispatchEvent(new Event("input"));
};
let procurados;
let responder;
let n = 0;

function abrir(visao) {
  const pasta = `/p${n++}`; // projeto novo: pesquisa vazia
  estado.projeto = { pasta };
  estado.entrada = { pasta, itens: [], erros: [], atualizado_em: "", configurada: true, procura: true, intervalo_segundos: 60, ...visao };
  document.body.append(secaoEntrada());
}

beforeEach(() => {
  paginaLimpa();
  procurados = [];
  responder = async () => ({ itens: [], erros: [] });
  window.__TAURI__ = { core: { invoke: async (_, { args }) => (procurados.push(args.texto), responder(args.texto)) } };
});

test("acha fora da Entrada, sem repetir o que já está nela", async () => {
  abrir({ itens: [item("LOJA-1", "Cupom vencido")] });
  responder = async () => ({ itens: [item("LOJA-1", "Cupom vencido"), item("LOJA-9", "Cupom em dobro")], erros: [] });
  for (const parte of ["cup", "cupo", "cupom"]) pesquisar(parte);
  assert.match(tela().textContent, /Procurando em todas/);
  await pausa();
  assert.deepEqual(procurados, ["cupom"], "só depois da pausa, e uma vez");
  assert.deepEqual([...tela().querySelectorAll("li .mono")].map((c) => c.textContent), ["LOJA-1", "LOJA-9"]);
  assert.match(tela().textContent, /Fora da Entrada \(1\)/);

  tela().replaceWith(secaoEntrada()); // a atualização de cada minuto não procura de novo
  await pausa();
  assert.equal(procurados.length, 1);
  pesquisar("");
  assert.doesNotMatch(tela().textContent, /LOJA-9/);
});

test("uma resposta atrasada não aparece na pesquisa seguinte", async () => {
  abrir({});
  let soltar;
  responder = (texto) => (texto === "velha" ? new Promise((ok) => (soltar = ok)) : Promise.resolve({ itens: [item("LOJA-2", "Nova")], erros: [] }));
  pesquisar("velha");
  await pausa();
  pesquisar("nova");
  await pausa();
  soltar({ itens: [item("LOJA-3", "Velha")], erros: [] });
  await pausa();
  assert.match(tela().textContent, /LOJA-2/);
  assert.doesNotMatch(tela().textContent, /LOJA-3/);
});

test("sem fontes no projeto, procura assim mesmo; e diz quando falha ou não acha", async () => {
  abrir({ configurada: false });
  pesquisar("zz");
  await pausa();
  assert.equal(procurados.length, 0, "duas letras é pouco");
  pesquisar("nada disso");
  await pausa();
  assert.match(tela().textContent, /Nenhuma task com essas palavras/);
  responder = async () => ({ itens: [], erros: ["Jira: Falta o token do Jira (Integrações)."] });
  pesquisar("outra coisa");
  await pausa();
  assert.match(tela().textContent, /Falta o token/);

  paginaLimpa();
  abrir({ configurada: false, procura: false });
  assert.equal(document.getElementById("pesquisa-entrada"), null);
});
