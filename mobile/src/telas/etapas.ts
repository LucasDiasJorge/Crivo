/** O que cada etapa mostra no celular: a spec, o plano, a implementação, a revisão, o QA e a conclusão. */

import { aceitarTodos, botoesDoAchado, classeDoAchado, seloDaDecisao, seloDaSeveridade } from "../../../src/componentes/achado.js";
import { linhasDoQa, oQueFalta, passou, placar, rotuloRetestar, tabelaCriterios } from "../../../src/componentes/criterios-qa.js";
import { campoDica } from "../../../src/componentes/dica.js";
import { editorMarkdown } from "../../../src/componentes/editor-markdown.js";
import { atalhosDaSpec } from "../../../src/componentes/editor-visual/secoes.js";
import { tituloDoRelato } from "../../../src/componentes/progresso-da-branch.js";
import { cartaoVerificacao } from "../../../src/componentes/verificacao.js";
import { avisar } from "../../../src/componentes/avisos.js";
import { custoDaTask, h } from "../../../src/dom.js";
import { numero, t } from "../../../src/i18n.js";
import { renderizarMarkdown } from "../../../src/markdown.js";
import { custoIncompleto } from "../../../src/nomes.js";
import type { Acao, Achado, VisaoTask } from "../../../src/tipos.js";
import { acoes } from "../acoes.js";
import { pc } from "../api.js";
import { estado } from "../estado.js";

export function painelDaEtapa(v: VisaoTask): HTMLElement | null {
  const coluna = (...cartoes: (HTMLElement | null)[]) => h("div", { class: "coluna" }, cartoes);
  const testesQueFaltam = v.gate.falta_verificar ? testesDoProjeto(v) : null;
  switch (v.task.etapa) {
    case "especificar":
      return cartaoSpec(v);
    case "planejar":
      return coluna(cartaoAprovar(v), cartaoSpec(v));
    case "implementar":
      return coluna(cartaoRelato(v), testesDoProjeto(v));
    case "revisar":
      return coluna(testesQueFaltam, cartaoRevisao(v));
    case "qa":
      return coluna(testesQueFaltam, cartaoQa(v));
    case "concluida":
      return cartaoConcluida(v);
  }
}

/** Um botão que chama um agente. */
const pedir = (acao: Acao, texto: string, classe = "primario") => h("button", { class: `botao ${classe} largo`, disabled: estado.acompanhando, onclick: () => acoes.executar(acao) }, texto);

const dica = (id: string, salva: string) => campoDica({ salva, placeholder: t("Dica para a correção (opcional)"), ...acoes.dicaPara(id) });

// --- Spec, plano e implementação -----------------------------------------------------

/** Modo do cartão da spec (ver formatado ou editar o texto). */
let modoSpec: "ver" | "editar" = "ver";

/**
 * A spec: ver, editar no documento formatado (o mesmo editor do PC) ou no texto
 * em Markdown. O Salvar é explícito: no celular não há autosave.
 */
function cartaoSpec(v: VisaoTask): HTMLElement {
  const editor = editorMarkdown({ texto: v.spec_md, rotulo: t("Spec"), atalhos: atalhosDaSpec() });
  const salvar = async () => {
    if (await acoes.mudar(pc.salvarSpec, editor.texto())) avisar(t("Spec salva."));
  };
  const conteudo = h("div");
  const alternador = h("div", { class: "segmentado" });
  const rodape = h("button", { class: "botao primario largo", onclick: salvar }, t("Salvar spec"));
  const desenhar = () => {
    const botao = (modo: typeof modoSpec, rotulo: string) => h("button", { class: modoSpec === modo ? "escolhido" : "", onclick: () => ((modoSpec = modo), desenhar()) }, rotulo);
    alternador.replaceChildren(botao("ver", t("Ver")), botao("editar", t("Editar")));
    // Voltar para Ver mostra o que você escreveu, mesmo antes de salvar.
    if (modoSpec === "ver") conteudo.replaceChildren(renderizarMarkdown(editor.texto()));
    else conteudo.replaceChildren(editor.alternador, editor.corpo);
    rodape.hidden = modoSpec === "ver" && editor.texto() === v.spec_md;
  };
  desenhar();
  return h("section", { class: "cartao" }, h("div", { class: "cartao-topo" }, h("span", { class: "rotulo" }, t("Spec")), alternador), conteudo, rodape);
}

function cartaoAprovar(v: VisaoTask): HTMLElement {
  const aprovar = (e: Event) => acoes.aprovarPlano((e.target as HTMLInputElement).checked);
  return h("label", { class: "cartao marcar" }, h("input", { type: "checkbox", checked: v.task.plano_aprovado, style: "width:22px;height:22px", onchange: aprovar }), t("Li o plano e aprovo"));
}

/** O que o Desenvolvedor disse que fez. */
function cartaoRelato(v: VisaoTask): HTMLElement | null {
  const r = v.task.implementacao;
  if (!r) return null;
  return h(
    "section",
    { class: "cartao" },
    h("span", { class: "rotulo" }, tituloDoRelato(r)),
    h("p", null, r.resumo),
    r.arquivos_alterados.length ? h("p", { class: "pequeno-texto mono" }, r.arquivos_alterados.join(" · ")) : null,
    r.pendencias.length ? h("ul", null, r.pendencias.map((p) => h("li", null, p))) : null,
    pedir("atualizar", t("Reler o código da branch"), "fantasma"),
  );
}

/** O mesmo cartão do PC. Em Revisar e no QA, só quando o gate pede os testes de novo. */
function testesDoProjeto(v: VisaoTask): HTMLElement {
  return cartaoVerificacao(v, {
    rodar: acoes.rodarVerificacao,
    corrigir: () => acoes.executar("corrigir_verificacao"),
    semComando: t("Sem comando de teste (configure no PC)."),
    ocupado: estado.acompanhando,
  });
}

// --- Revisão ------------------------------------------------------------------------------

function cartaoRevisao(v: VisaoTask): HTMLElement {
  const r = v.task.revisoes.at(-1);
  if (!r) return h("p", { class: "vazio" }, t("Ainda sem revisão."));
  const aceitos = r.achados.filter((a) => a.decisao === "aceito").length;
  return h(
    "section",
    { class: "cartao" },
    h("div", { class: "cartao-topo" }, h("span", { class: "rotulo" }, t("Rodada {rodada}", { rodada: r.rodada })), h("span", { class: "selo" }, t("nota {v}", { v: numero(r.nota, 1) }))),
    r.resumo ? h("p", null, r.resumo) : null,
    r.achados.length ? r.achados.map(cartaoAchado) : h("p", { class: "suave-texto" }, t("Nenhum achado. ✓")),
    aceitarTodos(r.achados, acoes.decidirAchado, { class: "botao fantasma" }),
    aceitos ? pedir("corrigir_revisao", t("Corrigir {aceitos} aceito(s)", { aceitos })) : null,
  );
}

function cartaoAchado(a: Achado): HTMLElement {
  return h(
    "article",
    { class: classeDoAchado(a) },
    h("div", { class: "linha-topo" }, seloDaSeveridade(a), h("span", { class: "pequeno-texto mono" }, a.linha ? `${a.arquivo}:${a.linha}` : a.arquivo), seloDaDecisao(a)),
    h("strong", null, a.problema),
    h("p", { class: "pequeno-texto" }, a.cenario),
    h("p", { class: "pequeno-texto" }, t("Sugestão: {sugestao}", { sugestao: a.sugestao })),
    a.decisao === "aceito" ? dica(a.id, a.orientacao) : null,
    botoesDoAchado(a, acoes.decidirAchado),
  );
}

// --- QA e conclusão ---------------------------------------------------------------------------

/** A mesma tabela do PC: aqui, cada critério vira um bloco. */
function cartaoQa(v: VisaoTask): HTMLElement {
  const r = v.task.qa.at(-1);
  const falta = oQueFalta(v, r);
  const { falhas, faltam } = falta;
  const criterios = {
    marcar: acoes.marcarCriterio,
    ajustar: acoes.ajustarCriterio,
    rodar: acoes.rodarScriptsQa,
    dica,
  };
  return h(
    "section",
    { class: "cartao" },
    h("div", { class: "cartao-topo" }, h("span", { class: "rotulo" }, r ? t("Critérios de aceite · rodada {rodada}", { rodada: r.rodada }) : t("Critérios de aceite")), placar(linhasDoQa(v, r))),
    tabelaCriterios(v, r, criterios, estado.acompanhando),
    r?.resultados.some((x) => x.script) ? h("button", { class: "botao secundario largo", disabled: estado.acompanhando, onclick: () => acoes.rodarScriptsQa() }, t("Rodar os scripts de novo")) : null,
    falhas ? pedir("corrigir_qa", t("Corrigir {falhas} critério(s)", { falhas })) : null,
    falhas + faltam ? pedir("retestar_qa", rotuloRetestar(falta), "secundario") : null,
    botaoReject(),
  );
}

/** O QA do time devolveu a entrega: o mesmo diálogo do PC. */
const botaoReject = () => h("button", { class: "botao fantasma largo", disabled: estado.acompanhando, onclick: acoes.registrarReject }, t("O QA rejeitou…"));

function cartaoConcluida(v: VisaoTask): HTMLElement {
  const qa = v.task.qa.at(-1);
  const noQa = qa ? t("{passaram}/{length} critérios no QA · ", { passaram: qa.resultados.filter(passou).length, length: qa.resultados.length }) : "";
  return h(
    "section",
    { class: "cartao" },
    h("h2", null, t("Pronta para o seu commit.")),
    h("p", { class: "suave-texto" }, t("{v}{custo} · {length} execução(ões)", { v: noQa, custo: custoDaTask(v.custo_usd, custoIncompleto(v.task)), length: v.task.execucoes.length })),
    h("p", { class: "pequeno-texto" }, t("Para gravar na memória: peça sugestões ao Arquivista abaixo e grave a proposta.")),
    botaoReject(),
  );
}
