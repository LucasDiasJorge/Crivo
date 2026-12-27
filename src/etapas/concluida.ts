/**
 * Etapa 6 · Concluída: o resumo da entrega (evidências, revisão, custo), os scripts
 * que você pedir para rodar junto dela (componentes/scripts.ts) e o único lugar onde a memória do projeto pode crescer, se você pedir.
 */

import { exportarScripts } from "../acoes/codigo.js";
import { executar, gravarMemoria } from "../acoes/task.js";
import { custoDaTask, duracao, h, tokens } from "../dom.js";
import { passou } from "../componentes/criterios-qa.js";
import { historicoRecolhido } from "../componentes/historico.js";
import { definir, estado, noWorkspace, pastaAtual } from "../estado.js";
import type { DestinoMemoria, Exportados, ItemMemoria, TipoMemoria, VisaoTask } from "../tipos.js";
import { custoIncompleto } from "../nomes.js";
import { cartaoSpecLeitura } from "../componentes/editor.js";
import { cartaoScripts } from "../componentes/scripts.js";
import { botaoReject, tabelaEvidencias } from "./qa.js";
import { numero as formatarNumero, t } from "../i18n.js";

/**
 * Os itens de memória em edição, por task. Ficam aqui (e não no estado global)
 * porque são um rascunho desta tela: só viram arquivo no "Gravar".
 */
const rascunhos = new Map<string, ItemMemoria[]>();

export function desenharConcluida(v: VisaoTask): HTMLElement {
  const item = v.task;
  const ultimoQa = item.qa[item.qa.length - 1];
  const passaram = ultimoQa?.resultados.filter(passou).length ?? 0;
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
      h("div", { class: "cartao-topo" }, h("h2", null, t("Pronta para o seu commit.")), botaoReject()),
      h("p", { class: "suave-texto" }, t("O Crivo não commita nem abre PR. Use a tabela de evidências na descrição do PR.")),
      h(
        "div",
        { class: "grade-cartoes", style: "grid-template-columns:repeat(4,1fr)" },
        numero(ultimoQa ? `${passaram}/${ultimoQa.resultados.length}` : "—", t("critérios aprovados no QA")),
        numero(ultimaRevisao ? formatarNumero(ultimaRevisao.nota, 1) : "—", t("nota do code review")),
        numero(custoDaTask(v.custo_usd, custoIncompleto(item)), tokens(v.tokens)),
        numero(duracao(tempoIa), t("de IA em {length} execução(ões)", { length: item.execucoes.length })),
      ),
    ),
    cartaoScripts(v),
    cartaoTestesNoProjeto(v),
    ultimoQa ? tabelaEvidencias(v) : null,
    cartaoSpecLeitura(v),
    cartaoMemoria(v),
    // Tudo o que aconteceu, com cada execução de IA: fechado, para não alongar a tela.
    historicoRecolhido(item),
  );
}

// --- Os testes do QA no projeto ------------------------------------------------------

/** A pasta e o que já foi levado, por task: a tela pode se redesenhar enquanto você digita. */
const exportacoes = new Map<string, { destino: string; feito: Exportados | null }>();

/** Leva os scripts do QA que passaram para a suíte do projeto. Só aparece se há algum. */
function cartaoTestesNoProjeto(v: VisaoTask): HTMLElement | null {
  const passaram = new Set(v.task.qa.flatMap((r) => r.resultados).filter((r) => r.script && r.status === "passou").map((r) => r.id));
  // Os de uma task de workspace rodam na pasta dele, que não é um projeto.
  if (!passaram.size || noWorkspace()) return null;
  const chave = `${pastaAtual()}/${v.task.id}`;
  const dados = exportacoes.get(chave) ?? { destino: "tests/crivo", feito: null };
  exportacoes.set(chave, dados);
  const levar = async () => {
    dados.feito = (await exportarScripts(dados.destino)) ?? dados.feito;
    definir({});
  };
  return h(
    "section",
    { class: "cartao" },
    h("div", { class: "cartao-topo" }, h("h2", null, t("Testes do QA no projeto")), h("span", { class: "selo" }, t("opcional"))),
    h("p", { class: "suave-texto" }, t("Os scripts que provaram os critérios viram testes do projeto, e a próxima mudança que quebrar um deles aparece na hora. Confira antes de commitar.")),
    h(
      "div",
      { class: "botoes" },
      h("input", { type: "text", class: "mono", "aria-label": t("Pasta dos testes"), value: dados.destino, oninput: (e: Event) => (dados.destino = (e.target as HTMLInputElement).value) }),
      h("button", { class: "botao secundario", disabled: estado.executando !== null, onclick: () => void levar() }, t("Levar para o projeto")),
    ),
    dados.feito
      ? [
          h("p", { class: "pequeno-texto mono quebra" }, dados.feito.arquivos.join(" · ")),
          h("p", { class: "pequeno-texto" }, t("Para rodar todos: "), h("code", null, dados.feito.comando), t(". Junte esse comando ao de teste, em Equipe, para o gate usar também.")),
        ]
      : null,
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
    rascunhos.set(id, [...itens, { tipo: "decisao", titulo: "", texto: "", motivo: "", destino: "" }]);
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
    v.destinos_da_memoria.length
      ? h("p", { class: "pequeno-texto" }, t("Em cada item, escolha onde gravar: o que fica no workspace vale para todos os projetos dele."))
      : null,
    itens.length
      ? h(
          "div",
          { class: "coluna" },
          itens.map((item, i) =>
            editorItem(item, v.destinos_da_memoria, () => {
              itens.splice(i, 1);
              redesenhar();
            }),
          ),
        )
      : null,
    h(
      "div",
      { class: "botoes" },
      h("button", { class: "botao secundario", disabled: ocupado, onclick: () => executar("memoria") }, t("Pedir sugestões ao Arquivista")),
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
