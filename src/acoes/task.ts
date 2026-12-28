/** O que você faz com uma task no PC: criar, abrir, escrever a spec e andar pelas etapas. */

import { api } from "../api.js";
import { avisar, tentar } from "../componentes/avisos.js";
import { confirmar, perguntarMais } from "../componentes/dialogo.js";
import { definir, estado, pastaAtual, visaoAtual } from "../estado.js";
import { t } from "../i18n.js";
import { esquecerTask } from "../lugares.js";
import { etapaVizinha, indiceEtapa, NOME_TIPO, nomeEtapa } from "../nomes.js";
import type { CriterioEmCampos, Etapa, ItemMemoria, ParteDaTask, TipoDaTask, VisaoTask } from "../tipos.js";
import { acoesDaTask } from "./da-task.js";
import { acompanhar, guardarTask, mostrarTask, ocupar } from "./execucao.js";
import { abrirProjeto, irPara, recarregarProjeto } from "./projeto.js";
import { salvarSpecPendente } from "../spec-pendente.js";

const daTask = acoesDaTask({
  comandos: api,
  pasta: pastaAtual,
  visao: visaoAtual,
  aberta: () => estado.visao?.task.id,
  mostrar: mostrarTask,
  guardar: guardarTask,
  executando: () => estado.executando,
  acompanhar: (titulo, pedir, opcoes) => acompanhar(titulo, pedir, opcoes?.aviso, () => void daTask.intervir()),
  ocupar,
  salvarSpec: salvarSpecPendente,
  // A primeira implementação mexe no código: vale um "tem certeza?".
  podeExecutar: async (acao) =>
    acao !== "implementar" ||
    visaoAtual().task.implementacao?.da_branch === false ||
    confirmar(t("Implementar com o Desenvolvedor?"), t("Ele vai editar arquivos do projeto (nunca commita). Confira que o Git está limpo para ver o diff depois."), t("Implementar")),
  frases: {
    titulos: {
      perguntar: t("Entrevistador lendo o rascunho"),
      especificar: t("Especificador revisando a spec"),
      planejar: t("Planejador escrevendo o plano"),
      atualizar: t("Conferente lendo o código da branch"),
      implementar: t("Desenvolvedor implementando"),
      corrigir_verificacao: t("Desenvolvedor corrigindo a verificação"),
      revisar: t("Revisor fazendo o code review"),
      corrigir_revisao: t("Desenvolvedor corrigindo os achados"),
      qa: t("QA testando os critérios"),
      retestar_qa: t("QA testando de novo o que faltava"),
      corrigir_qa: t("Desenvolvedor corrigindo os critérios"),
      memoria: t("Arquivista lendo a task"),
      scripts: t("Roteirista escrevendo o script"),
    },
    verificacao: (v) => t("Rodando {v}", { v: v.comando_teste || t("verificação") }),
    seguirSozinho: t("O Crivo avança pelas etapas enquanto os gates passam: planeja, implementa, roda os testes, revisa e chama o QA. Ele para quando precisa de você: uma pergunta, o plano para aprovar, um achado, um critério que falhou. Cada passo roda no máximo uma vez, e ele nunca conclui a task nem commita."),
    avancarSemGate: {
      texto: t("O gate tem pendências. Pular é uma decisão sua e fica registrada no histórico da task."),
      campo: t("Por que avançar mesmo assim?"),
      confirmar: t("Avançar mesmo assim"),
    },
    descartarAchado: t("O motivo fica registrado e o Revisor não repete o achado nas próximas rodadas."),
    adiarAchado: t("O achado vira uma pendência da task: não trava o gate e segue na descrição do PR."),
    adiarCriterio: t("O critério vira uma pendência: não trava o gate e segue na descrição do PR."),
    adiarChecagem: t("A checagem vira um aviso com a pendência à vista. Quando resolver a pendência, ela volta a travar."),
    novaPendencia: t("Algo que a task depende e que não está nas suas mãos. Fica à vista e vai para o PR."),
    resolverPendencia: t("O item que ela segurava volta a valer (e a travar, se ainda não passou)."),
    intervir: {
      rodando: (executando) => t("Há um agente trabalhando ({executando}). Ele é parado e roda de novo já com isto.", { executando }),
      parado: t("Vale para todos os agentes daqui em diante, acima do plano. Ex.: \"O desconto agora é 15%\", \"não mexa no módulo de pagamentos\"."),
      naSpec: t("É uma mudança de negócio: registrar também na spec (Mudanças durante a task)"),
    },
  },
});

export const { mudar, mudarCodigo, executar, avancar, voltar, aprovarPlano, reiniciar, desfazerReinicio, seguirSozinho, rodarVerificacao, rodarScriptsQa, esquecerInterrompida } = daTask;
export const { liberarTeto, aplicarProposta, descartarProposta, responderPerguntas, definirTags, carregarAnexos, decidirAchado, ajustarCriterio, marcarCriterio, registrarReject, dicaPara } = daTask;
export const { adiarChecagem, novaPendencia, resolverPendencia, desativarNota, intervir } = daTask;

export async function gravarMemoria(itens: ItemMemoria[]): Promise<boolean> {
  const gravou = await daTask.gravarMemoria(itens);
  if (gravou) await recarregarProjeto();
  return gravou;
}

// --- Criar, abrir e excluir --------------------------------------------------------

export async function novaTask(): Promise<void> {
  // Num workspace, a task nasce com todos os projetos: desmarque os que ela não toca.
  const projetos = estado.projeto?.workspace?.projetos.filter((p) => p.existe) ?? [];
  const resposta = await perguntarMais({
    titulo: t("Nova task"),
    texto: t("Um título curto. Em seguida você rascunha a spec, e o Entrevistador pergunta o que falta decidir."),
    campo: t("Título"),
    lista: { rotulo: t("Tipo"), opcoes: Object.entries(NOME_TIPO).map(([valor, texto]) => ({ valor, texto })) },
    escolha: {
      rotulo: t("Tamanho"),
      opcoes: [
        { valor: "completa", texto: t("Completa") },
        { valor: "pequena", texto: t("Pequena, sem plano") },
      ],
    },
    marcar: projetos.map((p) => ({ texto: p.papel ? `${p.nome} · ${p.papel}` : p.nome, inicial: true })),
    rotuloMarcar: t("Projetos desta task"),
    confirmar: t("Criar"),
  });
  if (!resposta) return;
  const escolhidos = projetos.filter((_, i) => resposta.marcados[i]);
  if (projetos.length && !escolhidos.length) return avisar(t("Escolha ao menos um projeto para a task."), "erro");
  await tentar(async () => {
    const pasta = pastaAtual();
    let visao = await api.criarTask(pasta, resposta.texto);
    const { id } = visao.task;
    if (escolhidos.length < projetos.length) visao = await api.definirProjetosDaTask(pasta, id, escolhidos.map(({ pasta, papel }) => ({ pasta, papel })));
    if (resposta.escolha === "pequena") visao = await api.definirPequena(pasta, id, true);
    if (resposta.lista !== "geral") visao = await api.definirTipo(pasta, id, resposta.lista as TipoDaTask);
    mostrarTask(visao);
    await recarregarListaDeTasks();
  });
}

async function recarregarListaDeTasks(): Promise<void> {
  if (estado.projeto) definir({ projeto: await api.abrirProjeto(pastaAtual()) });
}

export async function abrirTask(id: string): Promise<void> {
  await tentar(async () => mostrarTask(await api.abrirTask(pastaAtual(), id)));
}

/** Abre uma task de qualquer projeto (o widget e o Ctrl+K). */
export async function abrirTaskDe(pasta: string, id: string): Promise<void> {
  if (estado.projeto?.pasta !== pasta) await abrirProjeto(pasta);
  if (estado.projeto?.pasta === pasta) await abrirTask(id);
}

/** Exclui uma task da lista, depois de confirmar. */
export async function apagarTask(item: { id: string; titulo: string }): Promise<void> {
  const sim = await confirmar(
    t("Excluir a task {titulo}?", { titulo: item.titulo }),
    t("Apaga a spec, o histórico, as evidências, os scripts e as variáveis e os dados só dela, sem volta. O código do projeto e o que já foi para a memória ficam como estão."),
    t("Excluir"),
  );
  if (!sim) return;
  await tentar(async () => {
    await api.apagarTask(pastaAtual(), item.id);
    await aoSairTask(item.id);
    avisar(t("Task excluída."));
  });
}

/** Uma task deixou de existir (excluída aqui ou de outro aparelho): sai dela e da lista. */
export async function aoSairTask(id: string): Promise<void> {
  await recarregarProjeto();
  // O aviso de outro aparelho pode ser de uma task com o mesmo id em outro projeto.
  if (!estado.projeto || estado.projeto.tasks.some((task) => task.id === id)) return;
  if (estado.tela === "task" && estado.visao?.task.id === id) irPara("projeto");
  esquecerTask(estado.projeto.pasta, id);
  definir({}); // os botões ‹ › podem ter mudado
}

// --- A spec, em Especificar ------------------------------------------------------------

/** Troca o tipo da task: muda as seções da spec em branco e o que o Especificador cobra. */
export async function definirTipo(tipo: TipoDaTask): Promise<void> {
  await salvarSpecPendente();
  const antes = visaoAtual().spec_md;
  if ((await mudar(api.definirTipo, tipo)) && visaoAtual().spec_md === antes) avisar(t("Tipo trocado. A sua spec ficou como está: o Especificador completa o que faltar."));
}

/** Troca o tamanho da task: a pequena não tem a etapa Planejar. */
export async function definirPequena(pequena: boolean): Promise<void> {
  await salvarSpecPendente();
  await mudar(api.definirPequena, pequena);
}

/** Grava um critério escrito em campos (`id` vazio = novo). Devolve se gravou. */
export async function gravarCriterio(id: string, campos: CriterioEmCampos): Promise<boolean> {
  await salvarSpecPendente();
  return mudar(api.gravarCriterio, visaoAtual().spec_md, id, campos);
}

/** Divide a task em partes, em ordem. Devolve se dividiu. */
export async function dividirTask(partes: ParteDaTask[]): Promise<boolean> {
  await salvarSpecPendente();
  if (!(await mudar(api.dividirTask, partes))) return false;
  await recarregarListaDeTasks();
  return true;
}

// --- Andar pelas etapas -------------------------------------------------------------------

/**
 * Abre uma etapa que já passou só para ver (a task não muda). Na etapa atual,
 * volta ao normal. Etapas futuras não abrem por aqui (veja `clicarEtapa`).
 */
export async function verEtapa(etapa: Etapa): Promise<void> {
  const { task } = visaoAtual();
  const falta = indiceEtapa(task.etapa) - indiceEtapa(etapa);
  if (falta === 0) definir({ etapaVista: null });
  if (falta > 0) await tentar(async () => definir({ etapaVista: await api.verEtapa(pastaAtual(), task.id, etapa) }));
}

/** Clique na barra de etapas: as feitas e a atual abrem; a próxima avança (com o gate). */
export async function clicarEtapa(etapa: Etapa): Promise<void> {
  if (etapaVizinha(visaoAtual().task, 1)?.id !== etapa) return verEtapa(etapa);
  definir({ etapaVista: null });
  await avancar();
}

/** Traz a task de volta para uma etapa anterior (a que está aberta para ver). */
export async function voltarPara(etapa: Etapa): Promise<void> {
  const nome = nomeEtapa(etapa);
  const ok = await confirmar(
    t("Voltar a task para {nome}?", { nome }),
    t("A task sai de {etapa} e volta para {nome}. As etapas seguintes passam de novo pelos gates. Fica no histórico.", { etapa: nomeEtapa(visaoAtual().task.etapa), nome }),
    t("Voltar para {nome}", { nome }),
  );
  if (ok) await mudar(api.voltarPara, etapa);
}

/** Texto do botão "Avançar para …". */
export function rotuloAvancar(visao: VisaoTask): string {
  const proxima = etapaVizinha(visao.task, 1);
  return proxima ? t("Avançar para {nome}", { nome: proxima.nome }) : "";
}

/** Texto do botão "Voltar para …". */
export function rotuloVoltar(visao: VisaoTask): string {
  const anterior = etapaVizinha(visao.task, -1);
  return anterior ? t("Voltar para {nome}", { nome: anterior.nome }) : "";
}
