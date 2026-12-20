/**
 * Etapa 6 · Concluída: o resumo da entrega (evidências, revisão, custo) e o
 * único lugar onde a memória do projeto pode crescer, se você pedir.
 */

import { executarAcao, gravarMemoria } from "../acoes.js";
import { custo, dataCurta, duracao, h, tokens } from "../dom.js";
import { estado } from "../estado.js";
import type { ItemMemoria, TipoMemoria, VisaoTask } from "../tipos.js";
import { cartaoSpecLeitura } from "../componentes/editor.js";
import { tabelaEvidencias } from "./qa.js";

/**
 * Os itens de memória em edição, por task. Ficam aqui (e não no estado global)
 * porque são um rascunho desta tela: só viram arquivo no "Gravar".
 */
const rascunhos = new Map<string, ItemMemoria[]>();

export function desenharConcluida(v: VisaoTask): HTMLElement {
  const t = v.task;
  const ultimoQa = t.qa[t.qa.length - 1];
  const passaram = ultimoQa?.resultados.filter((r) => r.status === "passou").length ?? 0;
  const ultimaRevisao = t.revisoes[t.revisoes.length - 1];
  const tempoIa = t.execucoes.reduce((soma, e) => soma + e.duracao_ms, 0);

  const numero = (valor: string, rotulo: string) =>
    h("div", { class: "cartao suave" }, h("span", { class: "numero-grande" }, valor), h("span", { class: "pequeno-texto" }, rotulo));

  return h(
    "div",
    { class: "coluna" },
    h(
      "section",
      { class: "cartao" },
      h("h2", null, "Pronta para o seu commit."),
      h("p", { class: "suave-texto" }, "O Crivo não commita nem abre PR. Use a tabela de evidências na descrição do PR."),
      h(
        "div",
        { class: "grade-cartoes", style: "grid-template-columns:repeat(4,1fr)" },
        numero(ultimoQa ? `${passaram}/${ultimoQa.resultados.length}` : "—", "critérios aprovados no QA"),
        numero(ultimaRevisao ? ultimaRevisao.nota.toFixed(1) : "—", "nota do code review"),
        numero(custo(v.custo_usd), tokens(v.tokens)),
        numero(duracao(tempoIa), `de IA em ${t.execucoes.length} execução(ões)`),
      ),
    ),
    ultimoQa ? tabelaEvidencias(v) : null,
    cartaoSpecLeitura(v),
    cartaoMemoria(v),
    h(
      "div",
      { class: "grade-2" },
      cartaoExecucoes(v),
      h(
        "section",
        { class: "cartao" },
        h("span", { class: "rotulo" }, "Histórico"),
        h(
          "ul",
          { class: "lista linha-do-tempo" },
          [...t.historico].reverse().map((e) => h("li", null, h("span", { class: "pequeno-texto" }, dataCurta(e.em)), h("span", null, e.texto))),
        ),
      ),
    ),
  );
}

function cartaoExecucoes(v: VisaoTask): HTMLElement {
  return h(
    "section",
    { class: "cartao" },
    h("span", { class: "rotulo" }, "Execuções de IA"),
    v.task.execucoes.length
      ? h(
          "div",
          { class: "tabela-envoltorio" },
          h(
            "table",
            { class: "tabela" },
            h("thead", null, h("tr", null, h("th", null, "Ação"), h("th", null, "Modelo"), h("th", null, "Custo"), h("th", null, "Tokens"), h("th", null, ""))),
            h(
              "tbody",
              null,
              v.task.execucoes.map((e) =>
                h(
                  "tr",
                  null,
                  h("td", null, e.acao.replace(/_/g, " ")),
                  h("td", { class: "mono" }, `${e.ferramenta === "copilot_cli" ? "Copilot CLI" : e.ferramenta === "copilot_vscode" ? "Copilot VS Code" : "Claude"} · ${e.modelo || "—"}`),
                  h("td", null, custo(e.custo_usd)),
                  h("td", null, tokens(e.tokens_entrada + e.tokens_saida)),
                  h("td", null, e.ok ? h("span", { class: "selo ok" }, "ok") : h("span", { class: "selo erro", title: e.erro }, "falhou")),
                ),
              ),
            ),
          ),
        )
      : h("p", { class: "vazio" }, "Nenhuma execução de IA nesta task."),
  );
}

// --- Memória do projeto ----------------------------------------------------------

function cartaoMemoria(v: VisaoTask): HTMLElement {
  const id = v.task.id;
  // Se o Arquivista propôs itens e não há rascunho ainda, começa por eles.
  if (!rascunhos.has(id) && v.task.proposta?.tipo === "memoria") {
    rascunhos.set(id, structuredClone(v.task.proposta.itens));
  }
  const itens = rascunhos.get(id) ?? [];
  const ocupado = estado.executando !== null;
  // `let` declarado antes: as funções abaixo usam `cartao`, mas só quando clicadas.
  let cartao: HTMLElement;

  const redesenhar = () => cartao.replaceWith(cartaoMemoria(v));
  const adicionar = () => {
    rascunhos.set(id, [...itens, { tipo: "decisao", titulo: "", texto: "", motivo: "" }]);
    redesenhar();
  };
  const gravar = async () => {
    if (await gravarMemoria(itens)) rascunhos.delete(id);
  };

  cartao = h(
    "section",
    { class: "cartao" },
    h("div", { class: "cartao-topo" }, h("h2", null, "Memória do projeto"), h("span", { class: "selo" }, "opcional")),
    h(
      "p",
      { class: "suave-texto" },
      "Só agora, e só se você quiser. Decisões vão para .memoria/decisoes.md; aprendizados para a seção Aprendizados do CLAUDE.md (que a IA lê em toda execução, então seja breve).",
    ),
    itens.length
      ? h(
          "div",
          { class: "coluna" },
          itens.map((item, i) =>
            editorItem(item, () => {
              itens.splice(i, 1);
              redesenhar();
            }),
          ),
        )
      : null,
    h(
      "div",
      { class: "botoes" },
      h("button", { class: "botao secundario", disabled: ocupado, onclick: () => executarAcao("memoria") }, "Pedir sugestões ao Arquivista"),
      h("button", { class: "botao fantasma", onclick: adicionar }, "+ Adicionar à mão"),
      itens.length ? h("button", { class: "botao primario", disabled: ocupado, onclick: gravar }, `Gravar ${itens.length} item(ns)`) : null,
    ),
  );
  return cartao;
}

/** Um item editável. Muda o objeto direto (é o rascunho). */
function editorItem(item: ItemMemoria, remover: () => void): HTMLElement {
  const texto = (valor: string, dica: string, aoMudar: (v: string) => void, multilinha = false) =>
    multilinha
      ? h("textarea", { rows: 2, value: valor, placeholder: dica, oninput: (e: Event) => aoMudar((e.target as HTMLTextAreaElement).value) })
      : h("input", { type: "text", value: valor, placeholder: dica, oninput: (e: Event) => aoMudar((e.target as HTMLInputElement).value) });

  return h(
    "div",
    { class: "cartao suave" },
    h(
      "div",
      { class: "cartao-topo" },
      h(
        "select",
        { onchange: (e: Event) => (item.tipo = (e.target as HTMLSelectElement).value as TipoMemoria) },
        h("option", { value: "decisao", selected: item.tipo === "decisao" }, "Decisão → decisoes.md"),
        h("option", { value: "aprendizado", selected: item.tipo === "aprendizado" }, "Aprendizado → CLAUDE.md"),
      ),
      h("button", { class: "botao fantasma pequeno", onclick: remover }, "Remover"),
    ),
    texto(item.titulo, "Título (até 8 palavras)", (v) => (item.titulo = v)),
    texto(item.texto, "O que foi decidido / aprendido", (v) => (item.texto = v), true),
    texto(item.motivo, "Por quê (opcional)", (v) => (item.motivo = v)),
  );
}
