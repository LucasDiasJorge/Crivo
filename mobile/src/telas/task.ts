/**
 * Tela da task no celular: tudo o que o app do PC faz numa task, em uma coluna.
 *
 * Em cima, as etapas e o gate; no meio, o que a etapa atual pede (etapas.ts);
 * embaixo, chamar o agente e voltar/avançar. O que cada botão faz está em ../acoes.ts.
 */

import { cartaoAnexosDaTask } from "../../../src/componentes/anexos-task.js";
import { barraEtapas } from "../../../src/componentes/etapas.js";
import { cartaoGate } from "../../../src/componentes/gate.js";
import { faixaPendencias } from "../../../src/componentes/pendencias.js";
import { progressoDaBranch } from "../../../src/componentes/progresso-da-branch.js";
import { cartaoPerguntas } from "../../../src/componentes/perguntas.js";
import { cartaoRaciocinio } from "../../../src/componentes/raciocinio.js";
import { situacaoDaTask } from "../../../src/componentes/situacao-task.js";
import { tagsDaTask } from "../../../src/componentes/tags.js";
import { custoDaTask, h } from "../../../src/dom.js";
import { t } from "../../../src/i18n.js";
import { renderizarMarkdown } from "../../../src/markdown.js";
import { custoIncompleto, ETAPAS, indiceEtapa } from "../../../src/nomes.js";
import type { Acao, Pergunta, VisaoTask } from "../../../src/tipos.js";
import { acoes, TITULOS } from "../acoes.js";
import { pc } from "../api.js";
import { estado } from "../estado.js";
import { painelDaEtapa } from "./etapas.js";

/** O nome de quem perguntou (o celular não carrega a equipe). */
const NOME_DO_AGENTE: Partial<Record<Pergunta["papel"], string>> = {
  entrevistador: t("Entrevistador"),
  especificador: t("Especificador"),
  planejador: t("Planejador"),
  conferente: t("Conferente"),
  desenvolvedor: t("Desenvolvedor"),
  revisor: t("Revisor"),
  qa: t("QA"),
};

export function telaTask(): HTMLElement {
  const v = estado.visao;
  if (!v) return h("div");
  const ocupado = estado.acompanhando;
  return h(
    "div",
    { class: "coluna" },
    // Os mesmos componentes do PC: barra de etapas, faixa de pendências e gate.
    barraEtapas(v.task),
    h("p", { class: "pequeno-texto" }, `${v.task.id} · ${custoDaTask(v.custo_usd, custoIncompleto(v.task))}${v.task.origem ? ` · ${v.task.origem.chave}` : ""}`),
    tagsDaTask(v.task.tags, estado.projeto?.tasks ?? [], acoes.definirTags),
    situacaoDaTask(
      v,
      {
        liberarTeto: acoes.liberarTeto,
        continuar: acoes.executar,
        esquecer: acoes.esquecerInterrompida,
        desfazerReinicio: acoes.desfazerReinicio,
        atualizar: () => acoes.executar("atualizar"),
        abrir: (id) => acoes.mudar((pasta) => pc.abrirTask(pasta, id)),
      },
      ocupado,
    ),
    faixaPendencias(v, { intervir: acoes.intervir, novaPendencia: acoes.novaPendencia, resolver: acoes.resolverPendencia, tirarNota: acoes.desativarNota }, ocupado),
    cartaoAnexosDaTask(v, { carregar: acoes.carregarAnexos }),
    cartaoPerguntas(v, { responder: acoes.responderPerguntas, nomeDoAgente: (papel) => NOME_DO_AGENTE[papel] ?? papel }, ocupado),
    cartaoGate(v.gate, acoes.adiarChecagem),
    cartaoRaciocinio(v.task),
    cartaoProposta(v),
    painelDaEtapa(v),
    cartaoAgente(v),
    rodape(v),
    h("button", { class: "botao fantasma largo", disabled: ocupado, onclick: acoes.reiniciar }, t("Reiniciar…")),
  );
}

function cartaoProposta(v: VisaoTask): HTMLElement | null {
  const p = v.task.proposta;
  if (!p) return null;
  const descartar = h("button", { class: "botao secundario", onclick: acoes.descartarProposta }, t("Descartar"));
  if (p.tipo === "memoria") {
    return h(
      "section",
      { class: "cartao destaque" },
      h("span", { class: "rotulo" }, t("Memória proposta pelo Arquivista")),
      p.itens.length
        ? p.itens.map((item) => h("div", null, h("strong", null, `${item.tipo === "decisao" ? t("Decisão") : t("Aprendizado")}: ${item.titulo}`), h("p", { class: "suave-texto" }, item.texto)))
        : h("p", { class: "vazio" }, t("Nada que valha registrar.")),
      h("div", { class: "botoes" }, p.itens.length ? h("button", { class: "botao primario", onclick: () => acoes.gravarMemoria(p.itens) }, t("Gravar todos")) : null, descartar),
    );
  }
  if (p.tipo === "progresso") return progressoDaBranch(p, { aplicar: acoes.aplicarProposta, descartar: acoes.descartarProposta }, estado.acompanhando);
  return h(
    "section",
    { class: "cartao destaque" },
    h("span", { class: "rotulo" }, p.tipo === "spec" ? t("Proposta do Especificador") : t("Plano proposto")),
    p.tipo === "spec" && p.mudancas.length ? h("ul", null, p.mudancas.map((m) => h("li", null, m))) : null,
    h("details", null, h("summary", null, t("Ver o texto proposto")), renderizarMarkdown(p.texto)),
    h("div", { class: "botoes" }, h("button", { class: "botao primario", onclick: acoes.aplicarProposta }, t("Aplicar")), descartar),
  );
}

/** O botão do agente da etapa, com a instrução extra opcional. */
function cartaoAgente(v: VisaoTask): HTMLElement {
  const { etapa } = v.task;
  const instrucao = h("input", { type: "text", placeholder: t("Instrução extra (opcional)") });
  const botao = (acao: Acao, classe: string) => h("button", { class: `botao ${classe} largo`, disabled: estado.acompanhando, onclick: () => acoes.executar(acao, instrucao.value) }, TITULOS[acao]);
  return h(
    "section",
    { class: "cartao" },
    instrucao,
    botao(etapa === "concluida" ? "memoria" : etapa, "primario"),
    // Antes da spec, o Entrevistador pergunta o que falta decidir.
    etapa === "especificar" ? botao("perguntar", "secundario") : null,
    etapa === "concluida" ? null : h("button", { class: "botao fantasma largo", disabled: estado.acompanhando, onclick: acoes.seguirSozinho }, t("Seguir sozinho…")),
  );
}

function rodape(v: VisaoTask): HTMLElement {
  const atual = indiceEtapa(v.task.etapa);
  return h(
    "div",
    { class: "rodape-movel" },
    atual > 0 ? h("button", { class: "botao secundario", disabled: estado.acompanhando, onclick: acoes.voltar }, t("Voltar")) : null,
    atual < ETAPAS.length - 1
      ? h("button", { class: `botao ${v.gate.passou ? "primario" : "secundario"}`, disabled: estado.acompanhando, onclick: acoes.avancar }, v.gate.passou ? t("Avançar") : t("Avançar…"))
      : null,
  );
}
