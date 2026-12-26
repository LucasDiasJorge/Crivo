/**
 * Etapa 4 · Revisar: code review do diff contra a spec, o CLAUDE.md e as
 * decisões da .memoria. Para cada achado, um clique:
 *   Aceitar (vai para o Desenvolvedor, com a sua dica) · Já corrigi (você
 *   mesmo) · Não procede (com motivo) · Adiar (vira pendência, não trava).
 * Depois de corrigir, uma nova rodada confirma.
 */

import { abrirArquivo, abrirTask, adiarChecagem, decidirAchado, executarAcao, orientar } from "../acoes.js";
import { cartaoSpecLeitura } from "../componentes/editor.js";
import { cartaoAgente } from "../componentes/agente.js";
import { cartaoErroRepetido } from "../componentes/erros-repetidos.js";
import { cartaoGate } from "../componentes/gate.js";
import { dataCurta, h } from "../dom.js";
import { estado } from "../estado.js";
import type { Achado, Revisao, Severidade, VisaoTask } from "../tipos.js";
import { NOME_SEVERIDADE } from "../tipos.js";
import { cartaoMudancas, lugarDaVerificacao } from "./implementar.js";
import { numero, t } from "../i18n.js";

const ORDEM: Severidade[] = ["bloqueia", "importante", "sugestao"];

export function desenharRevisar(v: VisaoTask): HTMLElement {
  const revisoes = v.task.revisoes;
  const ultima = revisoes[revisoes.length - 1];
  const aceitos = ultima?.achados.filter((a) => a.decisao === "aceito").length ?? 0;
  const anteriores = revisoes.slice(0, -1).reverse();

  return h(
    "div",
    { class: "grade-task" },
    h(
      "div",
      { class: "coluna" },
      cartaoSpecLeitura(v),
      lugarDaVerificacao(v),
      cartaoAgente({
        papel: "revisor",
        acao: "revisar",
        rotulo: ultima ? t("Revisar de novo (rodada {v})", { v: revisoes.length + 1 }) : t("Revisar"),
        descricao: t("Lê o diff (montado pelo app) e aponta só o que tem cenário de falha: critério não atendido, bug, regra do CLAUDE.md ou decisão violada."),
        principal: (!ultima || aceitos === 0) && !v.gate.falta_verificar,
      }),
      ultima ? cartaoRevisao(ultima, aceitos) : null,
      (v.erros_repetidos ?? []).map((e) => cartaoErroRepetido(e, { depois: () => abrirTask(v.task.id) })),
      anteriores.length
        ? h(
            "details",
            null,
            h("summary", null, t("Rodadas anteriores ({length})", { length: anteriores.length })),
            h("div", { class: "coluna", style: "margin-top:12px" }, anteriores.map((r) => cartaoRevisao(r, 0, true))),
          )
        : null,
    ),
    h("aside", { class: "coluna coluna-lateral" }, cartaoGate(v.gate, adiarChecagem), cartaoMudancas(v)),
  );
}

function cartaoRevisao(r: Revisao, aceitos: number, antiga = false): HTMLElement {
  const ocupado = estado.executando !== null;
  const ordenados = [...r.achados].sort((a, b) => ORDEM.indexOf(a.severidade) - ORDEM.indexOf(b.severidade));

  return h(
    "section",
    { class: "cartao" },
    h(
      "div",
      { class: "cartao-topo" },
      h("span", { class: "rotulo" }, t("Rodada {rodada} · {v}", { rodada: r.rodada, v: dataCurta(r.em) })),
      h("span", { class: `selo ${r.nota >= (estado.projeto?.config.nota_minima ?? 7) ? "ok" : "erro"}` }, t("nota {v}", { v: numero(r.nota, 1) })),
    ),
    r.resumo ? h("p", null, r.resumo) : null,
    ordenados.length
      ? h("div", { class: "coluna" }, ordenados.map((a) => cartaoAchado(a, antiga)))
      : h("p", { class: "suave-texto" }, t("Nenhum achado. ✓")),
    !antiga && ordenados.filter((a) => a.decisao === "pendente").length > 1
      ? h(
          "button",
          {
            class: "botao fantasma pequeno",
            style: "align-self:flex-start",
            disabled: ocupado,
            onclick: async () => {
              for (const a of ordenados.filter((x) => x.decisao === "pendente")) await decidirAchado(a.id, "aceito");
            },
          },
          t("Aceitar os {length} sem decisão", { length: ordenados.filter((a) => a.decisao === "pendente").length }),
        )
      : null,
    !antiga && aceitos > 0
      ? h(
          "div",
          { class: "botoes" },
          h(
            "button",
            { class: "botao primario", disabled: ocupado, onclick: () => executarAcao("corrigir_revisao") },
            t("Corrigir {aceitos} aceito{v} com o Desenvolvedor", { aceitos, v: aceitos === 1 ? "" : "s" }),
          ),
        )
      : null,
  );
}

function cartaoAchado(a: Achado, antiga: boolean): HTMLElement {
  const ocupado = estado.executando !== null;
  const onde = a.linha ? `${a.arquivo}:${a.linha}` : a.arquivo;
  const ROTULO: Record<string, string> = {
    aceito: t("aceito · vai para correção"),
    corrigido: t("corrigido à mão"),
    descartado: t("não procede: {motivo_descarte}", { motivo_descarte: a.motivo_descarte }),
    adiado: t("adiado (pendência): {motivo_descarte}", { motivo_descarte: a.motivo_descarte }),
  };
  const decisao = a.decisao === "pendente" ? null : h("span", { class: `selo ${a.decisao === "aceito" ? "destaque" : a.decisao === "corrigido" ? "ok" : ""}` }, ROTULO[a.decisao]);

  const botao = (rotulo: string, d: Achado["decisao"], classe = "fantasma") =>
    h("button", { class: `botao ${classe} pequeno`, disabled: ocupado, onclick: () => decidirAchado(a.id, d) }, rotulo);
  const botoes = antiga
    ? null
    : a.decisao === "pendente"
      ? h(
          "div",
          { class: "botoes" },
          botao(t("Aceitar"), "aceito", "secundario"),
          botao(t("Já corrigi"), "corrigido"),
          botao(t("Não procede…"), "descartado"),
          botao(t("Adiar…"), "adiado"),
        )
      : h("div", { class: "botoes" }, a.decisao === "aceito" ? botao(t("Já corrigi"), "corrigido") : null, botao(t("Desfazer"), "pendente"));
  // Aceito: a sua dica vai junto para o Desenvolvedor (salva ao sair do campo).
  const dica =
    !antiga && a.decisao === "aceito"
      ? h("input", {
          type: "text",
          class: "campo-dica",
          value: a.orientacao,
          placeholder: t("Dica para a correção (opcional): ex. \"use o validador que já existe em util/\""),
          onchange: (e: Event) => orientar(a.id, (e.target as HTMLInputElement).value),
        })
      : null;

  return h(
    "article",
    { class: `achado ${a.severidade} ${["descartado", "corrigido", "adiado"].includes(a.decisao) ? "descartado" : ""}` },
    h(
      "div",
      { class: "linha-topo" },
      h("span", { class: `selo ${a.severidade === "bloqueia" ? "erro" : a.severidade === "importante" ? "aviso" : ""}` }, NOME_SEVERIDADE[a.severidade]),
      h("span", { class: "pequeno-texto mono" }, a.id),
      h(
        "a",
        { href: "#", class: "mono pequeno-texto", onclick: (e: Event) => (e.preventDefault(), abrirArquivo(a.arquivo)) },
        onde,
      ),
      a.regra ? h("span", { class: "selo" }, a.regra) : null,
      decisao,
    ),
    h("strong", null, a.problema),
    h("dl", null, h("dt", null, t("Cenário")), h("dd", null, a.cenario), h("dt", null, t("Sugestão")), h("dd", null, a.sugestao)),
    dica,
    botoes,
  );
}
