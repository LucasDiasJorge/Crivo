/**
 * Etapa 5 · QA: o QA escreve um script de teste para cada critério de aceite, e o
 * app roda (scripts_qa.rs). A tabela é a prova da entrega (copiável em Markdown
 * para o PR). Depois de uma correção, "Rodar os scripts de novo" não usa IA.
 *
 * Num critério reprovado, um clique: Corrigir (com a sua dica, vai para o
 * Desenvolvedor) · Conferi à mão (com a sua prova) · Adiar (pendência, não
 * trava). Depois, "Testar de novo só esses" refaz só o que faltava.
 *
 * O QA do time devolveu o que aqui passou? "O QA rejeitou…" (componentes/reject.ts)
 * derruba o critério, e a correção segue o mesmo caminho.
 */

import { abrirArquivo, adiarChecagem, ajustarCriterio, copiarEvidencias, executarAcao, registrarReject, rodarScriptsQa } from "../acoes.js";
import { campoDica } from "../componentes/dica.js";
import { cartaoAmbienteTask } from "../componentes/ambiente-task.js";
import { cartaoSpecLeitura } from "../componentes/editor.js";
import { cartaoAgente } from "../componentes/agente.js";
import { cartaoGate } from "../componentes/gate.js";
import { rejectsDoCriterio } from "../componentes/reject.js";
import { linhaVoltarAtras } from "../componentes/voltar-atras.js";
import { lugarDaVerificacao } from "./implementar.js";
import { dataCurta, h } from "../dom.js";
import { estado } from "../estado.js";
import type { ResultadoCriterio, RodadaQa, StatusCriterio, Task, VisaoTask } from "../tipos.js";
import { t, traduzir } from "../i18n.js";

/** Ainda precisa de correção? (Reprovado e sem ajuste seu.) Igual ao Rust. */
export function precisaCorrecao(r: ResultadoCriterio): boolean {
  return r.status !== "passou" && r.ajuste === "nenhum";
}

/** O QA tem scripts e o código mudou depois dele: basta rodar os scripts. */
function scriptsVelhos(v: VisaoTask): boolean {
  return v.gate.qa_velho && Boolean(v.task.qa[v.task.qa.length - 1]?.resultados.some((r) => r.script));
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
      h(
        "div",
        { class: "coluna" },
        lugarDaVerificacao(v),
        cartaoAgente({
          papel: "qa",
          acao: "qa",
          rotulo: ultima ? t("Testar de novo (rodada {v})", { v: rodadas.length + 1 }) : t("Testar os critérios"),
          descricao: t("Escreve um script de teste para cada critério, sem alterar o projeto. O app roda cada um duas vezes, e quem decide é o resultado do script. O que não der para provar volta como \"não testado\"."),
          principal: (!ultima || (falhas === 0 && !scriptsVelhos(v))) && !v.gate.falta_verificar,
        }),
      ),
      h("div", { class: "coluna" }, cartaoGate(v.gate, adiarChecagem), linhaVoltarAtras(v), cartaoAmbienteTask(v)),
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
  const comScript = rodada.resultados.some((r) => r.script);
  const velhos = scriptsVelhos(v);
  // Com os testes do projeto faltando ou falhando, o próximo passo é a verificação.
  const passo = (sim: boolean) => (sim && !v.gate.falta_verificar ? "primario" : "secundario");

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
    h("p", { class: "suave-texto", id: "aviso-evidencias", hidden: !(comAcoes && ehUltima && velhos) }, t("O código mudou depois desta rodada. Rode os scripts de novo para conferir a correção, sem gastar tokens.")),
    tabela(v.task, rodada, comAcoes && ehUltima && !ocupado, ehUltima),
    comAcoes
      ? h(
          "div",
          { class: "botoes", id: "botoes-evidencias" },
          ehUltima && comScript
            ? h(
                "button",
                { class: `botao ${passo(velhos)}`, disabled: ocupado, onclick: rodarScriptsQa, title: t("Os mesmos scripts, sem IA e sem custo") },
                t("Rodar os scripts de novo"),
              )
            : null,
          h("button", { class: "botao secundario", onclick: copiarEvidencias }, t("Copiar tabela (Markdown)")),
          ehUltima && falhas > 0
            ? h(
                "button",
                { class: `botao ${passo(!velhos)}`, disabled: ocupado, onclick: () => executarAcao("corrigir_qa") },
                t("Corrigir {falhas} critério{v} com o Desenvolvedor", { falhas, v: falhas === 1 ? "" : "s" }),
              )
            : null,
          ehUltima && falhas > 0
            ? h(
                "button",
                { class: "botao secundario", disabled: ocupado, onclick: () => executarAcao("retestar_qa"), title: t("O QA olha só estes. Os que passaram rodam de novo pelo script, ou ficam com a prova da rodada anterior") },
                falhas === 1 ? t("Testar de novo só esse") : t("Testar de novo só esses {falhas}", { falhas }),
              )
            : null,
          v.task.etapa === "qa" && ehUltima ? botaoReject(v) : null,
        )
      : null,
  );
}

/** No QA, fica junto da tabela; na Concluída, no alto: é depois da entrega que o reject chega. */
export function botaoReject(v: VisaoTask): HTMLElement | null {
  if (!v.task.rejects) return null; // outro PC, com um Crivo de antes dos rejects
  return h("button", { class: "botao fantasma", disabled: estado.executando !== null, onclick: registrarReject, title: t("O QA do time testou a entrega e devolveu: registre o que voltou e corrija por aqui") }, t("O QA rejeitou…"));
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
    campoDica(r.id, r.orientacao, t("Dica para a correção (opcional)")),
    h(
      "div",
      { class: "botoes" },
      h("button", { class: "botao fantasma pequeno", onclick: () => ajustarCriterio(r.id, "conferido_a_mao") }, t("Conferi à mão…")),
      h("button", { class: "botao fantasma pequeno", onclick: () => ajustarCriterio(r.id, "adiado") }, t("Adiar…")),
    ),
  );
}

/** O script do critério: na última rodada, abre o arquivo (as anteriores podem ter tido outro). */
function linhaScript(taskId: string, r: ResultadoCriterio, abre: boolean): HTMLElement | null {
  if (!r.script) return null;
  return h(
    "div",
    { class: "pequeno-texto" },
    abre
      ? h("a", { href: "#", class: "mono", title: t("Abrir o script"), onclick: (e: Event) => (e.preventDefault(), abrirArquivo(`.memoria/tasks/${taskId}/testes/${r.script}`)) }, r.script)
      : h("span", { class: "mono" }, r.script),
    r.status === "nao_testado" ? null : ` · ${t("2 execuções iguais")}`,
  );
}

function tabela(task: Task, rodada: RodadaQa, comAjustes = false, ehUltima = false): HTMLElement {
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
            h("td", null, h("strong", null, r.id), h("div", { class: "pequeno-texto" }, r.criterio), rejectsDoCriterio(task, rodada, r)),
            h("td", null, celulaStatus(r)),
            h("td", null, h("span", { class: r.script ? "" : "mono" }, traduzir(r.como)), linhaScript(task.id, r, ehUltima)),
            h(
              "td",
              null,
              h("span", { class: "mono evidencia" }, r.evidencia),
              r.observacao ? h("div", { class: "pequeno-texto" }, traduzir(r.observacao)) : null,
              r.ajuste !== "nenhum" ? h("div", { class: "pequeno-texto" }, t("Você: {nota_ajuste}", { nota_ajuste: r.nota_ajuste })) : null,
            ),
            comAjustes ? h("td", { style: "min-width:220px" }, acoesCriterio(r)) : null,
          ),
        ),
      ),
    ),
  );
}
