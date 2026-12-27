/**
 * O Ctrl+K: um campo só para ir a qualquer task, projeto ou ação.
 *
 * Abre na hora com o projeto aberto e as ações; as tasks dos outros projetos
 * chegam em seguida (`indice_da_busca`). Vazio, mostra o que está em andamento e
 * os projetos do mesmo workspace. Um projeto também é achado pelo papel e pelo nome
 * do workspace, e uma task, pelas tags. Setas escolhem, Enter abre, Esc fecha.
 */

import { abrirProjeto, escolherProjeto, irPara } from "../acoes/projeto.js";
import { abrirTaskDe, intervir, novaTask } from "../acoes/task.js";
import { api } from "../api.js";
import { h, trocar } from "../dom.js";
import { estado } from "../estado.js";
import { abasDaqui } from "../telas/lateral.js";
import { palavrasDe, semAcento, temTodasAsPalavras } from "../texto.js";
import { nomeEtapa } from "../nomes.js";
import type { IndiceDaBusca, ProjetoConhecido } from "../tipos.js";
import { t } from "../i18n.js";
import { abrirAparencia } from "./aparencia.js";
import { abrirCelular } from "./celular.js";
import { abrirDiff } from "./diff.js";
import { icone, type NomeIcone } from "./icones.js";
import { abrirOnboard } from "./onboard.js";
import { alternarLateral } from "./recolher-lateral.js";
import { alternarWidget } from "./widget-do-pc.js";
import { abrirListaDeWorkspaces } from "./workspaces.js";

interface Item {
  icone: NomeIcone;
  titulo: string;
  /** À direita: de onde é, em que etapa está, o atalho. */
  detalhe: string;
  /** O que vale tanto quanto o título na pesquisa: as tags de uma task, o workspace de um projeto. */
  chaves?: string[];
  abrir: () => unknown;
  /** Só aparece quando a pesquisa o encontra (o que já terminou). */
  soNaPesquisa?: boolean;
}

/** Quantos cabem sem a lista virar outra tela. */
const MAXIMO = 10;

/** O último índice lido: a próxima abertura já começa com ele. */
let indice: IndiceDaBusca = { projetos: [], tasks: [] };

function tasks(pesquisa: string): Item[] {
  const aberto = estado.projeto;
  const daqui = (aberto?.tasks ?? []).map((x) => ({ ...x, pasta: aberto!.pasta }));
  const deFora = indice.tasks.filter((x) => x.pasta !== aberto?.pasta);
  const nome = new Map(indice.projetos.map((p) => [p.pasta, p.nome]));
  // Só as tags que a pesquisa achou: dizem por que a task está na lista.
  const achadas = (tags: string[] = []) => tags.filter((tag) => palavrasDe(pesquisa).some((p) => semAcento(tag).includes(p)));
  return [...daqui, ...deFora].map((x) => ({
    icone: "task",
    titulo: x.titulo,
    detalhe: [...achadas(x.tags), x.pasta === aberto?.pasta ? "" : nome.get(x.pasta), nomeEtapa(x.etapa)].filter(Boolean).join(" · "),
    chaves: x.tags,
    abrir: () => abrirTaskDe(x.pasta, x.id),
    soNaPesquisa: x.etapa === "concluida",
  }));
}

/** Os projetos e os workspaces; primeiro, os do workspace em que você está. */
function projetos(): Item[] {
  const aberto = estado.projeto;
  const daqui = aberto?.workspace ? [aberto.nome] : (aberto?.workspaces ?? []).map((w) => w.nome);
  const longe = (p: ProjetoConhecido) => ([p.workspace ? p.nome : "", ...p.workspaces.map((w) => w.nome)].some((nome) => daqui.includes(nome)) ? 0 : 1);
  return indice.projetos
    .filter((p) => p.pasta !== aberto?.pasta)
    .sort((a, b) => longe(a) - longe(b))
    .map((p) => {
      const chaves = p.workspaces.flatMap((w) => [w.papel, w.nome]).filter(Boolean);
      return { icone: p.workspace ? "camadas" : "pasta", titulo: p.nome, detalhe: [p.workspace ? t("Workspace") : t("Projeto"), ...chaves].join(" · "), chaves, abrir: () => abrirProjeto(p.pasta) };
    });
}

function acoes(): Item[] {
  const p = estado.projeto;
  const lista: [NomeIcone, string, () => unknown, string?][] = [];
  if (p?.preparado) lista.push(["mais", t("Nova task"), novaTask]);
  if (estado.tela === "task") lista.push(["seta", t("Intervir na task"), intervir]);
  if (p) {
    lista.push(["visao", t("Visão geral"), () => irPara("projeto")]);
    if (p.preparado) for (const a of abasDaqui()) lista.push(["opcoes", a.rotulo, () => irPara(a.tela as "equipe")]);
    if (!p.workspace) lista.push(["diff", t("Diff do código"), abrirDiff]);
  }
  lista.push(
    ["inicio", t("Início"), () => irPara("inicio")],
    ["pasta", t("Abrir projeto…"), escolherProjeto],
    ["camadas", t("Abrir workspace…"), abrirListaDeWorkspaces],
    ["biblioteca", t("Biblioteca de conceitos"), () => irPara("biblioteca")],
    ["celular", t("Celular"), abrirCelular],
    ["widget", t("Widget (mostrar ou esconder)"), alternarWidget],
    ["aparencia", t("Aparência"), abrirAparencia],
    ["lateral", t("Minimizar ou expandir a barra lateral"), alternarLateral, "Ctrl+B"],
    ["guia", t("Guia do Crivo"), abrirOnboard],
  );
  return lista.map(([icone, titulo, abrir, atalho]) => ({ icone, titulo, detalhe: atalho ?? "", abrir }));
}

/** Quanto menor, mais perto do que se digitou: começa igual, tem uma palavra que começa igual, ou só contém. */
function distancia(item: Item, pesquisa: string): number {
  const titulo = semAcento(item.titulo);
  if (titulo.startsWith(semAcento(pesquisa.trim()))) return 0;
  const palavras = semAcento([item.titulo, ...(item.chaves ?? [])].join(" ")).split(/[^\p{L}\p{N}]+/u);
  return palavrasDe(pesquisa).every((p) => palavras.some((x) => x.startsWith(p))) ? 1 : 2;
}

function encontrar(pesquisa: string): Item[] {
  if (!pesquisa.trim()) {
    const emAndamento = tasks("").filter((i) => !i.soNaPesquisa);
    return [...emAndamento.slice(0, 5), ...projetos().slice(0, 3), ...acoes()].slice(0, MAXIMO);
  }
  return [...projetos(), ...tasks(pesquisa), ...acoes()]
    .filter((i) => temTodasAsPalavras([i.titulo, i.detalhe], pesquisa))
    .map((i) => ({ i, d: distancia(i, pesquisa) + (i.soNaPesquisa ? 0.5 : 0) }))
    .sort((a, b) => a.d - b.d) // estável: no empate, os projetos (são poucos) não somem atrás das tasks
    .slice(0, MAXIMO)
    .map((x) => x.i);
}

function abrirPaleta(): void {
  let itens: Item[] = [];
  let escolhido = 0;
  let andou = false; // já escolheu com as setas?
  const lista = h("ul", { id: "paleta-lista", role: "listbox", "aria-label": t("Resultados") });
  const campo = h("input", { type: "text", role: "combobox", placeholder: t("Ir para uma task, um projeto ou uma ação"), "aria-label": t("Ir para uma task, um projeto ou uma ação"), "aria-expanded": "true", "aria-controls": "paleta-lista", autocomplete: "off", spellcheck: "false" });
  const dialogo = h("dialog", { class: "paleta" }, campo, lista);

  const abrir = (item?: Item) => {
    if (!item) return;
    dialogo.close();
    void item.abrir();
  };
  const marcar = (i: number) => {
    escolhido = i;
    lista.querySelectorAll('[role="option"]').forEach((li, n) => {
      li.setAttribute("aria-selected", String(n === i));
      if (n === i) li.scrollIntoView({ block: "nearest" });
    });
    if (itens.length) campo.setAttribute("aria-activedescendant", `paleta-${i}`);
    else campo.removeAttribute("aria-activedescendant");
  };
  const desenhar = () => {
    itens = encontrar(campo.value);
    trocar(
      lista,
      itens.length
        ? itens.map((item, i) =>
            h(
              "li",
              { id: `paleta-${i}`, role: "option", onclick: () => abrir(item), onmousemove: () => i !== escolhido && marcar(i) },
              icone(item.icone, 16),
              h("span", { class: "nome" }, item.titulo),
              h("span", { class: "detalhe" }, item.detalhe),
            ),
          )
        : h("li", { class: "vazio", role: "presentation" }, t("Nada encontrado.")),
    );
    marcar(0);
  };

  campo.addEventListener("input", () => {
    andou = false;
    desenhar();
  });
  campo.addEventListener("keydown", (e) => {
    const passo = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
    if (passo && itens.length) {
      e.preventDefault();
      andou = true;
      marcar((escolhido + passo + itens.length) % itens.length);
    } else if (e.key === "Enter" && !e.isComposing) {
      e.preventDefault();
      abrir(itens[escolhido]);
    }
  });
  // Clicar fora fecha: o clique no fundo chega ao próprio <dialog>.
  dialogo.addEventListener("click", (e) => e.target === dialogo && dialogo.close());
  dialogo.addEventListener("close", () => dialogo.remove());

  document.body.append(dialogo);
  desenhar();
  dialogo.showModal();
  // Abre em cima do campo da barra, com o mesmo centro, sem sair da janela.
  const campoDaBarra = campoPaleta.getBoundingClientRect();
  const sobra = window.innerWidth - dialogo.offsetWidth;
  dialogo.style.marginTop = `${campoDaBarra.top}px`;
  dialogo.style.marginLeft = `${Math.max(8, Math.min(sobra - 8, campoDaBarra.left + (campoDaBarra.width - dialogo.offsetWidth) / 2))}px`;
  api
    .indiceDaBusca()
    .then((novo) => {
      if (JSON.stringify(novo) === JSON.stringify(indice)) return;
      indice = novo;
      const antes = itens[escolhido];
      desenhar();
      // Quem já andou pela lista continua no mesmo item.
      const i = andou ? itens.findIndex((x) => x.titulo === antes?.titulo && x.detalhe === antes.detalhe) : 0;
      if (i > 0) marcar(i);
    })
    .catch(() => {}); // sem o índice, ficam o projeto aberto e as ações
}

const lugar = h("span", { class: "lugar" });

/**
 * O campo no centro da barra de título: diz onde você está, e o clique abre a paleta
 * no lugar dele. É um elemento só, que a barra reaproveita a cada redesenho.
 */
export const campoPaleta = h(
  "button",
  { class: "campo-paleta", title: t("Ir para… (Ctrl+K)"), "aria-keyshortcuts": "Control+K", onclick: abrirPaleta },
  icone("busca"),
  lugar,
  h("kbd", { "aria-hidden": "true" }, t("Ctrl K")),
);

/** Onde você está, em pedaços: projeto › tela. */
export function mostrarLugar(pedacos: (HTMLElement | string)[]): void {
  trocar(lugar, pedacos);
}

/** Chamado uma vez, no main.ts. */
export function iniciarPaleta(): void {
  window.addEventListener("keydown", (e) => {
    if (!(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey || e.key.toLowerCase() !== "k") return;
    e.preventDefault();
    const aberta = document.querySelector<HTMLDialogElement>("dialog.paleta");
    if (aberta) aberta.close();
    // Com outro diálogo aberto, a pergunta dele vem antes.
    else if (!document.querySelector("dialog[open]")) abrirPaleta();
  });
}
