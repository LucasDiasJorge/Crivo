/**
 * A Entrada: as tasks do Jira e as issues do GitHub do projeto aberto, ao vivo, na
 * Visão geral. O evento "entrada" troca só esta seção, sem redesenhar a tela.
 *
 * O lado do Rust: integracoes.rs (buscar e procurar) e entrada.rs (ao vivo).
 */

import { recarregarProjeto } from "../acoes/projeto.js";
import { abrirTask } from "../acoes/task.js";
import { api, ouvir } from "../api.js";
import { dataCurta, type Filho, h, trocar } from "../dom.js";
import { definir, estado, pastaAtual } from "../estado.js";
import { t, traduzir } from "../i18n.js";
import { temTodasAsPalavras } from "../texto.js";
import type { Achados, ItemDaEntrada, VisaoEntrada } from "../tipos.js";
import { avisar, mensagemDoErro, tentar } from "./avisos.js";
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
  const configurar = h("button", { class: "botao secundario pequeno", onclick: () => definir({ tela: "integracoes", visao: null }) }, t("Configurar Jira e GitHub"));
  if (!v || !(v.configurada || v.procura)) return secao([h("h2", null, t("Entrada")), configurar], h("p", { class: "secao-vazia" }, t("Traga as tasks do Jira e as issues do GitHub para cá.")));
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
        v.itens.length || v.procura ? campo : null,
        !v.configurada ? configurar : h("button", { class: "icone-botao", title: [t("Atualizar"), quando].filter(Boolean).join("\n"), "aria-label": t("Atualizar"), onclick: atualizar }, icone("atualizar", 16)),
      ),
    ],
    v.erros.map((e) => h("p", { class: "secao-vazia", style: "color:var(--erro)" }, traduzir(e))),
    lista,
  );
}

/** O que está escrito na pesquisa da Entrada, se a lista está inteira, e de que projeto. (Só da tela.) */
let pesquisa = { pasta: "", texto: "", todos: false };

/** Com menos letras que isto, o Jira traria quase tudo. */
const MINIMO = 3;
/** Quanto esperar depois da última tecla antes de perguntar ao Jira e ao GitHub. */
const PAUSA_MS = 400;

/** A busca fora da Entrada: a do último texto. Sem `achados`, ainda não respondeu. */
interface BuscaFora {
  pasta: string;
  texto: string;
  achados?: Achados;
}
let fora: BuscaFora | null = null;
let espera: number | undefined;

/** Procura o que está escrito no Jira inteiro e no repositório, uma vez por texto. */
function procurarFora(pasta: string): void {
  const texto = pesquisa.texto.trim();
  if (fora?.pasta === pasta && fora.texto === texto) return;
  clearTimeout(espera);
  fora = null;
  if (texto.length < MINIMO) return;
  const esta: BuscaFora = { pasta, texto };
  fora = esta;
  espera = window.setTimeout(async () => {
    esta.achados = await api.procurarItens(pasta, texto).catch((e) => ({ itens: [], erros: [mensagemDoErro(e)] }));
    // Digitou outra coisa enquanto isso? Esta resposta não serve mais.
    if (fora === esta) document.getElementById("secao-entrada")?.replaceWith(secaoEntrada());
  }, PAUSA_MS);
}

/** O que a busca achou além dos itens que já estão na lista. */
function achadosFora(naLista: ItemDaEntrada[]): HTMLElement | null {
  if (!fora) return null;
  if (!fora.achados) return h("p", { class: "secao-vazia", role: "status" }, t("Procurando em todas as tasks…"));
  const { itens, erros } = fora.achados;
  const jaVistos = new Set(naLista.map((i) => i.origem + i.chave));
  const novos = itens.filter((i) => !jaVistos.has(i.origem + i.chave));
  return h(
    "div",
    null,
    erros.map((e) => h("p", { class: "secao-vazia", style: "color:var(--erro)" }, traduzir(e))),
    novos.length ? [h("p", { class: "secao-vazia" }, t("Fora da Entrada ({n})", { n: novos.length })), h("ul", { class: "linhas" }, novos.map((i) => itemDaEntrada(i, true)))] : null,
    !novos.length && !naLista.length && !erros.length ? h("p", { class: "secao-vazia" }, t("Nenhuma task com essas palavras no título, nem com essa chave.")) : null,
  );
}

/** O item tem todas as palavras da pesquisa, em qualquer ordem e em qualquer campo à vista? */
function combina(i: ItemDaEntrada, texto: string): boolean {
  return temTodasAsPalavras([i.origem, i.chave, i.titulo, i.estado, i.tipo, i.responsavel, ...i.etiquetas], texto);
}

/** O campo de pesquisa, a conta ao lado do título e a lista. Digitar troca só a lista e a conta. */
function comPesquisa(v: VisaoEntrada): { campo: HTMLElement; conta: HTMLElement; lista: HTMLElement } {
  if (pesquisa.pasta !== v.pasta) {
    pesquisa = { pasta: v.pasta, texto: "", todos: false };
    fora = null;
  }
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
    if (v.procura) procurarFora(v.pasta);
    const vazia = pesquisando ? (fora ? null : t("Nada encontrado na Entrada.")) : v.configurada ? t("Nada na Entrada.") : t("Traga as tasks do Jira e as issues do GitHub para cá.");
    trocar(
      lista,
      itens.length ? h("ul", { class: "linhas" }, aVista.map((i) => itemDaEntrada(i, variasFontes))) : vazia && h("p", { class: "secao-vazia" }, vazia),
      pesquisando ? achadosFora(itens) : null,
      aVista.length < itens.length ? h("button", { class: "botao fantasma pequeno mostrar-todos", onclick: mostrarTodos }, t("Mostrar todos ({n})", { n: itens.length })) : null,
    );
  };
  const campo = h("input", {
    type: "search",
    id: "pesquisa-entrada",
    value: pesquisa.texto,
    placeholder: t("Pesquisar por título ou chave"),
    title: v.procura ? t("Procura na Entrada e, pelo título ou pela chave, em todas as tasks do Jira e issues do repositório") : t("Pesquisar por chave, título, status, responsável…"),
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
      fora = null; // na volta, a busca já diz que este virou task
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
