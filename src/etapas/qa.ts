/**
 * Etapa 5 · QA: a tabela dos critérios de aceite, com o resultado, a evidência e como
 * rodar cada um (componentes/criterios-qa.ts). O QA escreve um script de teste para cada
 * critério, e o app roda (scripts_qa.rs); você também marca, com ele ou sem ele. A tabela
 * é a prova da entrega (copiável em Markdown para o PR).
 *
 * No que não passou, um clique: Corrigir (com a sua dica, vai para o Desenvolvedor) ou
 * Adiar (pendência, não trava). Depois da correção, "Rodar os scripts de novo" não usa
 * IA, e "Testar de novo só esses" refaz só o que faltava.
 *
 * O QA do time devolveu o que aqui passou? "O QA rejeitou…" (componentes/reject.ts)
 * derruba o critério, e a correção segue o mesmo caminho.
 */

import { abrirArquivo, adiarChecagem, ajustarCriterio, copiarComando, copiarEvidencias, executarAcao, marcarCriterio, registrarReject, rodarScriptsQa } from "../acoes.js";
import { campoDica } from "../componentes/dica.js";
import { cartaoAmbienteTask } from "../componentes/ambiente-task.js";
import { type AcoesCriterios, linhasDoQa, placar, precisaCorrecao, tabelaCriterios } from "../componentes/criterios-qa.js";
import { cartaoSpecLeitura } from "../componentes/editor.js";
import { cartaoAgente } from "../componentes/agente.js";
import { cartaoGate } from "../componentes/gate.js";
import { linhaVoltarAtras } from "../componentes/voltar-atras.js";
import { lugarDaVerificacao } from "./implementar.js";
import { dataCurta, h } from "../dom.js";
import { estado } from "../estado.js";
import type { VisaoTask } from "../tipos.js";
import { t } from "../i18n.js";

/** O QA tem scripts e o código mudou depois dele: basta rodar os scripts. */
function scriptsVelhos(v: VisaoTask): boolean {
  return v.gate.qa_velho && Boolean(v.task.qa[v.task.qa.length - 1]?.resultados.some((r) => r.script));
}

/** Qual rodada está à mostra (por task). Começa na última. */
const rodadaEscolhida = new Map<string, number>();

export function desenharQa(v: VisaoTask): HTMLElement {
  const rodadas = v.task.qa;
  const ultima = rodadas[rodadas.length - 1];
  const falhas = ultima?.resultados.filter(precisaCorrecao).length ?? 0;
  // Você marcou só alguns: o QA testa os que ainda não entraram na rodada.
  const faltam = ultima ? v.criterios.filter((c) => !ultima.resultados.some((r) => r.id === c.id)).length : 0;

  // A tabela vem primeiro e na largura toda: é ela que diz o que falta provar.
  return h(
    "div",
    { class: "coluna" },
    lugarDaVerificacao(v),
    tabelaEvidencias(v, true, falhas, faltam),
    h(
      "div",
      { class: "grade-task" },
      h(
        "div",
        { class: "coluna" },
        cartaoAgente({
          papel: "qa",
          acao: "qa",
          rotulo: ultima ? t("Testar de novo (rodada {v})", { v: rodadas.length + 1 }) : t("Testar os critérios"),
          descricao: t("Escreve um script de teste para cada critério, sem alterar o projeto. O app roda cada um duas vezes, e quem decide é o resultado do script. O que não der para provar volta como \"não testado\"."),
          principal: (!ultima || (falhas === 0 && faltam === 0 && !scriptsVelhos(v))) && !v.gate.falta_verificar,
        }),
      ),
      h("div", { class: "coluna" }, cartaoGate(v.gate, adiarChecagem), linhaVoltarAtras(v), cartaoAmbienteTask(v)),
    ),
    cartaoSpecLeitura(v),
  );
}

const ACOES: AcoesCriterios = {
  marcar: (id, marca, prova) => void marcarCriterio(id, marca, prova),
  ajustar: (r, ajuste) => void ajustarCriterio(r.id, ajuste),
  rodar: (id) => void rodarScriptsQa(id),
  dica: (r) => campoDica(r.id, r.orientacao, t("Dica para a correção (opcional)")),
  copiar: (comando) => void copiarComando(comando),
  abrirScript: (arquivo) => void abrirArquivo(`.memoria/tasks/${estado.visao?.task.id}/testes/${arquivo}`),
};

/** A tabela, com a escolha da rodada. Na Concluída, só para ler. */
export function tabelaEvidencias(v: VisaoTask, comAcoes = false, falhas = 0, faltam = 0): HTMLElement {
  const rodadas = v.task.qa;
  const numero = rodadaEscolhida.get(v.task.id) ?? rodadas.length;
  const rodada = rodadas.find((r) => r.rodada === numero) ?? rodadas[rodadas.length - 1] ?? null;
  const ocupado = estado.executando !== null;
  const ehUltima = !rodada || rodada.rodada === rodadas.length;
  const comScript = Boolean(rodada?.resultados.some((r) => r.script));
  const velhos = scriptsVelhos(v);
  // Com os testes do projeto faltando ou falhando, o próximo passo é a verificação.
  const passo = (sim: boolean) => (sim && !v.gate.falta_verificar ? "primario" : "secundario");
  const retestar = falhas + faltam;

  const seletor =
    rodadas.length > 1
      ? h(
          "select",
          {
            "aria-label": t("Rodada do QA"),
            onchange: (e: Event) => {
              rodadaEscolhida.set(v.task.id, Number((e.target as HTMLSelectElement).value));
              // Redesenha só esta tabela.
              (e.target as HTMLElement).closest(".cartao")?.replaceWith(tabelaEvidencias(v, comAcoes, falhas, faltam));
            },
          },
          rodadas.map((r) => h("option", { value: String(r.rodada), selected: r.rodada === rodada?.rodada }, t("Rodada {rodada}", { rodada: r.rodada }))),
        )
      : null;

  return h(
    "section",
    { class: "cartao" },
    h(
      "div",
      { class: "cartao-topo" },
      h("span", { class: "rotulo" }, rodada ? t("Critérios de aceite · rodada {rodada} · {v}", { rodada: rodada.rodada, v: dataCurta(rodada.em) }) : t("Critérios de aceite")),
      h("span", { class: "botoes" }, placar(linhasDoQa(v, rodada)), seletor),
    ),
    rodada || !comAcoes ? null : h("p", { class: "suave-texto" }, t("Nada testado ainda. Peça ao QA para testar, ou marque você mesmo: cada marca pede a evidência.")),
    h("p", { class: "suave-texto", id: "aviso-evidencias", hidden: !(comAcoes && ehUltima && velhos) }, t("O código mudou depois desta rodada. Rode os scripts de novo para conferir a correção, sem gastar tokens.")),
    tabelaCriterios(v, rodada, comAcoes && ehUltima ? ACOES : null, ocupado),
    comAcoes
      ? h(
          "div",
          { class: "botoes", id: "botoes-evidencias" },
          ehUltima && comScript
            ? h(
                "button",
                { class: `botao ${passo(velhos)}`, disabled: ocupado, onclick: () => void rodarScriptsQa(), title: t("Os mesmos scripts, sem IA e sem custo") },
                t("Rodar os scripts de novo"),
              )
            : null,
          rodada ? h("button", { class: "botao secundario", onclick: copiarEvidencias }, t("Copiar tabela (Markdown)")) : null,
          ehUltima && falhas > 0
            ? h(
                "button",
                { class: `botao ${passo(!velhos)}`, disabled: ocupado, onclick: () => executarAcao("corrigir_qa") },
                t("Corrigir {falhas} critério{v} com o Desenvolvedor", { falhas, v: falhas === 1 ? "" : "s" }),
              )
            : null,
          ehUltima && retestar > 0 && rodada
            ? h(
                "button",
                { class: `botao ${passo(falhas === 0 && !velhos)}`, disabled: ocupado, onclick: () => executarAcao("retestar_qa"), title: t("O QA olha só estes. Os que passaram rodam de novo pelo script, ou ficam com a prova da rodada anterior") },
                falhas === 0 ? t("Testar o que falta ({faltam})", { faltam }) : retestar === 1 ? t("Testar de novo só esse") : t("Testar de novo só esses {falhas}", { falhas: retestar }),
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
