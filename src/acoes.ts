/**
 * O que acontece quando você clica em algo: chama o Rust, atualiza o estado e
 * trata o erro. As telas só desenham e chamam estas funções.
 *
 * Padrão de quase todas:  try { api → definir(estado) } catch { avisar }.
 */

import { api } from "./api.js";
import { avisar, avisarErro } from "./componentes/avisos.js";
import { confirmar, perguntar, perguntarMais } from "./componentes/dialogo.js";
import { abrirPainel, fecharPainel } from "./componentes/execucao.js";
import { definir, estado, pastaAtual, type Tela, visaoAtual } from "./estado.js";
import type { Acao, AjusteCriterio, DecisaoAchado, ItemMemoria, Papel, TipoPendencia, VisaoTask } from "./tipos.js";
import { ETAPAS, indiceEtapa } from "./tipos.js";

/** Roda `fn` e mostra o erro, se houver. Devolve `undefined` em caso de erro. */
async function tentar<T>(fn: () => Promise<T>): Promise<T | undefined> {
  try {
    return await fn();
  } catch (erro) {
    avisarErro(erro);
    return undefined;
  }
}

// --- Projeto -----------------------------------------------------------------

export async function abrirProjeto(pasta: string): Promise<void> {
  await tentar(async () => {
    const projeto = await api.abrirProjeto(pasta);
    const equipe = projeto.preparado ? await api.listarEquipe(pasta) : [];
    definir({ projeto, equipe, visao: null, tela: "projeto" });
  });
}

export async function escolherProjeto(): Promise<void> {
  const pasta = await tentar(() => api.escolherPasta());
  if (pasta) await abrirProjeto(pasta);
}

/** Relê o projeto (lista de tasks, contexto) sem mudar de tela. */
export async function recarregarProjeto(): Promise<void> {
  if (!estado.projeto) return;
  await tentar(async () => {
    const pasta = pastaAtual();
    definir({ projeto: await api.abrirProjeto(pasta), equipe: await api.listarEquipe(pasta) });
  });
}

export async function prepararProjeto(criarClaudeMd: boolean): Promise<void> {
  await tentar(async () => {
    const projeto = await api.prepararProjeto(pastaAtual(), criarClaudeMd);
    definir({ projeto, equipe: await api.listarEquipe(projeto.pasta) });
    avisar("Projeto preparado. A memória fica em .memoria/");
  });
}

export function irPara(tela: Exclude<Tela, "task" | "funcionario">): void {
  definir({ tela, visao: null });
}

export function abrirFuncionario(papel: Papel): void {
  definir({ tela: "funcionario", funcionario: papel, visao: null });
}

export async function abrirArquivo(relativo: string): Promise<void> {
  await tentar(() => api.abrirArquivo(pastaAtual(), relativo));
}

// --- Task ----------------------------------------------------------------------

export async function novaTask(): Promise<void> {
  const titulo = await perguntar({
    titulo: "Nova task",
    texto: "Um título curto. A spec você escreve em seguida (ou pede ao Especificador).",
    campo: "Título",
    confirmar: "Criar",
  });
  if (!titulo) return;
  await tentar(async () => {
    const visao = await api.criarTask(pastaAtual(), titulo);
    mostrarTask(visao);
    await recarregarListaDeTasks();
  });
}

export async function abrirTask(id: string): Promise<void> {
  await tentar(async () => mostrarTask(await api.abrirTask(pastaAtual(), id)));
}

/** Põe a task na tela e mantém a lista da barra lateral em dia. */
function mostrarTask(visao: VisaoTask): void {
  const projeto = estado.projeto;
  if (projeto) {
    const item = projeto.tasks.find((t) => t.id === visao.task.id);
    if (item) {
      item.etapa = visao.task.etapa;
      item.custo_usd = visao.custo_usd;
    }
  }
  definir({ visao, tela: "task" });
}

async function recarregarListaDeTasks(): Promise<void> {
  if (!estado.projeto) return;
  const projeto = await api.abrirProjeto(pastaAtual());
  definir({ projeto });
}

export async function avancar(): Promise<void> {
  const visao = visaoAtual();
  let justificativa = "";
  if (!visao.gate.passou) {
    const motivo = await perguntar({
      titulo: "Avançar sem passar no gate?",
      texto: "O gate tem pendências. Pular é uma decisão sua e fica registrada no histórico da task.",
      campo: "Por que avançar mesmo assim?",
      multilinha: true,
      confirmar: "Avançar mesmo assim",
    });
    if (!motivo) return;
    justificativa = motivo;
  }
  await tentar(async () => mostrarTask(await api.avancar(pastaAtual(), visao.task.id, justificativa)));
}

export async function voltar(): Promise<void> {
  await tentar(async () => mostrarTask(await api.voltar(pastaAtual(), visaoAtual().task.id)));
}

export async function aprovarPlano(aprovado: boolean): Promise<void> {
  await tentar(async () => mostrarTask(await api.aprovarPlano(pastaAtual(), visaoAtual().task.id, aprovado)));
}

// --- Execuções (IA e testes) -------------------------------------------------

const TITULOS: Record<Acao, string> = {
  especificar: "Especificador revisando a spec",
  planejar: "Planejador escrevendo o plano",
  implementar: "Desenvolvedor implementando",
  corrigir_verificacao: "Desenvolvedor corrigindo a verificação",
  revisar: "Revisor fazendo o code review",
  corrigir_revisao: "Desenvolvedor corrigindo os achados",
  qa: "QA testando os critérios",
  retestar_qa: "QA testando de novo o que faltava",
  corrigir_qa: "Desenvolvedor corrigindo os critérios",
  memoria: "Arquivista lendo a task",
};

/**
 * Roda algo demorado com o painel de progresso aberto e os botões travados.
 * Se falhar, recarrega a task: o Rust grava o que aconteceu (custo, histórico)
 * mesmo quando a execução não entrega.
 */
async function comPainel(titulo: string, fn: () => Promise<VisaoTask>): Promise<void> {
  const id = visaoAtual().task.id;
  definir({ executando: titulo });
  abrirPainel(titulo);
  try {
    const visao = await fn();
    definir({ executando: null }, false);
    mostrarTask(visao);
    avisar("Pronto.");
  } catch (erro) {
    definir({ executando: null }, false);
    avisarErro(erro);
    await tentar(async () => mostrarTask(await api.abrirTask(pastaAtual(), id)));
  } finally {
    fecharPainel();
  }
}

export async function executarAcao(acao: Acao, instrucao = ""): Promise<void> {
  const visao = visaoAtual();
  // A primeira implementação mexe no código: vale um "tem certeza?".
  if (acao === "implementar" && !visao.task.implementacao) {
    const ok = await confirmar(
      "Implementar com o Desenvolvedor?",
      "Ele vai editar arquivos do projeto (nunca commita). Confira que o Git está limpo para ver o diff depois.",
      "Implementar",
    );
    if (!ok) return;
  }
  ultimaExecucao = { acao, instrucao };
  await comPainel(TITULOS[acao], () => api.executar(pastaAtual(), visao.task.id, acao, instrucao));
}

/** A última execução de IA pedida (para "Intervir" rodar de novo a mesma coisa). */
let ultimaExecucao: { acao: Acao; instrucao: string } | null = null;

export async function rodarVerificacao(): Promise<void> {
  const visao = visaoAtual();
  await comPainel(`Rodando ${visao.comando_teste || "verificação"}`, () => api.rodarVerificacao(pastaAtual(), visao.task.id));
}

// --- Propostas, revisão, memória -------------------------------------------

export async function aplicarProposta(): Promise<void> {
  await tentar(async () => {
    mostrarTask(await api.aplicarProposta(pastaAtual(), visaoAtual().task.id));
    avisar("Aplicado no spec.md.");
  });
}

export async function descartarProposta(): Promise<void> {
  await tentar(async () => mostrarTask(await api.descartarProposta(pastaAtual(), visaoAtual().task.id)));
}

export async function decidirAchado(achadoId: string, decisao: DecisaoAchado): Promise<void> {
  let motivo = "";
  let tipo: TipoPendencia = "externa";
  if (decisao === "descartado") {
    const resposta = await perguntar({
      titulo: `${achadoId} não procede?`,
      texto: "O motivo fica registrado e o Revisor não repete o achado nas próximas rodadas.",
      campo: "Por quê",
      confirmar: "Descartar",
    });
    if (!resposta) return;
    motivo = resposta;
  }
  if (decisao === "adiado") {
    const r = await perguntarPendencia(`Adiar ${achadoId}`, "O achado vira uma pendência da task: não trava o gate e segue na descrição do PR.");
    if (!r) return;
    [motivo, tipo] = [r.texto, r.tipo];
  }
  await tentar(async () => mostrarTask(await api.decidirAchado(pastaAtual(), visaoAtual().task.id, achadoId, decisao, motivo, tipo)));
}

// --- Ajustes das rejeições, pendências e intervenções ------------------------

/** As duas origens de uma pendência, para o diálogo. */
const TIPOS_PENDENCIA = [
  { valor: "externa", texto: "Depende de fora" },
  { valor: "negocio", texto: "Decisão de negócio" },
];

/** Pergunta o que falta e de onde vem. */
async function perguntarPendencia(titulo: string, texto: string): Promise<{ texto: string; tipo: TipoPendencia } | null> {
  const r = await perguntarMais({
    titulo,
    texto,
    campo: "Do que depende",
    escolha: { rotulo: "Origem", opcoes: TIPOS_PENDENCIA },
    confirmar: "Virar pendência",
  });
  return r ? { texto: r.texto, tipo: r.escolha as TipoPendencia } : null;
}

/** Sua dica para a correção de um achado ou critério (salva ao sair do campo). */
export async function orientar(itemId: string, texto: string): Promise<void> {
  await tentar(async () => {
    const v = await api.orientar(pastaAtual(), visaoAtual().task.id, itemId, texto);
    // Sem redesenhar: o campo continua com o foco onde você está.
    definir({ visao: v }, false);
  });
}

/** Ajusta um critério que o QA não aprovou: conferido à mão, adiado ou desfazer. */
export async function ajustarCriterio(criterioId: string, ajuste: AjusteCriterio): Promise<void> {
  let texto = "";
  let tipo: TipoPendencia = "externa";
  if (ajuste === "conferido_a_mao") {
    const r = await perguntar({
      titulo: `${criterioId} conferido à mão`,
      texto: "Diga como você conferiu. Vai na tabela de evidências como \"conferido à mão\", ao lado do que o QA viu.",
      campo: "Como conferi",
      multilinha: true,
      confirmar: "Marcar como conferido",
    });
    if (!r) return;
    texto = r;
  }
  if (ajuste === "adiado") {
    const r = await perguntarPendencia(`Adiar ${criterioId}`, "O critério vira uma pendência: não trava o gate e segue na descrição do PR.");
    if (!r) return;
    [texto, tipo] = [r.texto, r.tipo];
  }
  await tentar(async () => mostrarTask(await api.ajustarCriterio(pastaAtual(), visaoAtual().task.id, criterioId, ajuste, texto, tipo)));
}

/** Deixa uma checagem do gate como pendência (ela deixa de travar esta etapa). */
export async function adiarChecagem(descricao: string): Promise<void> {
  const r = await perguntarPendencia(`Não travar "${descricao}"`, "A checagem vira um aviso com a pendência à vista. Quando resolver a pendência, ela volta a travar.");
  if (!r) return;
  await tentar(async () => mostrarTask(await api.adiarChecagem(pastaAtual(), visaoAtual().task.id, descricao, r.tipo, r.texto)));
}

export async function novaPendencia(): Promise<void> {
  const r = await perguntarPendencia("Nova pendência", "Algo que a task depende e que não está nas suas mãos. Fica à vista e vai para o PR.");
  if (!r) return;
  await tentar(async () => mostrarTask(await api.novaPendencia(pastaAtual(), visaoAtual().task.id, r.tipo, r.texto)));
}

export async function resolverPendencia(id: string): Promise<void> {
  const r = await perguntar({ titulo: `Resolver ${id}`, texto: "O item que ela segurava volta a valer (e a travar, se ainda não passou).", campo: "Como resolveu (opcional)", opcional: true, confirmar: "Resolver" });
  if (r === null) return;
  await tentar(async () => mostrarTask(await api.resolverPendencia(pastaAtual(), visaoAtual().task.id, id, r)));
}

export async function desativarNota(id: string): Promise<void> {
  await tentar(async () => mostrarTask(await api.desativarNota(pastaAtual(), visaoAtual().task.id, id)));
}

/**
 * Intervir: uma mudança de rumo ou de negócio no meio da etapa. Vira uma nota
 * que vai no prompt de todos (e, se marcar, uma linha na spec). Com um
 * funcionário rodando, ele é parado e roda de novo já com a intervenção.
 */
export async function intervir(): Promise<void> {
  const rodando = estado.executando !== null && ultimaExecucao !== null;
  const r = await perguntarMais({
    titulo: "Intervir na task",
    texto: rodando
      ? `Há um funcionário trabalhando (${estado.executando}). Ele é parado e roda de novo já com isto.`
      : "Vale para todos os funcionários daqui em diante, acima do plano. Ex.: \"O desconto agora é 15%\", \"não mexa no módulo de pagamentos\".",
    campo: "O que mudou",
    multilinha: true,
    marcar: [{ texto: "É uma mudança de negócio: registrar também na spec (Mudanças durante a task)", inicial: false }, ...(rodando ? [{ texto: "Rodar de novo com isto", inicial: true }] : [])],
    confirmar: "Intervir",
  });
  if (!r) return;
  const repetir = rodando && r.marcados[1] ? ultimaExecucao : null;
  if (rodando) {
    await api.pararExecucao();
    // Espera o painel da execução parada fechar (o comPainel libera `executando`).
    for (let i = 0; i < 100 && estado.executando !== null; i++) await new Promise((ok) => setTimeout(ok, 100));
  }
  const v = await tentar(() => api.intervir(pastaAtual(), visaoAtual().task.id, r.texto, r.marcados[0]));
  if (!v) return;
  mostrarTask(v);
  avisar("Intervenção registrada.");
  if (repetir) await executarAcao(repetir.acao, repetir.instrucao);
}

export async function gravarMemoria(itens: ItemMemoria[]): Promise<boolean> {
  const visao = await tentar(() => api.gravarMemoria(pastaAtual(), visaoAtual().task.id, itens));
  if (!visao) return false;
  mostrarTask(visao);
  avisar("Gravado na memória do projeto.");
  await recarregarProjeto();
  return true;
}

export async function copiarEvidencias(): Promise<void> {
  await tentar(async () => {
    const tabela = await api.tabelaEvidencias(pastaAtual(), visaoAtual().task.id);
    await navigator.clipboard.writeText(tabela);
    avisar("Tabela copiada em Markdown. Cole no PR.");
  });
}

/** Texto do botão "Avançar para …". */
export function rotuloAvancar(visao: VisaoTask): string {
  const proxima = ETAPAS[indiceEtapa(visao.task.etapa) + 1];
  return proxima ? `Avançar para ${proxima.nome}` : "";
}

/** Texto do botão "Voltar para …". */
export function rotuloVoltar(visao: VisaoTask): string {
  const anterior = ETAPAS[indiceEtapa(visao.task.etapa) - 1];
  return anterior ? `Voltar para ${anterior.nome}` : "";
}
