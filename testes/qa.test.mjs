import assert from "node:assert/strict";
import { beforeEach, test } from "node:test";
import { clicar, escrever, paginaLimpa, respirar } from "./apoio.mjs";
import { linhasDoQa, oQueFalta, placar, rotuloRetestar, tabelaCriterios } from "../ui/js/componentes/criterios-qa.js";
import { filtroDeTags } from "../ui/js/componentes/tags.js";

beforeEach(paginaLimpa);

const resultado = (id, status, mais = {}) => ({ id, criterio: "", status, como: "", evidencia: "", observacao: "", script: "", orientacao: "", ajuste: "nenhum", nota_ajuste: "", como_rodar: "", ressalva: "", ...mais });
const rodada = { rodada: 1, resultados: [resultado("CA-01", "passou"), resultado("CA-02", "falhou"), resultado("CA-03", "passou", { ressalva: "só no Chrome" })] };
const v = {
  task: { qa: [rodada], rejects: [] },
  criterios: ["CA-01", "CA-02", "CA-03", "CA-04"].map((id) => ({ id, texto: `o ${id}` })),
  gate: { qa_velho: false },
  comandos_qa: {},
};

test("a tabela tem todo critério da spec, testado ou não", () => {
  assert.deepEqual(linhasDoQa(v, undefined).map((r) => r.status), Array(4).fill("nao_testado"));
  assert.deepEqual(linhasDoQa(v, rodada).map((r) => [r.id, r.status]), [["CA-01", "passou"], ["CA-02", "falhou"], ["CA-03", "passou"], ["CA-04", "nao_testado"]]);
  assert.deepEqual([...placar(linhasDoQa(v, rodada)).children].map((s) => s.textContent), ["1 passou", "1 com ressalva", "1 não passou", "1 não testado"]);
});

test("o que falta conta a falha e o que não entrou na rodada", () => {
  assert.deepEqual(oQueFalta(v, rodada), { falhas: 1, faltam: 1 });
  const adiado = { ...rodada, resultados: [resultado("CA-02", "falhou", { ajuste: "adiado" })] };
  assert.equal(oQueFalta(v, adiado).falhas, 0, "o que você adiou não volta para a correção");
  assert.equal(rotuloRetestar({ falhas: 1, faltam: 1 }), "Testar de novo só esses 2");
  assert.equal(rotuloRetestar({ falhas: 0, faltam: 1 }), "Testar o que falta (1)");
});

test("marcar o que o QA não provou pede a sua evidência", async () => {
  const marcadas = [];
  const acoes = { marcar: (...m) => marcadas.push(m), ajustar() {}, rodar() {}, dica: () => document.createElement("div") };
  document.body.append(tabelaCriterios(v, rodada, acoes, false));
  document.querySelector('[aria-label="CA-02: Passou"]').click();
  await clicar("Marcar");
  assert.deepEqual(marcadas, [], "sem a prova, não marca");
  escrever("textarea", "abri o carrinho e o total veio certo");
  await clicar("Marcar");
  await respirar();
  assert.deepEqual(marcadas, [["CA-02", "passou", { ressalva: "", evidencia: "abri o carrinho e o total veio certo", como_rodar: "" }]]);
});

test("um clique na tag filtra as tasks, e outro mostra todas", () => {
  const tasks = [{ tags: ["Pagamento"] }, { tags: ["pagamento", "Tela"] }, { tags: [] }];
  const filtrar = () => filtroDeTags("/projeto", tasks, () => {});
  const botao = () => [...filtrar().fileira.children].find((b) => b.textContent === "Pagamento (2)");
  assert.equal(filtrar().tasks.length, 3);
  botao().click();
  assert.deepEqual(filtrar().tasks, tasks.slice(0, 2), "maiúscula e acento não separam a categoria");
  botao().click();
  assert.equal(filtrar().tasks.length, 3);
});
