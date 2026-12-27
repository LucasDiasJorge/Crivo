/**
 * A Entrada: as tasks do Jira e as issues do GitHub do projeto aberto, ao vivo, na
 * Visão geral. O evento "entrada" troca só esta seção, sem redesenhar a tela.
 *
 * O lado do Rust: integracoes.rs (buscar) e entrada.rs (ao vivo).
 */

import { recarregarProjeto } from "../acoes/projeto.js";
import { abrirTask } from "../acoes/task.js";
import { api, ouvir } from "../api.js";
import { dataCurta, type Filho, h, trocar } from "../dom.js";
import { definir, estado, pastaAtual } from "../estado.js";
import { t, traduzir } from "../i18n.js";
import { temTodasAsPalavras } from "../texto.js";
import type { ItemDaEntrada, VisaoEntrada } from "../tipos.js";
import { avisar, tentar } from "./avisos.js";
import { icone } from "./icones.js";

/** Liga o evento da Entrada (uma vez, em main.ts). */
export async function iniciarEntrada(): Promise<void> {
  await ouvir<VisaoEntrada>("entrada", (v) => {
    // Sem redesenhar a tela (o editor da spec perderia o cursor): só a seção.
    definir({ entrada: v }, false);
    document.getElementById("secao-entrada")?.replaceWith(secaoEntrada());
  });
  estado.entrada = await api.lerEntrada().catch(() => null);
}

/** Quantos itens aparecem antes de "Mostrar todos". */
const PRIMEIROS = 6;

/** A Entrada, na Visão geral. Trocada no lugar a cada evento "entrada". */
export function secaoEntrada(): HTMLElement {
  const v = estado.entrada?.pasta === estado.projeto?.pasta ? estado.entrada : null;
  const secao = (topo: Filho[], ...corpo: Filho[]) => h("section", { class: "secao", id: "secao-entrada" }, h("div", { class: "secao-topo" }, topo), corpo);
  if (!v?.configurada) {
    const configurar = () => definir({ tela: "integracoes", visao: null });
    return secao(
      [h("h2", null, t("Entrada")), h("button", { class: "botao secundario pequeno", onclick: configurar }, t("Configurar Jira e GitHub"))],
      h("p", { class: "secao-vazia" }, t("Traga as tasks do Jira e as issues do GitHub para cá.")),
    );
  }
  const quando = v.atualizado_em
    ? t("atualizado {v} · a cada {intervalo_segundos}s", { v: dataCurta(v.atualizado_em), intervalo_segundos: v.intervalo_segundos })
    : "";
  const { campo, conta, lista } = comPesquisa(v);
  const atualizar = () => void api.atualizarEntrada().then(() => avisar(t("Buscando…")));
  return secao(
    [
      h("h2", null, t("Entrada"), conta),
      h(
        "div",
        { class: "botoes" },
        v.itens.length ? campo : null,
        h("button", { class: "icone-botao", title: [t("Atualizar"), quando].filter(Boolean).join("\n"), "aria-label": t("Atualizar"), onclick: atualizar }, icone("atualizar", 16)),
      ),
    ],
    v.erros.map((e) => h("p", { class: "secao-vazia", style: "color:var(--erro)" }, traduzir(e))),
    v.itens.length ? lista : h("p", { class: "secao-vazia" }, t("Nada na Entrada.")),
  );
}

/** O que está escrito na pesquisa da Entrada, se a lista está inteira, e de que projeto. (Só da tela.) */
let pesquisa = { pasta: "", texto: "", todos: false };

/** O item tem todas as palavras da pesquisa, em qualquer ordem e em qualquer campo à vista? */
function combina(i: ItemDaEntrada, texto: string): boolean {
  return temTodasAsPalavras([i.origem, i.chave, i.titulo, i.estado, i.tipo, i.responsavel, ...i.etiquetas], texto);
}

/** O campo de pesquisa, a conta ao lado do título e a lista. Digitar troca só a lista e a conta. */
function comPesquisa(v: VisaoEntrada): { campo: HTMLElement; conta: HTMLElement; lista: HTMLElement } {
  if (pesquisa.pasta !== v.pasta) pesquisa = { pasta: v.pasta, texto: "", todos: false };
  // Com uma fonte só, dizer "Jira" em toda linha não ajuda.
  const variasFontes = new Set(v.itens.map((i) => i.origem)).size > 1;
  const lista = h("div");
  const conta = h("span", { class: "conta", role: "status" });
  const filtrar = () => {
    const pesquisando = pesquisa.texto.trim() !== "";
    const itens = v.itens.filter((i) => combina(i, pesquisa.texto));
    const aVista = pesquisando || pesquisa.todos ? itens : itens.slice(0, PRIMEIROS);
    conta.textContent = pesquisando ? t("{v} de {total}", { v: itens.length, total: v.itens.length }) : v.itens.length ? String(v.itens.length) : "";
    const mostrarTodos = () => {
      pesquisa.todos = true;
      filtrar();
      // O botão sai da tela: o foco segue para o primeiro item que apareceu.
      lista.querySelectorAll<HTMLElement>("li")[PRIMEIROS]?.querySelector("button")?.focus({ preventScroll: true });
    };
    trocar(
      lista,
      itens.length
        ? h("ul", { class: "linhas" }, aVista.map((i) => itemDaEntrada(i, variasFontes)))
        : h("p", { class: "secao-vazia" }, t("Nada encontrado. A Entrada traz até 50 itens de cada fonte: para trazer outros, mude a JQL ou o filtro em Jira e GitHub.")),
      aVista.length < itens.length ? h("button", { class: "botao fantasma pequeno mostrar-todos", onclick: mostrarTodos }, t("Mostrar todos ({n})", { n: itens.length })) : null,
    );
  };
  const campo = h("input", {
    type: "search",
    id: "pesquisa-entrada",
    value: pesquisa.texto,
    placeholder: t("Pesquisar na Entrada"),
    title: t("Pesquisar por chave, título, status, responsável…"),
    "aria-label": t("Pesquisar na Entrada"),
    spellcheck: "false",
    oninput: () => {
      pesquisa.texto = campo.value;
      filtrar();
    },
    onkeydown: (e: KeyboardEvent) => {
      if (e.key !== "Escape" || !campo.value) return;
      e.preventDefault();
      campo.value = pesquisa.texto = "";
      filtrar();
    },
  });
  filtrar();
  // A Entrada se atualiza sozinha e troca a seção: quem está digitando não perde o cursor.
  const antigo = document.activeElement;
  if (antigo instanceof HTMLInputElement && antigo.id === campo.id) {
    const { selectionStart, selectionEnd } = antigo;
    queueMicrotask(() => {
      campo.focus({ preventScroll: true });
      campo.setSelectionRange(selectionStart, selectionEnd);
    });
  }
  return { campo, conta, lista };
}

function itemDaEntrada(i: ItemDaEntrada, comFonte: boolean): HTMLElement {
  const criar = () =>
    tentar(async () => {
      const visao = await api.criarTaskDeItem(pastaAtual(), i);
      await recarregarProjeto();
      await abrirTask(visao.task.id);
    });
  const fonte = i.origem === "jira" ? t("Jira") : t("GitHub");
  return h(
    "li",
    { class: "linha linha-entrada" },
    h("span", { class: "mono", title: fonte }, i.chave),
    h(
      "span",
      { class: "principal" },
      h("span", { class: "titulo" }, i.titulo, i.mudou ? h("span", { class: "selo aviso" }, t("novo / mudou")) : null),
      h("span", { class: "detalhe" }, [comFonte ? fonte : "", i.responsavel, dataCurta(i.atualizado_em), i.etiquetas.join(", ")].filter(Boolean).join(" · ")),
    ),
    h("span", { class: "detalhe" }, i.estado),
    i.task_id
      ? h("button", { class: "botao fantasma pequeno", onclick: () => abrirTask(i.task_id!) }, t("Abrir task"))
      : h("button", { class: "botao secundario pequeno", onclick: criar }, t("Criar task")),
  );
}
