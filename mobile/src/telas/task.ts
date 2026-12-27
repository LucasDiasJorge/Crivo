/**
 * Tela da task no celular: tudo o que o app do PC faz numa task, em uma coluna.
 *
 * Em cima, as etapas e o gate; no meio, o que a etapa atual pede (spec, plano,
 * implementação, revisão, QA ou conclusão); embaixo, voltar/avançar.
 * As execuções de IA rodam no PC e são acompanhadas pela folha de progresso.
 */

import { avisar, avisarErro } from "../../../src/componentes/avisos.js";
import { confirmar, perguntar, perguntarMais } from "../../../src/componentes/dialogo.js";
import { editorMarkdown } from "../../../src/componentes/editor-markdown.js";
import { atalhosDaSpec } from "../../../src/componentes/editor-visual.js";
import { barraEtapas } from "../../../src/componentes/etapas.js";
import { type AcoesCriterios, linhasDoQa, passou, placar, precisaCorrecao, tabelaCriterios } from "../../../src/componentes/criterios-qa.js";
import { cartaoGate } from "../../../src/componentes/gate.js";
import { faixaPendencias } from "../../../src/componentes/pendencias.js";
import { cartaoPerguntas } from "../../../src/componentes/perguntas.js";
import { situacaoDaTask } from "../../../src/componentes/situacao-task.js";
import { perguntarTeto } from "../../../src/componentes/teto.js";
import { nomeDaAcao } from "../../../src/componentes/historico.js";
import { cartaoRaciocinio } from "../../../src/componentes/raciocinio.js";
import { abrirReiniciar, podeReiniciar } from "../../../src/componentes/reiniciar.js";
import { abrirReject } from "../../../src/componentes/reject.js";
import { tagsDaTask } from "../../../src/componentes/tags.js";
import { avisoDosTestes, cartaoVerificacao } from "../../../src/componentes/verificacao.js";
import { custoDaTask, h } from "../../../src/dom.js";
import { renderizarMarkdown } from "../../../src/markdown.js";
import type { Acao, Achado, AjusteCriterio, Pergunta, ResultadoCriterio, RespostaPergunta, TipoPendencia, VisaoTask } from "../../../src/tipos.js";
import { custoIncompleto, ETAPAS, indiceEtapa, NOME_SEVERIDADE } from "../../../src/tipos.js";
import { pc } from "../api.js";
import { definir, estado, pasta } from "../estado.js";
import { acompanhar } from "../progresso.js";
import { numero, t, traduzir } from "../../../src/i18n.js";

/** O agente de cada etapa: a ação e o texto do botão. */
const ACAO_DA_ETAPA: Record<VisaoTask["task"]["etapa"], [Acao, string]> = {
  especificar: ["especificar", t("Pedir ao Especificador")],
  planejar: ["planejar", t("Pedir plano ao Planejador")],
  implementar: ["implementar", t("Implementar")],
  revisar: ["revisar", t("Revisar")],
  qa: ["qa", t("Testar os critérios")],
  concluida: ["memoria", t("Pedir sugestões ao Arquivista")],
};

/** Modo do cartão da spec (ver formatado ou editar o texto). */
let modoSpec: "ver" | "editar" = "ver";

// --- Ações (todas recarregam a task no fim) -----------------------------------

/** Faz uma chamada que devolve a task nova e põe na tela. */
async function trocarTask(fn: () => Promise<VisaoTask>, aviso = ""): Promise<void> {
  try {
    definir({ visao: await fn() });
    if (aviso) avisar(aviso);
  } catch (erro) {
    avisarErro(erro);
  }
}

/** Troca as tags sem redesenhar a tela: a fileira delas se redesenha sozinha. */
async function definirTags(tags: string[]): Promise<string[] | null> {
  try {
    const v = await pc.definirTags(pasta(), estado.visao!.task.id, tags);
    estado.visao = v;
    const item = estado.projeto?.tasks.find((x) => x.id === v.task.id);
    if (item) item.tags = v.task.tags;
    return v.task.tags ?? [];
  } catch (erro) {
    avisarErro(erro);
    return null;
  }
}

/** Relê a task. Devolve como foram os testes do projeto, se rodaram desde a última leitura. */
async function recarregar(): Promise<ReturnType<typeof avisoDosTestes>> {
  const antes = estado.visao;
  if (!antes) return null;
  await trocarTask(() => pc.abrirTask(pasta(), antes.task.id));
  return estado.visao ? avisoDosTestes(antes, estado.visao) : null;
}

/** A última execução pedida (para "Intervir" rodar de novo a mesma coisa). */
let ultima: { acao: Acao; titulo: string; instrucao: string } | null = null;

async function rodar(acao: Acao, titulo: string, instrucao = ""): Promise<void> {
  const id = estado.visao!.task.id;
  ultima = { acao, titulo, instrucao };
  try {
    await acompanhar(titulo, () => pc.executar(pasta(), id, acao, instrucao), recarregar, intervir);
  } catch (erro) {
    avisarErro(erro);
  }
}

// --- Pendências, intervenções e ajustes (os mesmos do PC) -------------------------

const TIPOS = [
  { valor: "externa", texto: t("Depende de fora") },
  { valor: "negocio", texto: t("Decisão de negócio") },
];

async function perguntarPendencia(titulo: string): Promise<{ texto: string; tipo: TipoPendencia } | null> {
  const r = await perguntarMais({ titulo, texto: t("Vira uma pendência: não trava o gate e segue na descrição do PR."), campo: t("Do que depende"), escolha: { rotulo: t("Origem"), opcoes: TIPOS }, confirmar: t("Virar pendência") });
  return r ? { texto: r.texto, tipo: r.escolha as TipoPendencia } : null;
}

/** Mudança de rumo ou de negócio. Com o PC rodando um agente: para, registra e roda de novo. */
async function intervir(): Promise<void> {
  const rodando = estado.acompanhando && ultima !== null;
  const r = await perguntarMais({
    titulo: t("Intervir na task"),
    texto: rodando ? t("O agente é parado e roda de novo já com isto.") : t("Vale para todos os agentes daqui em diante, acima do plano."),
    campo: t("O que mudou"),
    multilinha: true,
    marcar: [{ texto: t("Mudança de negócio: registrar também na spec") }, ...(rodando ? [{ texto: t("Rodar de novo com isto"), inicial: true }] : [])],
    confirmar: t("Intervir"),
  });
  if (!r) return;
  const repetir = rodando && r.marcados[1] ? ultima : null;
  if (rodando) {
    await pc.pararExecucao();
    for (let i = 0; i < 100 && estado.acompanhando; i++) await new Promise((ok) => setTimeout(ok, 200));
  }
  await trocarTask(() => pc.intervir(pasta(), estado.visao!.task.id, r.texto, r.marcados[0]), t("Intervenção registrada."));
  if (repetir) await rodar(repetir.acao, repetir.titulo, repetir.instrucao);
}

const acoesPendencias = {
  intervir: () => void intervir(),
  novaPendencia: async () => {
    const r = await perguntarPendencia(t("Nova pendência"));
    if (r) await trocarTask(() => pc.novaPendencia(pasta(), estado.visao!.task.id, r.tipo, r.texto));
  },
  resolver: async (id: string) => {
    const r = await perguntar({ titulo: t("Resolver {id}", { id }), campo: t("Como resolveu (opcional)"), opcional: true, confirmar: t("Resolver") });
    if (r !== null) await trocarTask(() => pc.resolverPendencia(pasta(), estado.visao!.task.id, id, r));
  },
  tirarNota: (id: string) => void trocarTask(() => pc.desativarNota(pasta(), estado.visao!.task.id, id)),
};

/** Salva as respostas às perguntas dos agentes; com `continuar`, roda o agente da etapa. */
async function responderPerguntas(respostas: RespostaPergunta[], continuar: boolean): Promise<void> {
  try {
    definir({ visao: await pc.responderPerguntas(pasta(), estado.visao!.task.id, respostas) });
  } catch (erro) {
    avisarErro(erro);
    return;
  }
  if (continuar) await rodar(...ACAO_DA_ETAPA[estado.visao!.task.etapa]);
  else avisar(t("Respostas salvas na spec."));
}

/** O nome de quem perguntou (o celular não carrega a equipe). */
const NOME_DO_AGENTE: Partial<Record<Pergunta["papel"], string>> = {
  entrevistador: t("Entrevistador"),
  especificador: t("Especificador"),
  planejador: t("Planejador"),
  desenvolvedor: t("Desenvolvedor"),
  revisor: t("Revisor"),
  qa: t("QA"),
};

async function adiarChecagem(descricao: string): Promise<void> {
  const r = await perguntarPendencia(t("Não travar \"{descricao}\"", { descricao }));
  if (r) await trocarTask(() => pc.adiarChecagem(pasta(), estado.visao!.task.id, descricao, r.tipo, r.texto));
}

/** Sua dica para a correção (achado ou critério): vai para o Desenvolvedor. */
function campoDica(id: string, valor: string): HTMLElement {
  return h("input", {
    type: "text",
    class: "campo-dica",
    value: valor,
    placeholder: t("Dica para a correção (opcional)"),
    onchange: (e: Event) => void pc.orientar(pasta(), estado.visao!.task.id, id, (e.target as HTMLInputElement).value).then((v) => (estado.visao = v)).catch(avisarErro),
  });
}

async function verificar(): Promise<void> {
  const id = estado.visao!.task.id;
  try {
    await acompanhar(t("Verificação"), () => pc.rodarVerificacao(pasta(), id), recarregar);
  } catch (erro) {
    avisarErro(erro);
  }
}

/** O piloto automático do PC: segue enquanto os gates passam. */
async function seguirSozinho(): Promise<void> {
  const id = estado.visao!.task.id;
  const ok = await confirmar(t("Seguir sozinho?"), t("O PC avança pelas etapas enquanto os gates passam e para quando precisa de você. Ele nunca conclui a task nem commita."), t("Seguir sozinho"));
  if (!ok) return;
  try {
    await acompanhar(t("Seguindo sozinho"), () => pc.seguirSozinho(pasta(), id), async () => {
      await recarregar();
      const motivo = estado.visao?.task.historico.at(-1)?.texto;
      return motivo ? { texto: traduzir(motivo), erro: false } : null;
    });
  } catch (erro) {
    avisarErro(erro);
  }
}

async function liberarTeto(v: VisaoTask): Promise<void> {
  const valor = await perguntarTeto(v);
  if (valor !== null) await trocarTask(() => pc.liberarTeto(pasta(), v.task.id, valor), t("Liberado. Peça de novo o que faltou."));
}

async function rodarScripts(criterioId = ""): Promise<void> {
  const id = estado.visao!.task.id;
  try {
    await acompanhar(criterioId ? t("Rodando o script de {id}", { id: criterioId }) : t("Rodando os scripts do QA"), () => pc.rodarScriptsQa(pasta(), id, criterioId), recarregar);
  } catch (erro) {
    avisarErro(erro);
  }
}

// --- Tela --------------------------------------------------------------------------

export function telaTask(): HTMLElement {
  const v = estado.visao;
  if (!v) return h("div");
  return h(
    "div",
    { class: "coluna" },
    // Os mesmos componentes do PC: barra de etapas, faixa de pendências e gate.
    barraEtapas(v.task),
    h("p", { class: "pequeno-texto" }, `${v.task.id} · ${custoDaTask(v.custo_usd, custoIncompleto(v.task))}${v.task.origem ? ` · ${v.task.origem.chave}` : ""}`),
    tagsDaTask(v.task.tags, estado.projeto?.tasks ?? [], definirTags),
    situacaoDaTask(
      v,
      {
        liberarTeto: () => void liberarTeto(v),
        continuar: (acao) => void rodar(acao, nomeDaAcao(acao)),
        esquecer: () => void trocarTask(() => pc.esquecerInterrompida(pasta(), v.task.id)),
        desfazerReinicio: () => void trocarTask(() => pc.desfazerReinicio(pasta(), v.task.id), t("Reinício desfeito.")),
        abrir: (id) => void trocarTask(() => pc.abrirTask(pasta(), id)),
      },
      estado.acompanhando,
    ),
    faixaPendencias(v, acoesPendencias, estado.acompanhando),
    cartaoPerguntas(v, { responder: (r, continuar) => void responderPerguntas(r, continuar), nomeDoAgente: (papel) => NOME_DO_AGENTE[papel] ?? papel }, estado.acompanhando),
    cartaoGate(v.gate, adiarChecagem),
    cartaoRaciocinio(v.task),
    v.task.proposta ? cartaoProposta(v) : null,
    painelDaEtapa(v),
    cartaoAgente(v),
    rodape(v),
    podeReiniciar(v) ? h("button", { class: "botao fantasma largo", disabled: estado.acompanhando, onclick: () => reiniciar(v) }, t("Reiniciar…")) : null,
  );
}

/** Recomeçar uma etapa ou a task inteira: o mesmo diálogo do PC. */
function reiniciar(v: VisaoTask): void {
  abrirReiniciar(v, async (p) => {
    try {
      definir({ visao: await pc.reiniciar(pasta(), v.task.id, p.etapa, p.comCodigo, p.specDoZero) });
    } catch (erro) {
      avisarErro(erro);
      return false;
    }
    avisar(t("Reiniciada. Dá para desfazer no alto da task."));
    return true;
  });
}

function cartaoProposta(v: VisaoTask): HTMLElement | null {
  const p = v.task.proposta;
  if (!p) return null;
  const id = v.task.id;
  if (p.tipo === "memoria") {
    return h(
      "section",
      { class: "cartao destaque" },
      h("span", { class: "rotulo" }, t("Memória proposta pelo Arquivista")),
      p.itens.length
        ? p.itens.map((item) => h("div", null, h("strong", null, `${item.tipo === "decisao" ? t("Decisão") : t("Aprendizado")}: ${item.titulo}`), h("p", { class: "suave-texto" }, item.texto)))
        : h("p", { class: "vazio" }, t("Nada que valha registrar.")),
      h(
        "div",
        { class: "botoes" },
        p.itens.length ? h("button", { class: "botao primario", onclick: () => trocarTask(() => pc.gravarMemoria(pasta(), id, p.itens), t("Gravado na memória do projeto.")) }, t("Gravar todos")) : null,
        h("button", { class: "botao secundario", onclick: () => trocarTask(() => pc.descartarProposta(pasta(), id)) }, t("Descartar")),
      ),
    );
  }
  return h(
    "section",
    { class: "cartao destaque" },
    h("span", { class: "rotulo" }, p.tipo === "spec" ? t("Proposta do Especificador") : t("Plano proposto")),
    p.tipo === "spec" && p.mudancas.length ? h("ul", null, p.mudancas.map((m) => h("li", null, m))) : null,
    h("details", null, h("summary", null, t("Ver o texto proposto")), renderizarMarkdown(p.texto)),
    h(
      "div",
      { class: "botoes" },
      h("button", { class: "botao primario", onclick: () => trocarTask(() => pc.aplicarProposta(pasta(), id), t("Aplicado no spec.md.")) }, t("Aplicar")),
      h("button", { class: "botao secundario", onclick: () => trocarTask(() => pc.descartarProposta(pasta(), id)) }, t("Descartar")),
    ),
  );
}

/** O botão do agente da etapa, com a instrução extra opcional. */
function cartaoAgente(v: VisaoTask): HTMLElement {
  const [acao, rotulo] = ACAO_DA_ETAPA[v.task.etapa];
  const perguntar: [Acao, string] = ["perguntar", t("Perguntar sobre o escopo")];
  const instrucao = h("input", { type: "text", placeholder: t("Instrução extra (opcional)") });
  return h(
    "section",
    { class: "cartao" },
    instrucao,
    h("button", { class: "botao primario largo", disabled: estado.acompanhando, onclick: () => rodar(acao, rotulo, instrucao.value) }, rotulo),
    // Antes da spec, o Entrevistador pergunta o que falta decidir.
    v.task.etapa === "especificar" ? h("button", { class: "botao secundario largo", disabled: estado.acompanhando, onclick: () => rodar(...perguntar, instrucao.value) }, perguntar[1]) : null,
    // Um PC com um Crivo anterior não conhece o piloto.
    v.checagens && v.task.etapa !== "concluida" ? h("button", { class: "botao fantasma largo", disabled: estado.acompanhando, onclick: () => void seguirSozinho() }, t("Seguir sozinho…")) : null,
  );
}

function painelDaEtapa(v: VisaoTask): HTMLElement | null {
  switch (v.task.etapa) {
    case "especificar":
      return cartaoSpec(v);
    case "planejar":
      return h("div", { class: "coluna" }, cartaoAprovar(v), cartaoSpec(v));
    case "implementar":
      return h("div", { class: "coluna" }, cartaoRelato(v), testesDoProjeto(v));
    case "revisar":
      return h("div", { class: "coluna" }, v.gate.falta_verificar ? testesDoProjeto(v) : null, cartaoRevisao(v));
    case "qa":
      return h("div", { class: "coluna" }, v.gate.falta_verificar ? testesDoProjeto(v) : null, cartaoQa(v));
    case "concluida":
      return cartaoConcluida(v);
  }
}

/**
 * A spec: ver, editar no documento formatado (o mesmo editor do PC) ou no texto
 * em Markdown. O Salvar é explícito: no celular não há autosave.
 */
function cartaoSpec(v: VisaoTask): HTMLElement {
  const editor = editorMarkdown({ texto: v.spec_md, rotulo: t("Spec"), atalhos: atalhosDaSpec() });
  const salvar = () => trocarTask(() => pc.salvarSpec(pasta(), v.task.id, editor.texto()), t("Spec salva."));
  const conteudo = h("div");
  const alternador = h("div", { class: "segmentado" });
  const desenhar = () => {
    const botao = (modo: "ver" | "editar", rotulo: string) =>
      h("button", { class: modoSpec === modo ? "escolhido" : "", onclick: () => ((modoSpec = modo), desenhar()) }, rotulo);
    alternador.replaceChildren(botao("ver", t("Ver")), botao("editar", t("Editar")));
    // Voltar para Ver mostra o que você escreveu, mesmo antes de salvar.
    if (modoSpec === "ver") conteudo.replaceChildren(renderizarMarkdown(editor.texto()));
    else conteudo.replaceChildren(editor.alternador, editor.corpo);
    rodape.hidden = modoSpec === "ver" && editor.texto() === v.spec_md;
  };
  const rodape = h("button", { class: "botao primario largo", onclick: salvar }, t("Salvar spec"));
  desenhar();
  return h("section", { class: "cartao" }, h("div", { class: "cartao-topo" }, h("span", { class: "rotulo" }, t("Spec")), alternador), conteudo, rodape);
}

function cartaoAprovar(v: VisaoTask): HTMLElement {
  const caixa = h("input", {
    type: "checkbox",
    checked: v.task.plano_aprovado,
    style: "width:22px;height:22px",
    onchange: (e: Event) => trocarTask(() => pc.aprovarPlano(pasta(), v.task.id, (e.target as HTMLInputElement).checked)),
  });
  return h("label", { class: "cartao marcar" }, caixa, t("Li o plano e aprovo"));
}

/** O que o Desenvolvedor disse que fez. */
function cartaoRelato(v: VisaoTask): HTMLElement | null {
  const r = v.task.implementacao;
  if (!r) return null;
  return h(
    "section",
    { class: "cartao" },
    h("span", { class: "rotulo" }, r.correcao ? t("Última correção") : t("Última implementação")),
    h("p", null, r.resumo),
    r.arquivos_alterados.length ? h("p", { class: "pequeno-texto mono" }, r.arquivos_alterados.join(" · ")) : null,
    r.pendencias.length ? h("ul", null, r.pendencias.map((p) => h("li", null, p))) : null,
  );
}

/** O mesmo cartão do PC. Em Revisar e no QA, só quando o gate pede os testes de novo. */
function testesDoProjeto(v: VisaoTask): HTMLElement {
  return cartaoVerificacao(v, {
    rodar: () => void verificar(),
    corrigir: () => void rodar("corrigir_verificacao", t("Corrigindo a verificação")),
    semComando: t("Sem comando de teste (configure no PC)."),
    ocupado: estado.acompanhando,
  });
}

function cartaoRevisao(v: VisaoTask): HTMLElement {
  const r = v.task.revisoes[v.task.revisoes.length - 1];
  if (!r) return h("p", { class: "vazio" }, t("Ainda sem revisão."));
  const aceitos = r.achados.filter((a) => a.decisao === "aceito").length;
  const semDecisao = r.achados.filter((a) => a.decisao === "pendente");
  return h(
    "section",
    { class: "cartao" },
    h("div", { class: "cartao-topo" }, h("span", { class: "rotulo" }, t("Rodada {rodada}", { rodada: r.rodada })), h("span", { class: "selo" }, t("nota {v}", { v: numero(r.nota, 1) }))),
    r.resumo ? h("p", null, r.resumo) : null,
    r.achados.length ? r.achados.map((a) => cartaoAchado(v, a)) : h("p", { class: "suave-texto" }, t("Nenhum achado. ✓")),
    semDecisao.length > 1
      ? h(
          "button",
          {
            class: "botao fantasma",
            onclick: async () => {
              for (const a of semDecisao) await trocarTask(() => pc.decidirAchado(pasta(), v.task.id, a.id, "aceito", ""));
            },
          },
          t("Aceitar os {length} sem decisão", { length: semDecisao.length }),
        )
      : null,
    aceitos
      ? h("button", { class: "botao primario largo", disabled: estado.acompanhando, onclick: () => rodar("corrigir_revisao", t("Corrigindo os achados")) }, t("Corrigir {aceitos} aceito(s)", { aceitos }))
      : null,
  );
}

function cartaoAchado(v: VisaoTask, a: Achado): HTMLElement {
  const decidir = async (decisao: Achado["decisao"]) => {
    let motivo = "";
    let tipo: TipoPendencia = "externa";
    if (decisao === "descartado") {
      const r = await perguntar({ titulo: t("{id} não procede?", { id: a.id }), campo: t("Por quê"), confirmar: t("Descartar") });
      if (!r) return;
      motivo = r;
    }
    if (decisao === "adiado") {
      const r = await perguntarPendencia(t("Adiar {id}", { id: a.id }));
      if (!r) return;
      [motivo, tipo] = [r.texto, r.tipo];
    }
    await trocarTask(() => pc.decidirAchado(pasta(), v.task.id, a.id, decisao, motivo, tipo));
  };
  const ROTULO: Record<string, string> = { aceito: t("aceito · vai para correção"), corrigido: t("corrigido à mão"), descartado: t("não procede: {motivo_descarte}", { motivo_descarte: a.motivo_descarte }), adiado: `adiado: ${a.motivo_descarte}` };
  const botao = (rotulo: string, d: Achado["decisao"], classe = "fantasma") => h("button", { class: `botao ${classe} pequeno`, onclick: () => decidir(d) }, rotulo);
  return h(
    "article",
    { class: `achado ${a.severidade} ${["descartado", "corrigido", "adiado"].includes(a.decisao) ? "descartado" : ""}` },
    h(
      "div",
      { class: "linha-topo" },
      h("span", { class: `selo ${a.severidade === "bloqueia" ? "erro" : a.severidade === "importante" ? "aviso" : ""}` }, NOME_SEVERIDADE[a.severidade]),
      h("span", { class: "pequeno-texto mono" }, a.linha ? `${a.arquivo}:${a.linha}` : a.arquivo),
      a.decisao !== "pendente" ? h("span", { class: `selo ${a.decisao === "aceito" ? "destaque" : a.decisao === "corrigido" ? "ok" : ""}` }, ROTULO[a.decisao]) : null,
    ),
    h("strong", null, a.problema),
    h("p", { class: "pequeno-texto" }, a.cenario),
    h("p", { class: "pequeno-texto" }, t("Sugestão: {sugestao}", { sugestao: a.sugestao })),
    a.decisao === "aceito" ? campoDica(a.id, a.orientacao) : null,
    a.decisao === "pendente"
      ? h("div", { class: "botoes" }, botao(t("Aceitar"), "aceito", "secundario"), botao(t("Já corrigi"), "corrigido"), botao(t("Não procede…"), "descartado"), botao(t("Adiar…"), "adiado"))
      : h("div", { class: "botoes" }, a.decisao === "aceito" ? botao(t("Já corrigi"), "corrigido") : null, botao(t("Desfazer"), "pendente")),
  );
}

async function ajustar(v: VisaoTask, r: ResultadoCriterio, ajuste: AjusteCriterio): Promise<void> {
  let texto = "";
  let tipo: TipoPendencia = "externa";
  if (ajuste === "conferido_a_mao") {
    const item = await perguntar({ titulo: t("{id} conferido à mão", { id: r.id }), texto: t("Vai na tabela de evidências como \"conferido à mão\"."), campo: t("Como conferi"), multilinha: true, confirmar: t("Marcar") });
    if (!item) return;
    texto = item;
  }
  if (ajuste === "adiado") {
    const p = await perguntarPendencia(t("Adiar {id}", { id: r.id }));
    if (!p) return;
    [texto, tipo] = [p.texto, p.tipo];
  }
  await trocarTask(() => pc.ajustarCriterio(pasta(), v.task.id, r.id, ajuste, texto, tipo));
}

/** A mesma tabela do PC: aqui, cada critério vira um bloco. */
function cartaoQa(v: VisaoTask): HTMLElement {
  const r = v.task.qa[v.task.qa.length - 1] ?? null;
  const falhas = r?.resultados.filter(precisaCorrecao).length ?? 0;
  const faltam = r ? v.criterios.filter((c) => !r.resultados.some((x) => x.id === c.id)).length : 0;
  const retestar = falhas + faltam;
  const acoes: AcoesCriterios = {
    marcar: (id, marca, prova) => void trocarTask(() => pc.marcarCriterio(pasta(), v.task.id, id, marca, prova)),
    ajustar: (x, ajuste) => void ajustar(v, x, ajuste),
    rodar: (id) => void rodarScripts(id),
    dica: (x) => campoDica(x.id, x.orientacao),
  };
  return h(
    "section",
    { class: "cartao" },
    h("div", { class: "cartao-topo" }, h("span", { class: "rotulo" }, r ? t("Critérios de aceite · rodada {rodada}", { rodada: r.rodada }) : t("Critérios de aceite")), placar(linhasDoQa(v, r))),
    tabelaCriterios(v, r, acoes, estado.acompanhando),
    r?.resultados.some((x) => x.script) ? h("button", { class: "botao secundario largo", disabled: estado.acompanhando, onclick: () => void rodarScripts() }, t("Rodar os scripts de novo")) : null,
    falhas ? h("button", { class: "botao primario largo", disabled: estado.acompanhando, onclick: () => rodar("corrigir_qa", t("Corrigindo os critérios")) }, t("Corrigir {falhas} critério(s)", { falhas })) : null,
    r && retestar
      ? h(
          "button",
          { class: "botao secundario largo", disabled: estado.acompanhando, onclick: () => rodar("retestar_qa", t("Testando de novo o que faltava")) },
          falhas === 0 ? t("Testar o que falta ({faltam})", { faltam }) : retestar === 1 ? t("Testar de novo só esse") : t("Testar de novo só esses {falhas}", { falhas: retestar }),
        )
      : null,
    botaoReject(v),
  );
}

/** O QA do time devolveu a entrega: o mesmo diálogo do PC. */
function botaoReject(v: VisaoTask): HTMLElement | null {
  if (!v.task.rejects) return null; // um PC com o Crivo de antes dos rejects
  const registrar = () =>
    abrirReject(v, async (r, corrigir) => {
      try {
        definir({ visao: await pc.registrarReject(pasta(), v.task.id, r.texto, r.criterio, r.esperado) });
      } catch (erro) {
        avisarErro(erro);
        return false;
      }
      if (corrigir) void rodar("corrigir_qa", t("Corrigindo os critérios"));
      else avisar(t("Reject registrado. A task está no QA, com o critério para corrigir."));
      return true;
    });
  return h("button", { class: "botao fantasma largo", disabled: estado.acompanhando, onclick: registrar }, t("O QA rejeitou…"));
}

function cartaoConcluida(v: VisaoTask): HTMLElement {
  const qa = v.task.qa[v.task.qa.length - 1];
  const passaram = qa?.resultados.filter(passou).length ?? 0;
  return h(
    "section",
    { class: "cartao" },
    h("h2", null, t("Pronta para o seu commit.")),
    h("p", { class: "suave-texto" }, t("{v}{custo} · {length} execução(ões)", { v: qa ? t("{passaram}/{length} critérios no QA · ", { passaram, length: qa.resultados.length }) : "", custo: custoDaTask(v.custo_usd, custoIncompleto(v.task)), length: v.task.execucoes.length })),
    h("p", { class: "pequeno-texto" }, t("Para gravar na memória: peça sugestões ao Arquivista abaixo e grave a proposta.")),
    botaoReject(v),
  );
}

function rodape(v: VisaoTask): HTMLElement {
  const atual = indiceEtapa(v.task.etapa);
  const avancar = async () => {
    let justificativa = "";
    if (!v.gate.passou) {
      const motivo = await perguntar({ titulo: t("Avançar sem passar no gate?"), texto: t("Fica registrado no histórico da task."), campo: t("Por quê?"), multilinha: true, confirmar: t("Avançar") });
      if (!motivo) return;
      justificativa = motivo;
    }
    try {
      definir({ visao: await pc.avancar(pasta(), v.task.id, justificativa) });
    } catch (erro) {
      avisarErro(erro);
      await recarregar(); // o código pode ter mudado no PC: o gate mostra o que falta
    }
  };
  return h(
    "div",
    { class: "rodape-movel" },
    atual > 0 ? h("button", { class: "botao secundario", disabled: estado.acompanhando, onclick: () => trocarTask(() => pc.voltar(pasta(), v.task.id)) }, t("Voltar")) : null,
    atual < ETAPAS.length - 1
      ? h("button", { class: `botao ${v.gate.passou ? "primario" : "secundario"}`, disabled: estado.acompanhando, onclick: avancar }, v.gate.passou ? t("Avançar") : t("Avançar…"))
      : null,
  );
}
