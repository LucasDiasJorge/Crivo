/**
 * Etapa 5 · QA: o QA testa cada critério de aceite e devolve a evidência. A
 * tabela é a prova da entrega (copiável em Markdown para o PR).
 *
 * Num critério reprovado, um clique: Corrigir (com a sua dica, vai para o
 * Desenvolvedor) · Conferi à mão (com a sua prova) · Adiar (pendência, não
 * trava). Depois, "Testar de novo só esses" refaz só o que faltava.
 */

import { adiarChecagem, ajustarCriterio, copiarEvidencias, executarAcao, orientar } from "../acoes.js";
import { cartaoAmbienteTask } from "../componentes/ambiente-task.js";
import { cartaoSpecLeitura } from "../componentes/editor.js";
import { cartaoFuncionario } from "../componentes/funcionario.js";
import { cartaoGate } from "../componentes/gate.js";
import { dataCurta, h } from "../dom.js";
import { estado } from "../estado.js";
import type { ResultadoCriterio, RodadaQa, StatusCriterio, VisaoTask } from "../tipos.js";
import { t } from "../i18n.js";

/** Ainda precisa de correção? (Reprovado e sem ajuste seu.) Igual ao Rust. */
export function precisaCorrecao(r: ResultadoCriterio): boolean {
  return r.status !== "passou" && r.ajuste === "nenhum";
}

const STATUS: Record<StatusCriterio, { texto: string; classe: string }> = {
  passou: { texto: t("passou"), classe: "ok" },
  falhou: { texto: t("falhou"), classe: "erro" },
  nao_testado: { texto: t("não testado"), classe: "aviso" },
};

/** Qual rodada está à mostra (por task). Começa na última. */
const rodadaEscolhida = new Map<string, number>();

export function desenharQa(v: VisaoTask): HTMLElement {
  const rodadas = v.task.qa;
  const ultima = rodadas[rodadas.length - 1];
  const falhas = ultima?.resultados.filter(precisaCorrecao).length ?? 0;

  // A tabela precisa de largura: o gate fica ao lado do cartão do QA, e a tabela embaixo.
  return h(
    "div",
    { class: "coluna" },
    h(
      "div",
      { class: "grade-task" },
      cartaoFuncionario({
        papel: "qa",
        acao: "qa",
        rotulo: ultima ? t("Testar de novo (rodada {v})", { v: rodadas.length + 1 }) : t("Testar os critérios"),
        descricao: t("Prova cada critério com teste automatizado ou comando, sem alterar arquivos. O que não conseguir provar volta como \"não testado\"."),
        principal: !ultima || falhas === 0,
      }),
      h("div", { class: "coluna" }, cartaoGate(v.gate, adiarChecagem), cartaoAmbienteTask(v)),
    ),
    rodadas.length ? tabelaEvidencias(v, falhas) : null,
    cartaoSpecLeitura(v),
  );
}

/** A tabela de evidências com a escolha da rodada. Usada também na Concluída. */
export function tabelaEvidencias(v: VisaoTask, falhas = 0, comAcoes = true): HTMLElement {
  const rodadas = v.task.qa;
  const numero = rodadaEscolhida.get(v.task.id) ?? rodadas.length;
  const rodada = rodadas.find((r) => r.rodada === numero) ?? rodadas[rodadas.length - 1];
  const ocupado = estado.executando !== null;
  const ehUltima = rodada.rodada === rodadas.length;

  const seletor =
    rodadas.length > 1
      ? h(
          "select",
          {
            onchange: (e: Event) => {
              rodadaEscolhida.set(v.task.id, Number((e.target as HTMLSelectElement).value));
              // Redesenha só esta tabela.
              (e.target as HTMLElement).closest(".cartao")?.replaceWith(tabelaEvidencias(v, falhas, comAcoes));
            },
          },
          rodadas.map((r) => h("option", { value: String(r.rodada), selected: r.rodada === rodada.rodada }, t("Rodada {rodada}", { rodada: r.rodada }))),
        )
      : null;

  return h(
    "section",
    { class: "cartao" },
    h(
      "div",
      { class: "cartao-topo" },
      h("span", { class: "rotulo" }, t("Evidências dos testes · rodada {rodada} · {v}", { rodada: rodada.rodada, v: dataCurta(rodada.em) })),
      seletor,
    ),
    tabela(rodada, comAcoes && ehUltima && !ocupado),
    comAcoes
      ? h(
          "div",
          { class: "botoes" },
          h("button", { class: "botao secundario", onclick: copiarEvidencias }, t("Copiar tabela (Markdown)")),
          ehUltima && falhas > 0
            ? h(
                "button",
                { class: "botao primario", disabled: ocupado, onclick: () => executarAcao("corrigir_qa") },
                t("Corrigir {falhas} critério{v} com o Desenvolvedor", { falhas, v: falhas === 1 ? "" : "s" }),
              )
            : null,
          ehUltima && falhas > 0
            ? h(
                "button",
                { class: "botao secundario", disabled: ocupado, onclick: () => executarAcao("retestar_qa"), title: t("Os que passaram continuam com a prova da rodada anterior") },
                falhas === 1 ? t("Testar de novo só esse") : t("Testar de novo só esses {falhas}", { falhas }),
              )
            : null,
        )
      : null,
  );
}

/** O status, com o seu ajuste por cima quando houver. */
function celulaStatus(r: ResultadoCriterio): HTMLElement {
  if (r.ajuste === "conferido_a_mao") return h("span", { class: "selo ok" }, t("conferido à mão"));
  if (r.ajuste === "adiado") return h("span", { class: "selo" }, t("adiado (pendência)"));
  return h("span", { class: `selo ${STATUS[r.status].classe}` }, STATUS[r.status].texto);
}

/** Ações de um critério reprovado (só na última rodada). */
function acoesCriterio(r: ResultadoCriterio): HTMLElement | null {
  if (r.status === "passou") return null;
  if (r.ajuste !== "nenhum") {
    return h("div", { class: "botoes" }, h("button", { class: "botao fantasma pequeno", onclick: () => ajustarCriterio(r.id, "nenhum") }, t("Desfazer")));
  }
  return h(
    "div",
    { class: "coluna", style: "gap:6px" },
    h("input", {
      type: "text",
      class: "campo-dica",
      value: r.orientacao,
      placeholder: t("Dica para a correção (opcional)"),
      onchange: (e: Event) => orientar(r.id, (e.target as HTMLInputElement).value),
    }),
    h(
      "div",
      { class: "botoes" },
      h("button", { class: "botao fantasma pequeno", onclick: () => ajustarCriterio(r.id, "conferido_a_mao") }, t("Conferi à mão…")),
      h("button", { class: "botao fantasma pequeno", onclick: () => ajustarCriterio(r.id, "adiado") }, t("Adiar…")),
    ),
  );
}

function tabela(rodada: RodadaQa, comAjustes = false): HTMLElement {
  return h(
    "div",
    { class: "tabela-envoltorio" },
    h(
      "table",
      { class: "tabela" },
      h(
        "thead",
        null,
        h("tr", null, h("th", null, t("Critério")), h("th", null, t("Status")), h("th", null, t("Como foi testado")), h("th", null, t("Evidência")), comAjustes ? h("th", null, t("Ajustar")) : null),
      ),
      h(
        "tbody",
        null,
        rodada.resultados.map((r) =>
          h(
            "tr",
            null,
            h("td", null, h("strong", null, r.id), h("div", { class: "pequeno-texto" }, r.criterio)),
            h("td", null, celulaStatus(r)),
            h("td", { class: "mono" }, r.como),
            h(
              "td",
              null,
              h("span", { class: "mono" }, r.evidencia),
              r.observacao ? h("div", { class: "pequeno-texto" }, r.observacao) : null,
              r.ajuste !== "nenhum" ? h("div", { class: "pequeno-texto" }, t("Você: {nota_ajuste}", { nota_ajuste: r.nota_ajuste })) : null,
            ),
            comAjustes ? h("td", { style: "min-width:220px" }, acoesCriterio(r)) : null,
          ),
        ),
      ),
    ),
  );
}
