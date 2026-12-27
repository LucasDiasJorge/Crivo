import assert from "node:assert/strict";
import { test } from "node:test";
import "./apoio.mjs";
import { definir, estado } from "../ui/js/estado.js";
import { andar, anotarLugar, esquecerTask, podeAvancar, podeVoltar } from "../ui/js/lugares.js";
import { TelasSobDemanda } from "../ui/js/telas/sob-demanda.js";
import { definirSpecPendente, salvarSpecPendente } from "../ui/js/spec-pendente.js";

test("cada tela é buscada uma vez, e só quando precisa", async () => {
  const buscadas = [];
  const tela = (nome) => async () => (buscadas.push(nome), () => nome);
  const telas = new TelasSobDemanda({ inicio: tela("inicio"), task: tela("task") });
  assert.equal(telas.pronta("task"), undefined);
  await Promise.all([telas.trazer("task"), telas.trazer("task")]);
  assert.equal(telas.pronta("task")(), "task");
  assert.deepEqual(buscadas, ["task"]);
});

test("o que falta gravar da spec vai antes de qualquer outra coisa mexer nela", async () => {
  let gravou = 0;
  await salvarSpecPendente();
  definirSpecPendente(async () => void gravou++);
  await salvarSpecPendente();
  assert.equal(gravou, 1);
  definirSpecPendente(null);
  await salvarSpecPendente();
  assert.equal(gravou, 1);
});

test("voltar e avançar andam pelos lugares, e a task excluída sai do caminho", async () => {
  const ir = (tela, id) => (definir({ tela, projeto: { pasta: "/p" }, visao: id ? { task: { id } } : null }), anotarLugar());
  const reabertos = [];
  const reabrir = async (l) => {
    reabertos.push(l.taskId ?? l.tela);
    ir(l.tela, l.taskId); // reabrir muda o estado, mas não empilha outra vez
  };
  ir("projeto");
  ir("task", "T1");
  ir("projeto");
  ir("task", "T2");
  await andar(-1, reabrir);
  await andar(-1, reabrir);
  assert.deepEqual([reabertos, podeAvancar()], [["projeto", "T1"], true]);
  await andar(1, reabrir);
  esquecerTask("/p", "T1");
  assert.equal(podeVoltar(), false, "sem a T1 no meio, os dois lugares iguais viram um");
  await andar(1, reabrir);
  assert.equal(estado.visao.task.id, "T2");
  assert.equal(podeAvancar(), false);
});
