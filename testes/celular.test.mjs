import assert from "node:assert/strict";
import { beforeEach, test } from "node:test";
import "./apoio.mjs";
import { conectar, conexaoSalva, pc } from "../mobile/ui/js/mobile/src/api.js";

/** O que saiu para a rede, e o que o PC de mentira responde. */
let pedidos;
let resposta;

beforeEach(() => {
  localStorage.clear();
  pedidos = [];
  resposta = { status: 200, corpo: {}, versao: "2.0.0" };
  globalThis.fetch = async (url, { headers, body }) => {
    pedidos.push({ url, headers, corpo: body && JSON.parse(body) });
    return new Response(JSON.stringify(resposta.corpo), { status: resposta.status, headers: resposta.versao ? { "Crivo-Versao": resposta.versao } : {} });
  };
});

test("conectar confere com o PC, e os comandos levam o código e a versão", async () => {
  await conectar("192.168.0.12", " ABCD-EF12 ");
  await pc.abrirTask("/projeto", "001");
  assert.deepEqual(pedidos.map((p) => p.url), ["http://192.168.0.12:7420/api/ping", "http://192.168.0.12:7420/api/abrir_task"]);
  assert.equal(pedidos[1].headers.Authorization, "Bearer ABCD-EF12");
  assert.match(pedidos[1].headers["Crivo-Versao"], /^\d+\.\d+\.\d+$/);
  assert.deepEqual(pedidos[1].corpo, { pasta: "/projeto", task_id: "001" });
});

test("um PC de antes da 2.0 não conecta, e a tela diz o que fazer", async () => {
  resposta.versao = null;
  await assert.rejects(conectar("192.168.0.12", "ABCD"), /Atualize o PC e o celular/);
  assert.equal(await conexaoSalva(), null);
});

test("o erro do PC chega com a mensagem dele", async () => {
  resposta = { status: 400, corpo: { erro: "As versões do Crivo são diferentes." }, versao: "2.1.0" };
  await assert.rejects(conectar("192.168.0.12", "ABCD"), /As versões do Crivo são diferentes/);
});
