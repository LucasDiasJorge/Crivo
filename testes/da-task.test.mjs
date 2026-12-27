import assert from "node:assert/strict";
import { beforeEach, test } from "node:test";
import { avisos, clicar, escrever, paginaLimpa, respirar } from "./apoio.mjs";
import { acoesDaTask } from "../ui/js/acoes/da-task.js";
import { comandos } from "../ui/js/comandos.js";

/** O que foi pedido ao Rust: `[comando, argumentos]`. */
let pedidos;
let mostradas;
let erroDoRust;
let task;
let gatePassou;
let rodando;

const visao = () => ({ task, gate: { passou: gatePassou }, criterios: [{ id: "CA-02", texto: "Cupom vencido não dá desconto" }] });

const tela = {
  comandos: comandos(async (comando, args) => {
    pedidos.push([comando, args]);
    if (erroDoRust === comando) throw new Error("A etapa mudou.");
    return visao();
  }),
  pasta: () => "/projeto",
  visao,
  mostrar: (v) => mostradas.push(v),
  guardar: () => {},
  executando: () => rodando,
  acompanhar: async (_titulo, pedir) => Boolean(await pedir()),
  ocupar: (_titulo, fazer) => fazer(),
  salvarSpec: async () => void pedidos.push(["(salvou a spec)"]),
  podeExecutar: async () => true,
  frases: { titulos: {}, avancarSemGate: { texto: "", campo: "Por quê?", confirmar: "Avançar mesmo assim" }, intervir: { rodando: () => "", parado: "", naSpec: "Pôr na spec" } },
};
let acoes;

beforeEach(() => {
  paginaLimpa();
  [pedidos, mostradas, erroDoRust, gatePassou, rodando] = [[], [], null, true, null];
  task = { id: "001", etapa: "qa", historico: [] };
  acoes = acoesDaTask(tela);
});

const nomes = () => pedidos.map(([nome]) => nome);
const daTask = (resto) => ({ pasta: "/projeto", task_id: "001", ...resto });

test("um comando leva a task aberta, e a tela mostra como ela ficou", async () => {
  assert.equal(await acoes.aprovarPlano(true), true);
  assert.deepEqual(pedidos, [["aprovar_plano", daTask({ aprovado: true })]]);
  assert.equal(mostradas.length, 1);
});

test("com o gate passando, avança sem perguntar", async () => {
  await acoes.avancar();
  assert.deepEqual(pedidos, [["avancar", daTask({ justificativa: "" })]]);
});

test("sem o gate, avançar pede o motivo, e cancelar não faz nada", async () => {
  gatePassou = false;
  const desistiu = acoes.avancar();
  await clicar("Cancelar");
  await desistiu;
  assert.deepEqual(pedidos, []);

  const insistiu = acoes.avancar();
  await clicar("Avançar mesmo assim");
  assert.deepEqual(pedidos, [], "sem motivo, o diálogo continua aberto");
  escrever("textarea", "  prazo do cliente ");
  await clicar("Avançar mesmo assim");
  await insistiu;
  assert.deepEqual(pedidos, [["avancar", daTask({ justificativa: "prazo do cliente" })]]);
});

test("se o Rust recusa, mostra o erro e relê a task", async () => {
  erroDoRust = "avancar";
  await acoes.avancar();
  assert.deepEqual(nomes(), ["avancar", "abrir_task"]);
  assert.deepEqual(avisos(), ["A etapa mudou."]);
});

test("adiar um achado pergunta de onde vem a pendência", async () => {
  const adiou = acoes.decidirAchado("R1-03", "adiado");
  escrever("input", "a API do parceiro");
  await clicar("Decisão de negócio");
  await clicar("Virar pendência");
  await adiou;
  assert.deepEqual(pedidos, [["decidir_achado", daTask({ achado_id: "R1-03", decisao: "adiado", motivo: "a API do parceiro", tipo: "negocio" })]]);
});

test("responder e continuar grava a spec, as respostas e roda o agente da etapa", async () => {
  await acoes.responderPerguntas([{ id: "P1", texto: "sim" }], true);
  assert.deepEqual(nomes(), ["(salvou a spec)", "responder_perguntas", "executar"]);
  assert.equal(pedidos.at(-1)[1].acao, "qa");
});

test("um reject registrado já manda corrigir, se você pedir", async () => {
  acoes.registrarReject();
  escrever("textarea", "o total sai errado");
  await clicar("Registrar e corrigir");
  assert.deepEqual(pedidos, [], "falta dizer qual critério falhou");
  document.querySelector("#dialogo [type=radio]").click();
  await clicar("Registrar e corrigir");
  await respirar();
  assert.deepEqual(pedidos[0], ["registrar_reject", daTask({ texto: "o total sai errado", criterio_id: "CA-02", esperado: "" })]);
  assert.equal(pedidos[1][1].acao, "corrigir_qa");
});

test("intervir com um agente rodando para, registra e roda de novo", async () => {
  await acoes.executar("revisar", "olhe a segurança");
  pedidos = [];
  rodando = "Revisor";
  const interveio = acoes.intervir();
  escrever("textarea", "o desconto agora é 15%");
  await clicar("Intervir");
  assert.deepEqual(nomes(), ["parar_execucao"], "espera o agente parar");
  rodando = null;
  await interveio;
  assert.deepEqual(nomes(), ["parar_execucao", "intervir", "executar"]);
  assert.deepEqual(pedidos[2][1], daTask({ acao: "revisar", instrucao: "olhe a segurança" }));
});

test("a dica de um achado é da task em que foi escrita", async () => {
  const dica = acoes.dicaPara("R1-03");
  task = { ...task, id: "002" };
  assert.equal(await dica.gravar("use o repositório de cupons"), true);
  assert.deepEqual(pedidos, [["orientar", daTask({ item_id: "R1-03", texto: "use o repositório de cupons" })]]);
});
