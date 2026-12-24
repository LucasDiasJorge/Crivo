/**
 * Etapa 6 · Concluída: o resumo da entrega (evidências, revisão, custo), os scripts
 * que você pedir para rodar junto dela (componentes/scripts.ts) e o único lugar onde a memória do projeto pode crescer, se você pedir.
 */

import { executarAcao, gravarMemoria } from "../acoes.js";
import { custo, duracao, h, tokens } from "../dom.js";
import { cartaoHistoricoCompleto, nomeDaAcao } from "../componentes/historico.js";
import { estado, noWorkspace } from "../estado.js";
import type { DestinoMemoria, ItemMemoria, TipoMemoria, VisaoTask } from "../tipos.js";
import { cartaoSpecLeitura } from "../componentes/editor.js";
import { cartaoScripts } from "../componentes/scripts.js";
import { tabelaEvidencias } from "./qa.js";
import { numero as formatarNumero, t } from "../i18n.js";

/**
 * Os itens de memória em edição, por task. Ficam aqui (e não no estado global)
 * porque são um rascunho desta tela: só viram arquivo no "Gravar".
 */
const rascunhos = new Map<string, ItemMemoria[]>();

export function desenharConcluida(v: VisaoTask): HTMLElement {
  const item = v.task;
  const ultimoQa = item.qa[item.qa.length - 1];
  const passaram = ultimoQa?.resultados.filter((r) => r.status === "passou").length ?? 0;
  const ultimaRevisao = item.revisoes[item.revisoes.length - 1];
  const tempoIa = item.execucoes.reduce((soma, e) => soma + e.duracao_ms, 0);

  const numero = (valor: string, rotulo: string) =>
    h("div", { class: "cartao suave" }, h("span", { class: "numero-grande" }, valor), h("span", { class: "pequeno-texto" }, rotulo));

  return h(
    "div",
    { class: "coluna" },
    h(
      "section",
      { class: "cartao" },
      h("h2", null, t("Pronta para o seu commit.")),
      h("p", { class: "suave-texto" }, t("O Crivo não commita nem abre PR. Use a tabela de evidências na descrição do PR.")),
      h(
        "div",
        { class: "grade-cartoes", style: "grid-template-columns:repeat(4,1fr)" },
        numero(ultimoQa ? `${passaram}/${ultimoQa.resultados.length}` : "—", t("critérios aprovados no QA")),
        numero(ultimaRevisao ? formatarNumero(ultimaRevisao.nota, 1) : "—", t("nota do code review")),
        numero(custo(v.custo_usd), tokens(v.tokens)),
        numero(duracao(tempoIa), t("de IA em {length} execução(ões)", { length: item.execucoes.length })),
      ),
    ),
    cartaoScripts(v),
    ultimoQa ? tabelaEvidencias(v) : null,
    cartaoSpecLeitura(v),
    cartaoMemoria(v),
    cartaoExecucoes(v),
    // Tudo o que aconteceu na task, na largura toda (e em tela cheia, se quiser).
    cartaoHistoricoCompleto(item),
  );
}

function cartaoExecucoes(v: VisaoTask): HTMLElement {
  return h(
    "section",
    { class: "cartao" },
    h("span", { class: "rotulo" }, t("Execuções de IA")),
    v.task.execucoes.length
      ? h(
          "div",
          { class: "tabela-envoltorio" },
          h(
            "table",
            { class: "tabela" },
            h("thead", null, h("tr", null, h("th", null, t("Ação")), h("th", null, t("Modelo")), h("th", null, t("Custo")), h("th", null, t("Tokens")), h("th", null, ""))),
            h(
              "tbody",
              null,
              v.task.execucoes.map((e) =>
                h(
                  "tr",
                  null,
                  h("td", null, nomeDaAcao(e.acao)),
                  h("td", { class: "mono" }, `${e.ferramenta === "copilot_cli" ? t("Copilot CLI") : e.ferramenta === "copilot_vscode" ? t("Copilot VS Code") : t("Claude")} · ${e.modelo || "—"}`),
                  h("td", null, custo(e.custo_usd)),
                  h("td", null, tokens(e.tokens_entrada + e.tokens_saida)),
                  h("td", null, e.ok ? h("span", { class: "selo ok" }, t("ok")) : h("span", { class: "selo erro", title: e.erro }, t("falhou"))),
                ),
              ),
            ),
          ),
        )
      : h("p", { class: "vazio" }, t("Nenhuma execução de IA nesta task.")),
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
    h("div", { class: "cartao-topo" }, h("h2", null, noWorkspace() ? t("Memória do workspace") : t("Memória do projeto")), h("span", { class: "selo" }, t("opcional"))),
    h(
      "p",
      { class: "suave-texto" },
      t("Só agora, e só se você quiser. Decisões vão para .memoria/decisoes.md; aprendizados para a seção Aprendizados do CLAUDE.md (que a IA lê em toda execução, então seja breve)."),
    ),
    v.destinos_da_memoria?.length
      ? h("p", { class: "pequeno-texto" }, t("Em cada item, escolha onde gravar: o que fica no workspace vale para todos os projetos dele."))
      : null,
    itens.length
      ? h(
          "div",
          { class: "coluna" },
          itens.map((item, i) =>
            editorItem(item, v.destinos_da_memoria ?? [], () => {
              itens.splice(i, 1);
              redesenhar();
            }),
          ),
        )
      : null,
    h(
      "div",
      { class: "botoes" },
      h("button", { class: "botao secundario", disabled: ocupado, onclick: () => executarAcao("memoria") }, t("Pedir sugestões ao Arquivista")),
      h("button", { class: "botao fantasma", onclick: adicionar }, t("+ Adicionar à mão")),
      itens.length ? h("button", { class: "botao primario", disabled: ocupado, onclick: gravar }, t("Gravar {length} item(ns)", { length: itens.length })) : null,
    ),
  );
  return cartao;
}

/** Um item editável. Muda o objeto direto (é o rascunho). */
function editorItem(item: ItemMemoria, destinos: DestinoMemoria[], remover: () => void): HTMLElement {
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
        h("option", { value: "decisao", selected: item.tipo === "decisao" }, t("Decisão → decisoes.md")),
        h("option", { value: "aprendizado", selected: item.tipo === "aprendizado" }, t("Aprendizado → CLAUDE.md")),
      ),
      destinos.length
        ? h(
            "select",
            { "aria-label": t("Onde gravar"), title: t("Onde gravar"), onchange: (e: Event) => (item.destino = (e.target as HTMLSelectElement).value) },
            h("option", { value: "", selected: !item.destino }, noWorkspace() ? t("Workspace {nome}", { nome: estado.projeto?.nome ?? "" }) : estado.projeto?.nome ?? ""),
            destinos.map((d) => h("option", { value: d.pasta, selected: item.destino === d.pasta }, d.workspace ? t("Workspace {nome}", { nome: d.nome }) : d.nome)),
          )
        : null,
      h("button", { class: "botao fantasma pequeno", onclick: remover }, t("Remover")),
    ),
    texto(item.titulo, t("Título (até 8 palavras)"), (v) => (item.titulo = v)),
    texto(item.texto, t("O que foi decidido / aprendido"), (v) => (item.texto = v), true),
    texto(item.motivo, t("Por quê (opcional)"), (v) => (item.motivo = v)),
  );
}
