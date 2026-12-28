/**
 * O que está segurando a task, logo abaixo das etapas, só quando há algo:
 * - ela gastou o que o teto deixa: "Liberar mais…";
 * - a última execução parou no meio: "Continuar" ou "Começar do zero";
 * - você a reiniciou, e ainda dá para desfazer;
 * - o código já existe na branch, e a task ainda não sabe: "Atualizar pelo código";
 * - ela é parte de uma task dividida: a que vem antes e as que vêm depois.
 *
 * Quem usa diz o que cada botão faz, para servir ao PC e ao celular.
 */

import { custo, dataCurta, h } from "../dom.js";
import type { Acao, VisaoTask } from "../tipos.js";
import { nomeEtapa } from "../nomes.js";
import { t, traduzir } from "../i18n.js";
import { nomeDaAcao } from "./historico.js";

export interface AcoesSituacao {
  liberarTeto: () => unknown;
  continuar: (acao: Acao) => unknown;
  esquecer: () => unknown;
  desfazerReinicio: () => unknown;
  atualizar: () => unknown;
  abrir: (taskId: string) => unknown;
}

/** A task já gastou o que o teto deixa? Então nenhum agente roda até você liberar. */
const noTeto = (v: VisaoTask): boolean => v.teto_usd > 0 && v.custo_usd >= v.teto_usd;

export function situacaoDaTask(v: VisaoTask, a: AcoesSituacao, ocupado: boolean): HTMLElement | null {
  const { interrompida: i, depende_de: antes, etapa } = v.task;
  const r = v.reinicio;
  const linhas = [
    r
      ? h(
          "li",
          null,
          h("span", { class: "selo" }, t("reiniciada")),
          h(
            "span",
            { class: "texto" },
            r.etapa === "especificar" ? t("Você reiniciou a task inteira em {quando}.", { quando: dataCurta(r.em) }) : t("Você reiniciou a partir de {etapa} em {quando}.", { etapa: nomeEtapa(r.etapa), quando: dataCurta(r.em) }),
            r.codigo ? ` ${t("O código também voltou.")}` : "",
          ),
          h("div", { class: "botoes" }, h("button", { class: "botao secundario pequeno", disabled: ocupado, title: t("Traz de volta o que o reinício tirou"), onclick: a.desfazerReinicio }, t("Desfazer"))),
        )
      : null,
    noTeto(v) && etapa !== "concluida"
      ? h(
          "li",
          null,
          h("span", { class: "selo aviso" }, t("teto")),
          h("span", { class: "texto" }, t("A task gastou {custo}, e o teto dela é {teto}. Os agentes esperam você liberar mais.", { custo: custo(v.custo_usd), teto: custo(v.teto_usd) })),
          h("div", { class: "botoes" }, h("button", { class: "botao secundario pequeno", disabled: ocupado, onclick: a.liberarTeto }, t("Liberar mais…"))),
        )
      : null,
    i && !ocupado
      ? h(
          "li",
          null,
          h("span", { class: "selo aviso" }, t("parou no meio")),
          h(
            "span",
            { class: "texto quebra" },
            t("{acao}, em {quando}: {motivo}.", { acao: nomeDaAcao(i.acao), quando: dataCurta(i.em), motivo: traduzir(i.motivo).replace(/\.$/, "") }),
            " ",
            h("span", { class: "pequeno-texto" }, i.arquivos.length ? t("Já tinha mudado {n} arquivo(s).", { n: i.arquivos.length }) : t("Ainda não tinha mudado arquivos.")),
          ),
          h(
            "div",
            { class: "botoes" },
            h("button", { class: "botao secundario pequeno", onclick: () => a.continuar(i.acao), title: t("O agente recebe até onde a outra foi e segue dali") }, t("Continuar")),
            h("button", { class: "botao fantasma pequeno", onclick: a.esquecer, title: t("A próxima execução não fica sabendo desta. O código continua como está.") }, t("Começar do zero")),
          ),
        )
      : null,
    v.arquivos_na_branch > 0 && v.task.proposta?.tipo !== "progresso"
      ? h(
          "li",
          { class: "linha-codigo" },
          h("span", { class: "selo" }, t("código")),
          h(
            "span",
            { class: "texto" },
            v.branch ? t("A branch {branch} já tem {n} arquivo(s) mudado(s).", { branch: v.branch, n: v.arquivos_na_branch }) : t("O projeto já tem {n} arquivo(s) mudado(s).", { n: v.arquivos_na_branch }),
            " ",
            h("span", { class: "pequeno-texto" }, t("Já desenvolveu esta task? Um pedido só monta a spec, o plano e o que falta.")),
          ),
          h("div", { class: "botoes" }, h("button", { class: "botao secundario pequeno", disabled: ocupado, onclick: a.atualizar, title: t("O Conferente lê o diff e propõe. Nada muda até você aplicar.") }, t("Atualizar pelo código"))),
        )
      : null,
    antes
      ? h(
          "li",
          null,
          h("span", { class: "selo" }, t("parte")),
          h("span", { class: "texto" }, t("Vem depois de {id}: só vai para o código quando ela terminar.", { id: antes })),
          h("div", { class: "botoes" }, h("button", { class: "botao fantasma pequeno", disabled: ocupado, onclick: () => a.abrir(antes) }, t("Abrir"))),
        )
      : null,
    v.partes_seguintes.map((s) =>
      h(
        "li",
        null,
        h("span", { class: "selo" }, t("depois")),
        h("span", { class: "texto" }, s.titulo, " ", h("span", { class: "pequeno-texto" }, nomeEtapa(s.etapa))),
        h("div", { class: "botoes" }, h("button", { class: "botao fantasma pequeno", disabled: ocupado, onclick: () => a.abrir(s.id) }, t("Abrir"))),
      ),
    ),
  ]
    .flat()
    .filter((l) => l !== null);
  return linhas.length ? h("section", { class: "faixa-pendencias", id: "situacao-task" }, h("ul", { class: "lista-pendencias" }, linhas)) : null;
}
