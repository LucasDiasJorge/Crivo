/**
 * O que acontece quando você clica em algo: chama o Rust, atualiza o estado e
 * trata o erro. As telas só desenham e chamam estas funções.
 *
 * Padrão de quase todas:  try { api → definir(estado) } catch { avisar }.
 */

import { api } from "./api.js";
import { avisarNoSistema } from "./componentes/aviso-do-sistema.js";
import { avisar, avisarErro, mensagemDoErro } from "./componentes/avisos.js";
import { confirmar, perguntar, perguntarMais } from "./componentes/dialogo.js";
import { salvarSpecPendente } from "./componentes/editor.js";
import { abrirPainel, fecharPainel } from "./componentes/execucao.js";
import { abrirReject } from "./componentes/reject.js";
import { abrirReiniciar } from "./componentes/reiniciar.js";
import { perguntarTeto } from "./componentes/teto.js";
import { avisoDosTestes } from "./componentes/verificacao.js";
import { definir, estado, pastaAtual, type Tela, visaoAtual } from "./estado.js";
import type { Acao, AjusteCriterio, CriterioEmCampos, DecisaoAchado, Exportados, ItemMemoria, Marca, Papel, ParteDaTask, ProjetoAtualizado, ProvaDaMarca, RespostaPergunta, ScriptDaTask, TipoDaTask, TipoPendencia, VisaoTask } from "./tipos.js";
import type { Etapa } from "./tipos.js";
import { custoIncompleto, etapaVizinha, indiceEtapa, NOME_TIPO, nomeEtapa } from "./tipos.js";
import { esquecerTask } from "./navegacao.js";
import { t, traduzir } from "./i18n.js";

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
    // No outro PC a Entrada não chega por evento: lê a deste projeto agora.
    const entrada = estado.outroPc ? await api.lerEntrada(pasta).catch(() => null) : estado.entrada;
    definir({ projeto, equipe, entrada, visao: null, etapaVista: null, tela: "projeto" });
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
    avisar(t("Projeto preparado. A memória fica em .memoria/"));
  });
}

export function irPara(tela: Exclude<Tela, "task" | "agente">): void {
  definir({ tela, visao: null, etapaVista: null });
}

export function abrirAgente(papel: Papel): void {
  definir({ tela: "agente", agente: papel, visao: null, etapaVista: null });
}

export async function abrirArquivo(relativo: string): Promise<void> {
  await tentar(() => api.abrirArquivo(pastaAtual(), relativo));
}

// --- Task ----------------------------------------------------------------------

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
  if (projetos.length && !escolhidos.length) {
    avisar(t("Escolha ao menos um projeto para a task."), "erro");
    return;
  }
  await tentar(async () => {
    let visao = await api.criarTask(pastaAtual(), resposta.texto);
    if (escolhidos.length && escolhidos.length < projetos.length) {
      visao = await api.definirProjetosDaTask(pastaAtual(), visao.task.id, escolhidos.map(({ pasta, papel }) => ({ pasta, papel })));
    }
    if (resposta.escolha === "pequena") visao = await api.definirPequena(pastaAtual(), visao.task.id, true);
    if (resposta.lista !== "geral") visao = await api.definirTipo(pastaAtual(), visao.task.id, resposta.lista as TipoDaTask);
    mostrarTask(visao);
    await recarregarListaDeTasks();
  });
}

/** Troca o tipo da task em Especificar: muda as seções da spec em branco e o que o Especificador cobra. */
export async function definirTipo(tipo: TipoDaTask): Promise<void> {
  await tentar(async () => {
    await salvarSpecPendente();
    const antes = visaoAtual().spec_md;
    const v = await api.definirTipo(pastaAtual(), visaoAtual().task.id, tipo);
    mostrarTask(v);
    if (v.spec_md === antes) avisar(t("Tipo trocado. A sua spec ficou como está: o Especificador completa o que faltar."));
  });
}

/** Grava um critério escrito em campos (`id` vazio = novo). Devolve se gravou. */
export async function gravarCriterio(id: string, campos: CriterioEmCampos): Promise<boolean> {
  const v = await tentar(async () => {
    await salvarSpecPendente();
    return api.gravarCriterio(pastaAtual(), visaoAtual().task.id, visaoAtual().spec_md, id, campos);
  });
  if (v) mostrarTask(v);
  return v !== undefined;
}

/** Divide a task em partes, em ordem. Devolve se dividiu. */
export async function dividirTask(partes: ParteDaTask[]): Promise<boolean> {
  const v = await tentar(async () => {
    await salvarSpecPendente();
    return api.dividirTask(pastaAtual(), visaoAtual().task.id, partes);
  });
  if (!v) return false;
  mostrarTask(v);
  await recarregarListaDeTasks();
  return true;
}

/** Troca o tamanho da task em Especificar: a pequena não tem a etapa Planejar. */
export async function definirPequena(pequena: boolean): Promise<void> {
  await tentar(async () => {
    await salvarSpecPendente();
    mostrarTask(await api.definirPequena(pastaAtual(), visaoAtual().task.id, pequena));
  });
}

/** Troca as tags da task. Não redesenha a tela: a fileira delas se redesenha sozinha. */
export async function definirTags(tags: string[]): Promise<string[] | null> {
  const v = await tentar(() => api.definirTags(pastaAtual(), visaoAtual().task.id, tags));
  if (!v) return null;
  porNaLista(v);
  definir({ visao: v }, false);
  return v.task.tags ?? [];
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

/** Quantas perguntas dos agentes esperam você nesta task. */
const perguntasAbertas = (v: VisaoTask): number => v.task.perguntas.filter((p) => p.situacao === "aberta").length;

/** A linha da task na lista do projeto (a da barra lateral e a da Visão geral) fica em dia. */
function porNaLista(visao: VisaoTask): void {
  const item = estado.projeto?.tasks.find((item) => item.id === visao.task.id);
  if (!item) return;
  item.etapa = visao.task.etapa;
  item.custo_usd = visao.custo_usd;
  item.custo_incompleto = custoIncompleto(visao.task);
  item.perguntas = perguntasAbertas(visao);
  item.pequena = visao.task.pequena;
  item.tags = visao.task.tags;
}

/** Põe a task na tela. */
function mostrarTask(visao: VisaoTask): void {
  porNaLista(visao);
  definir({ visao, tela: "task", etapaVista: null });
}

/**
 * Abre uma etapa que já passou só para ver (a task não muda). Na etapa atual,
 * volta ao normal. Etapas futuras não abrem por aqui (veja `clicarEtapa`).
 */
export async function verEtapa(etapa: Etapa): Promise<void> {
  const v = visaoAtual();
  const alvo = indiceEtapa(etapa);
  const real = indiceEtapa(v.task.etapa);
  if (alvo === real) {
    definir({ etapaVista: null });
  } else if (alvo < real) {
    await tentar(async () => definir({ etapaVista: await api.verEtapa(pastaAtual(), v.task.id, etapa) }));
  }
}

/** Clique na barra de etapas: as feitas e a atual abrem; a próxima avança (com o gate). */
export async function clicarEtapa(etapa: Etapa): Promise<void> {
  if (etapaVizinha(visaoAtual().task, 1)?.id === etapa) {
    definir({ etapaVista: null });
    await avancar();
  } else {
    await verEtapa(etapa);
  }
}

/** Traz a task de volta para uma etapa anterior (a que está aberta para ver). */
export async function voltarPara(etapa: Etapa): Promise<void> {
  const v = visaoAtual();
  const nome = nomeEtapa(etapa);
  const ok = await confirmar(
    t("Voltar a task para {nome}?", { nome }),
    t("A task sai de {etapa} e volta para {nome}. As etapas seguintes passam de novo pelos gates. Fica no histórico.", { etapa: nomeEtapa(v.task.etapa), nome }),
    t("Voltar para {nome}", { nome }),
  );
  if (!ok) return;
  await tentar(async () => mostrarTask(await api.voltarPara(pastaAtual(), v.task.id, etapa)));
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
      titulo: t("Avançar sem passar no gate?"),
      texto: t("O gate tem pendências. Pular é uma decisão sua e fica registrada no histórico da task."),
      campo: t("Por que avançar mesmo assim?"),
      multilinha: true,
      confirmar: t("Avançar mesmo assim"),
    });
    if (!motivo) return;
    justificativa = motivo;
  }
  try {
    mostrarTask(await api.avancar(pastaAtual(), visao.task.id, justificativa));
  } catch (erro) {
    avisarErro(erro);
    // O código pode ter mudado com a tela aberta: relê, e o gate mostra o que falta.
    await abrirTask(visao.task.id);
  }
}

export async function voltar(): Promise<void> {
  await tentar(async () => mostrarTask(await api.voltar(pastaAtual(), visaoAtual().task.id)));
}

export async function aprovarPlano(aprovado: boolean): Promise<void> {
  await tentar(async () => mostrarTask(await api.aprovarPlano(pastaAtual(), visaoAtual().task.id, aprovado)));
}

// --- Execuções (IA e testes) -------------------------------------------------

const TITULOS: Record<Acao, string> = {
  perguntar: t("Entrevistador lendo o rascunho"),
  especificar: t("Especificador revisando a spec"),
  planejar: t("Planejador escrevendo o plano"),
  implementar: t("Desenvolvedor implementando"),
  corrigir_verificacao: t("Desenvolvedor corrigindo a verificação"),
  revisar: t("Revisor fazendo o code review"),
  corrigir_revisao: t("Desenvolvedor corrigindo os achados"),
  qa: t("QA testando os critérios"),
  retestar_qa: t("QA testando de novo o que faltava"),
  corrigir_qa: t("Desenvolvedor corrigindo os critérios"),
  memoria: t("Arquivista lendo a task"),
  scripts: t("Roteirista escrevendo o script"),
};

/**
 * Roda algo demorado com o painel de progresso aberto e os botões travados.
 * Se falhar, recarrega a task: o Rust grava o que aconteceu (custo, histórico)
 * mesmo quando a execução não entrega. Devolve se deu certo. O aviso no fim é o de
 * `resultado`, as perguntas que esperam você, como foram os testes do projeto ou
 * "Pronto". Se você estiver em outra janela, o Windows avisa também.
 */
async function comPainel(titulo: string, fn: () => Promise<VisaoTask>, resultado?: (v: VisaoTask) => { texto: string; erro: boolean }): Promise<boolean> {
  const antes = visaoAtual();
  const { id, titulo: task } = antes.task;
  definir({ executando: titulo });
  abrirPainel(titulo);
  try {
    const visao = await fn();
    definir({ executando: null }, false);
    mostrarTask(visao);
    const perguntas = perguntasAbertas(visao);
    const esperando = perguntas ? { texto: t("Pronto. {perguntas} pergunta(s) esperando você.", { perguntas }), erro: false } : null;
    const r = resultado?.(visao) ?? esperando ?? avisoDosTestes(antes, visao) ?? { texto: t("Pronto."), erro: false };
    avisar(r.texto, r.erro ? "erro" : "info");
    avisarNoSistema(task, `${titulo}. ${r.texto}`);
    return true;
  } catch (erro) {
    definir({ executando: null }, false);
    avisarErro(erro);
    avisarNoSistema(task, t("{titulo}: falhou. {erro}", { titulo, erro: mensagemDoErro(erro) }));
    await tentar(async () => mostrarTask(await api.abrirTask(pastaAtual(), id)));
    return false;
  } finally {
    fecharPainel();
  }
}

/** Pede o trabalho a um agente. Devolve se ele entregou. */
export async function executarAcao(acao: Acao, instrucao = ""): Promise<boolean> {
  const visao = visaoAtual();
  // A primeira implementação mexe no código: vale um "tem certeza?".
  if (acao === "implementar" && !visao.task.implementacao) {
    const ok = await confirmar(
      t("Implementar com o Desenvolvedor?"),
      t("Ele vai editar arquivos do projeto (nunca commita). Confira que o Git está limpo para ver o diff depois."),
      t("Implementar"),
    );
    if (!ok) return false;
  }
  ultimaExecucao = { acao, instrucao };
  return comPainel(TITULOS[acao], () => api.executar(pastaAtual(), visao.task.id, acao, instrucao));
}

/** O piloto automático: segue enquanto os gates passam e para no que precisa de você. */
export async function seguirSozinho(): Promise<void> {
  const v = visaoAtual();
  const ok = await confirmar(
    t("Seguir sozinho?"),
    t("O Crivo avança pelas etapas enquanto os gates passam: planeja, implementa, roda os testes, revisa e chama o QA. Ele para quando precisa de você: uma pergunta, o plano para aprovar, um achado, um critério que falhou. Cada passo roda no máximo uma vez, e ele nunca conclui a task nem commita."),
    t("Seguir sozinho"),
  );
  if (!ok) return;
  await salvarSpecPendente();
  await comPainel(t("Seguindo sozinho"), () => api.seguirSozinho(pastaAtual(), v.task.id), (depois) => {
    const motivo = depois.task.historico.at(-1)?.texto ?? "";
    return { texto: traduzir(motivo) || t("Pronto."), erro: false };
  });
}

/** A próxima execução começa do zero, sem saber da que parou no meio. */
export async function esquecerInterrompida(): Promise<void> {
  await tentar(async () => mostrarTask(await api.esquecerInterrompida(pastaAtual(), visaoAtual().task.id)));
}

/** Um teto maior, só para esta task. */
export async function liberarTeto(): Promise<void> {
  const v = visaoAtual();
  const valor = await perguntarTeto(v);
  if (valor === null) return;
  await tentar(async () => {
    mostrarTask(await api.liberarTeto(pastaAtual(), v.task.id, valor));
    avisar(t("Liberado. Peça de novo o que faltou."));
  });
}

// --- A branch e a cópia do código ----------------------------------------------

export async function criarBranch(nome: string, daPrincipal: boolean): Promise<void> {
  await tentar(async () => {
    mostrarTask(await api.criarBranch(pastaAtual(), visaoAtual().task.id, nome, daPrincipal));
    avisar(t("Você está na branch {nome}.", { nome }));
  });
}

export async function criarCopia(nome: string): Promise<void> {
  const id = visaoAtual().task.id;
  await comPainel(t("Criando a cópia do código"), () => api.criarCopia(pastaAtual(), id, nome), () => ({ texto: t("A task agora trabalha na cópia do código."), erro: false }));
}

export async function tirarCopia(): Promise<void> {
  await tentar(async () => {
    mostrarTask(await api.tirarCopia(pastaAtual(), visaoAtual().task.id));
    avisar(t("A cópia saiu. A branch continua."));
  });
}

/** A última execução de IA pedida (para "Intervir" rodar de novo a mesma coisa). */
let ultimaExecucao: { acao: Acao; instrucao: string } | null = null;

export async function rodarVerificacao(): Promise<void> {
  const visao = visaoAtual();
  await comPainel(t("Rodando {v}", { v: visao.comando_teste || t("verificação") }), () => api.rodarVerificacao(pastaAtual(), visao.task.id));
}

/** Desfaz a última execução do Desenvolvedor, depois de confirmar; se ela já foi desfeita, refaz. */
export async function voltarAtras(): Promise<void> {
  const { task, voltar_atras: ultima } = visaoAtual();
  if (!ultima) return;
  const refazer = ultima.desfeito;
  if (!refazer) {
    const nomes = ultima.arquivos.join(", ") + (ultima.total > ultima.arquivos.length ? "…" : "");
    const ok = await confirmar(
      t("Desfazer a última execução?"),
      t("{n} arquivo(s) voltam ao que eram antes dela ({nomes}), inclusive o que você tiver mudado neles enquanto ela rodava. Dá para refazer depois.", { n: ultima.total, nomes }),
      t("Desfazer"),
    );
    if (!ok) return;
  }
  await trocarDeEstado(refazer ? t("Refazendo") : t("Desfazendo"), () => api.voltarAtras(pastaAtual(), task.id, refazer), refazer ? t("Execução refeita.") : t("Execução desfeita."));
}

/** Recomeça uma etapa ou a task inteira, depois de você escolher o que sai. */
export function reiniciar(): void {
  const id = visaoAtual().task.id;
  abrirReiniciar(visaoAtual(), (p) => trocarDeEstado(t("Reiniciando"), () => api.reiniciar(pastaAtual(), id, p.etapa, p.comCodigo, p.specDoZero), t("Reiniciada. Dá para desfazer no alto da task.")));
}

export async function desfazerReinicio(): Promise<void> {
  const id = visaoAtual().task.id;
  await trocarDeEstado(t("Desfazendo"), () => api.desfazerReinicio(pastaAtual(), id), t("Reinício desfeito."));
}

/** Uma mudança que mexe no código: enquanto ela dura, nada mais roda. Diz se deu certo. */
async function trocarDeEstado(titulo: string, fazer: () => Promise<VisaoTask>, aviso: string): Promise<boolean> {
  definir({ executando: titulo });
  try {
    const visao = await fazer();
    definir({ executando: null }, false);
    mostrarTask(visao);
    avisar(aviso);
    return true;
  } catch (erro) {
    definir({ executando: null });
    avisarErro(erro);
    return false;
  }
}

/** Roda de novo os scripts do último QA, ou só o de um critério: sem IA e sem custo. */
export async function rodarScriptsQa(criterioId = ""): Promise<void> {
  const visao = visaoAtual();
  await comPainel(criterioId ? t("Rodando o script de {id}", { id: criterioId }) : t("Rodando os scripts do QA"), () => api.rodarScriptsQa(pastaAtual(), visao.task.id, criterioId));
}

/** Traz a branch principal do remoto para estes repositórios da pasta aberta. */
export async function atualizarComAPrincipal(repositorios: string[]): Promise<ProjetoAtualizado[]> {
  const titulo = t("Atualizando com a branch principal");
  let feitos: ProjetoAtualizado[] = [];
  definir({ executando: titulo });
  abrirPainel(titulo);
  try {
    feitos = await api.atualizarComAPrincipal(pastaAtual(), repositorios);
    avisarNoSistema(estado.projeto?.nome ?? "Crivo", t("{nome}: pronto.", { nome: titulo }));
  } catch (erro) {
    avisarErro(erro);
    avisarNoSistema(estado.projeto?.nome ?? "Crivo", t("{titulo}: falhou. {erro}", { titulo, erro: mensagemDoErro(erro) }));
  } finally {
    definir({ executando: null });
    fecharPainel();
  }
  await recarregarProjeto();
  // O código mudou embaixo da task aberta: o gate dela mostra o que rodar de novo.
  if (estado.tela === "task" && estado.visao) await abrirTask(estado.visao.task.id);
  return feitos;
}

/** Simula ou roda um script pedido na Concluída. Rodar de verdade pede confirmação. */
export async function rodarScript(s: ScriptDaTask, valores: Record<string, string>, simular: boolean): Promise<void> {
  const id = visaoAtual().task.id;
  if (!simular) {
    const u = s.ultima;
    const simulou = u?.simulacao && u.ok && s.argumentos.every((a) => (u.valores[a.nome] ?? "") === (valores[a.nome] ?? ""));
    const argumentos = s.argumentos.filter((a) => valores[a.nome]).map((a) => `${a.nome} = ${valores[a.nome]}`).join(", ");
    const sim = await confirmar(
      t("Rodar {titulo} de verdade?", { titulo: s.titulo }),
      [
        t("Ele muda dados de verdade, e o Crivo não tem como desfazer."),
        argumentos ? t("Argumentos: {argumentos}.", { argumentos }) : "",
        s.simula && !simulou ? t("Você ainda não simulou com estes valores.") : "",
      ].filter(Boolean).join(" "),
      t("Rodar"),
    );
    if (!sim) return;
  }
  await comPainel(simular ? t("Simulando {arquivo}", { arquivo: s.arquivo }) : t("Rodando {arquivo}", { arquivo: s.arquivo }), () => api.rodarScript(pastaAtual(), id, s.nome, valores, simular), (v) => {
    const u = v.task.scripts.find((x) => x.nome === s.nome)?.ultima;
    if (u?.parada) return { texto: t("Script parado no meio."), erro: true };
    if (u?.ok) return { texto: simular ? t("Simulado: nada mudou.") : t("O script rodou."), erro: false };
    return { texto: t("O script falhou: veja a saída."), erro: true };
  });
}

export async function apagarScript(s: ScriptDaTask): Promise<void> {
  const sim = await confirmar(t("Apagar {titulo}?", { titulo: s.titulo }), t("O arquivo {arquivo} sai da task. O que ele já fez continua feito.", { arquivo: s.arquivo }), t("Apagar"));
  if (!sim) return;
  await tentar(async () => mostrarTask(await api.apagarScript(pastaAtual(), visaoAtual().task.id, s.nome)));
}

/** Leva os testes do QA para uma pasta do projeto. */
export async function exportarScripts(destino: string): Promise<Exportados | undefined> {
  const feito = await tentar(() => api.exportarScripts(pastaAtual(), visaoAtual().task.id, destino));
  if (feito) avisar(t("{n} teste(s) em {pasta}.", { n: feito.arquivos.length, pasta: feito.pasta }));
  return feito;
}

// --- Propostas, revisão, memória -------------------------------------------

export async function aplicarProposta(): Promise<void> {
  await tentar(async () => {
    mostrarTask(await api.aplicarProposta(pastaAtual(), visaoAtual().task.id));
    avisar(t("Aplicado no spec.md."));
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
      titulo: t("{achadoId} não procede?", { achadoId }),
      texto: t("O motivo fica registrado e o Revisor não repete o achado nas próximas rodadas."),
      campo: t("Por quê"),
      confirmar: t("Descartar"),
    });
    if (!resposta) return;
    motivo = resposta;
  }
  if (decisao === "adiado") {
    const r = await perguntarPendencia(t("Adiar {achadoId}", { achadoId }), t("O achado vira uma pendência da task: não trava o gate e segue na descrição do PR."));
    if (!r) return;
    [motivo, tipo] = [r.texto, r.tipo];
  }
  await tentar(async () => mostrarTask(await api.decidirAchado(pastaAtual(), visaoAtual().task.id, achadoId, decisao, motivo, tipo)));
}

// --- Ajustes das rejeições, pendências e intervenções ------------------------

/** As duas origens de uma pendência, para o diálogo. */
const TIPOS_PENDENCIA = [
  { valor: "externa", texto: t("Depende de fora") },
  { valor: "negocio", texto: t("Decisão de negócio") },
];

/** Pergunta o que falta e de onde vem. */
async function perguntarPendencia(titulo: string, texto: string): Promise<{ texto: string; tipo: TipoPendencia } | null> {
  const r = await perguntarMais({
    titulo,
    texto,
    campo: t("Do que depende"),
    escolha: { rotulo: t("Origem"), opcoes: TIPOS_PENDENCIA },
    confirmar: t("Virar pendência"),
  });
  return r ? { texto: r.texto, tipo: r.escolha as TipoPendencia } : null;
}

/** Sua dica para a correção de um achado ou critério (componentes/dica.ts). Devolve se gravou. */
export async function orientar(pasta: string, taskId: string, itemId: string, texto: string): Promise<boolean> {
  try {
    const v = await api.orientar(pasta, taskId, itemId, texto);
    // Sem redesenhar: o campo continua com o foco onde você está.
    if (estado.projeto?.pasta === pasta && estado.visao?.task.id === taskId) definir({ visao: v }, false);
    return true;
  } catch (erro) {
    avisarErro(erro);
    return false;
  }
}

/** Ajusta um critério que o QA não aprovou: conferido à mão, adiado ou desfazer. */
export async function ajustarCriterio(criterioId: string, ajuste: AjusteCriterio): Promise<void> {
  let texto = "";
  let tipo: TipoPendencia = "externa";
  if (ajuste === "conferido_a_mao") {
    const r = await perguntar({
      titulo: t("{criterioId} conferido à mão", { criterioId }),
      texto: t("Diga como você conferiu. Vai na tabela de evidências como \"conferido à mão\", ao lado do que o QA viu."),
      campo: t("Como conferi"),
      multilinha: true,
      confirmar: t("Marcar como conferido"),
    });
    if (!r) return;
    texto = r;
  }
  if (ajuste === "adiado") {
    const r = await perguntarPendencia(t("Adiar {criterioId}", { criterioId }), t("O critério vira uma pendência: não trava o gate e segue na descrição do PR."));
    if (!r) return;
    [texto, tipo] = [r.texto, r.tipo];
  }
  await tentar(async () => mostrarTask(await api.ajustarCriterio(pastaAtual(), visaoAtual().task.id, criterioId, ajuste, texto, tipo)));
}

/** A sua marca na tabela do QA (a prova já veio do diálogo). */
export async function marcarCriterio(criterioId: string, marca: Marca, prova: ProvaDaMarca): Promise<void> {
  await tentar(async () => mostrarTask(await api.marcarCriterio(pastaAtual(), visaoAtual().task.id, criterioId, marca, prova)));
}

/** O QA do time devolveu a entrega: registra e, se você pedir, já manda corrigir. */
export function registrarReject(): void {
  abrirReject(visaoAtual(), async (r, corrigir) => {
    const v = await tentar(() => api.registrarReject(pastaAtual(), visaoAtual().task.id, r.texto, r.criterio, r.esperado));
    if (!v) return false;
    mostrarTask(v);
    if (corrigir) void executarAcao("corrigir_qa");
    else avisar(t("Reject registrado. A task está no QA, com o critério para corrigir."));
    return true;
  });
}

/** Deixa uma checagem do gate como pendência (ela deixa de travar esta etapa). */
export async function adiarChecagem(descricao: string): Promise<void> {
  const r = await perguntarPendencia(t("Não travar \"{descricao}\"", { descricao }), t("A checagem vira um aviso com a pendência à vista. Quando resolver a pendência, ela volta a travar."));
  if (!r) return;
  await tentar(async () => mostrarTask(await api.adiarChecagem(pastaAtual(), visaoAtual().task.id, descricao, r.tipo, r.texto)));
}

export async function novaPendencia(): Promise<void> {
  const r = await perguntarPendencia(t("Nova pendência"), t("Algo que a task depende e que não está nas suas mãos. Fica à vista e vai para o PR."));
  if (!r) return;
  await tentar(async () => mostrarTask(await api.novaPendencia(pastaAtual(), visaoAtual().task.id, r.tipo, r.texto)));
}

export async function resolverPendencia(id: string): Promise<void> {
  const r = await perguntar({ titulo: t("Resolver {id}", { id }), texto: t("O item que ela segurava volta a valer (e a travar, se ainda não passou)."), campo: t("Como resolveu (opcional)"), opcional: true, confirmar: t("Resolver") });
  if (r === null) return;
  await tentar(async () => mostrarTask(await api.resolverPendencia(pastaAtual(), visaoAtual().task.id, id, r)));
}

export async function desativarNota(id: string): Promise<void> {
  await tentar(async () => mostrarTask(await api.desativarNota(pastaAtual(), visaoAtual().task.id, id)));
}

/**
 * Intervir: uma mudança de rumo ou de negócio no meio da etapa. Vira uma nota
 * que vai no prompt de todos (e, se marcar, uma linha na spec). Com um
 * agente rodando, ele é parado e roda de novo já com a intervenção.
 */
export async function intervir(): Promise<void> {
  const rodando = estado.executando !== null && ultimaExecucao !== null;
  const r = await perguntarMais({
    titulo: t("Intervir na task"),
    texto: rodando
      ? t("Há um agente trabalhando ({executando}). Ele é parado e roda de novo já com isto.", { executando: estado.executando })
      : t("Vale para todos os agentes daqui em diante, acima do plano. Ex.: \"O desconto agora é 15%\", \"não mexa no módulo de pagamentos\"."),
    campo: t("O que mudou"),
    multilinha: true,
    marcar: [{ texto: t("É uma mudança de negócio: registrar também na spec (Mudanças durante a task)"), inicial: false }, ...(rodando ? [{ texto: t("Rodar de novo com isto"), inicial: true }] : [])],
    confirmar: t("Intervir"),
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
  avisar(t("Intervenção registrada."));
  if (repetir) await executarAcao(repetir.acao, repetir.instrucao);
}

/** O agente que continua o trabalho de cada etapa depois das suas respostas. */
const ACAO_DA_ETAPA: Partial<Record<Etapa, Acao>> = { especificar: "especificar", planejar: "planejar", implementar: "implementar", revisar: "revisar", qa: "qa" };

/** Salva as respostas às perguntas dos agentes; com `continuar`, roda o agente da etapa já com elas. */
export async function responderPerguntas(respostas: RespostaPergunta[], continuar: boolean): Promise<void> {
  const v = await tentar(async () => {
    await salvarSpecPendente(); // as respostas também vão para o spec.md
    return api.responderPerguntas(pastaAtual(), visaoAtual().task.id, respostas);
  });
  if (!v) return;
  mostrarTask(v);
  const acao = ACAO_DA_ETAPA[v.task.etapa];
  if (continuar && acao) await executarAcao(acao);
  else avisar(t("Respostas salvas na spec."));
}

export async function gravarMemoria(itens: ItemMemoria[]): Promise<boolean> {
  const visao = await tentar(() => api.gravarMemoria(pastaAtual(), visaoAtual().task.id, itens));
  if (!visao) return false;
  mostrarTask(visao);
  avisar(t("Gravado na memória do projeto."));
  await recarregarProjeto();
  return true;
}

export async function copiarComando(comando: string): Promise<void> {
  await tentar(async () => {
    await navigator.clipboard.writeText(comando);
    avisar(t("Comando copiado."));
  });
}

export async function copiarEvidencias(): Promise<void> {
  await tentar(async () => {
    const tabela = await api.tabelaEvidencias(pastaAtual(), visaoAtual().task.id);
    await navigator.clipboard.writeText(tabela);
    avisar(t("Tabela copiada em Markdown. Cole no PR."));
  });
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
