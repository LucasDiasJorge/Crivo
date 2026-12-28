import assert from "node:assert/strict";
import { beforeEach, test } from "node:test";
import { paginaLimpa } from "./apoio.mjs";
import { progressoDaBranch } from "../ui/js/componentes/progresso-da-branch.js";
import { situacaoDaTask } from "../ui/js/componentes/situacao-task.js";

beforeEach(paginaLimpa);

const visao = (mais = {}) => ({ task: { etapa: "especificar", proposta: null }, reinicio: null, teto_usd: 0, custo_usd: 0, partes_seguintes: [], branch: "feature/soma", arquivos_na_branch: 0, ...mais });
const progresso = {
  tipo: "progresso",
  texto: "# Soma",
  mudancas: [],
  resumo: "A soma já funciona.",
  criterios: [
    { id: "CA-01", criterio: "mostra o total", situacao: "feito", onde: "soma.ts", falta: "" },
    { id: "CA-02", criterio: "mostra um erro", situacao: "parcial", onde: "", falta: "não valida texto" },
  ],
};

test("só oferece atualizar quando a branch já tem código", () => {
  assert.equal(situacaoDaTask(visao(), {}, false), null);
  let pedidos = 0;
  const faixa = situacaoDaTask(visao({ arquivos_na_branch: 12 }), { atualizar: () => pedidos++ }, false);
  assert.match(faixa.textContent, /feature\/soma já tem 12 arquivo/);
  faixa.querySelector("button").click();
  assert.equal(pedidos, 1);
  // Com o resultado na tela, não oferece de novo.
  assert.equal(situacaoDaTask(visao({ arquivos_na_branch: 12, task: { etapa: "especificar", proposta: progresso } }), {}, false), null);
});

test("mostra o que falta em cada critério e aplica com um clique", () => {
  let aplicou = 0;
  const cartao = progressoDaBranch(progresso, { aplicar: () => aplicou++, descartar: () => {} }, false);
  assert.match(cartao.textContent, /1 de 2 critérios/);
  const [feito, parcial] = [...cartao.querySelectorAll(".lista-pendencias li")].map((l) => l.textContent);
  assert.match(feito, /no código.*CA-01.*soma\.ts/);
  assert.match(parcial, /em parte.*CA-02.*Falta: não valida texto/);
  cartao.querySelector("button.primario").click();
  assert.equal(aplicou, 1);
});
