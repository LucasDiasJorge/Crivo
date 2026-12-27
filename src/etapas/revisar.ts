/**
 * Etapa 4 · Revisar: code review do diff contra a spec, o CLAUDE.md e as
 * decisões da .memoria. Para cada achado, um clique:
 *   Aceitar (vai para o Desenvolvedor, com a sua dica) · Já corrigi (você
 *   mesmo) · Não procede (com motivo) · Adiar (vira pendência, não trava).
 * Depois de corrigir, uma nova rodada confirma.
 */

import { abrirArquivo } from "../acoes/projeto.js";
import { abrirTask, adiarChecagem, decidirAchado, dicaPara, executar } from "../acoes/task.js";
import { aceitarTodos, botoesDoAchado, classeDoAchado, seloDaDecisao, seloDaSeveridade } from "../componentes/achado.js";
import { campoDica } from "../componentes/dica.js";
import { cartaoSpecLeitura } from "../componentes/editor.js";
import { cartaoAgente } from "../componentes/agente.js";
import { cartaoErroRepetido } from "../componentes/erros-repetidos.js";
import { cartaoGate } from "../componentes/gate.js";
import { cartaoMudancas } from "../componentes/mudancas.js";
import { dataCurta, h } from "../dom.js";
import { estado } from "../estado.js";
import type { Achado, Revisao, Severidade, VisaoTask } from "../tipos.js";
import { lugarDaVerificacao } from "./implementar.js";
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
      v.erros_repetidos.map((e) => cartaoErroRepetido(e, { depois: () => abrirTask(v.task.id) })),
      cartaoMudancas(v),
      anteriores.length
        ? h(
            "details",
            null,
            h("summary", null, t("Rodadas anteriores ({length})", { length: anteriores.length })),
            h("div", { class: "coluna", style: "margin-top:12px" }, anteriores.map((r) => cartaoRevisao(r, 0, true))),
          )
        : null,
    ),
    h("aside", { class: "coluna coluna-lateral" }, cartaoGate(v.gate, adiarChecagem)),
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
    antiga ? null : aceitarTodos(ordenados, decidirAchado, { class: "botao fantasma pequeno", style: "align-self:flex-start", disabled: ocupado }),
    !antiga && aceitos > 0
      ? h(
          "div",
          { class: "botoes" },
          h(
            "button",
            { class: "botao primario", disabled: ocupado, onclick: () => executar("corrigir_revisao") },
            t("Corrigir {aceitos} aceito{v} com o Desenvolvedor", { aceitos, v: aceitos === 1 ? "" : "s" }),
          ),
        )
      : null,
  );
}

function cartaoAchado(a: Achado, antiga: boolean): HTMLElement {
  return h(
    "article",
    { class: classeDoAchado(a) },
    h(
      "div",
      { class: "linha-topo" },
      seloDaSeveridade(a),
      h("span", { class: "pequeno-texto mono" }, a.id),
      h("a", { href: "#", class: "mono pequeno-texto", onclick: (e: Event) => (e.preventDefault(), abrirArquivo(a.arquivo)) }, a.linha ? `${a.arquivo}:${a.linha}` : a.arquivo),
      a.regra ? h("span", { class: "selo" }, a.regra) : null,
      seloDaDecisao(a),
    ),
    h("strong", null, a.problema),
    h("dl", null, h("dt", null, t("Cenário")), h("dd", null, a.cenario), h("dt", null, t("Sugestão")), h("dd", null, a.sugestao)),
    // Aceito: a sua dica vai junto para o Desenvolvedor.
    !antiga && a.decisao === "aceito"
      ? campoDica({ salva: a.orientacao, placeholder: t("Dica para a correção (opcional): ex. \"use o validador que já existe em util/\""), ...dicaPara(a.id) })
      : null,
    antiga ? null : botoesDoAchado(a, decidirAchado, estado.executando !== null),
  );
}
