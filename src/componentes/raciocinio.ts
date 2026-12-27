/**
 * "Raciocínio e solução da IA": em cada etapa, como o agente chegou ao que entregou,
 * para você aprender com ele e resolver a próxima sozinho (regra 7 de skills/_regras.md).
 *
 * Primeiro a pergunta e o que você faria; só depois, um clique mostra o que a IA fez.
 * O que você escreve é só para comparar: não vai para nenhum agente nem para o disco.
 * Serve ao PC e ao celular.
 */

import { dataCurta, type Filho, h } from "../dom.js";
import { inline } from "../markdown.js";
import type { Raciocinio, Task } from "../tipos.js";
import { t } from "../i18n.js";
import { nomeDaAcao } from "./historico.js";

/** O que está aberto e o que você escreveu: a tela é redesenhada a cada mudança, e isto lembra. */
const abertos = new Set<string>();
const respostas = new Map<string, string>();

function recolhivel(chave: string, classe: string, titulo: Filho, ...corpo: Filho[]): HTMLElement {
  const el: HTMLDetailsElement = h("details", { class: classe, open: abertos.has(chave), ontoggle: () => (el.open ? abertos.add(chave) : abertos.delete(chave)) }, h("summary", null, titulo), corpo);
  return el;
}

/** O cartão da etapa em que a task está (ou que está aberta para ver). `null` se não há o que mostrar. */
export function cartaoRaciocinio(task: Task): HTMLElement | null {
  // Na Concluída, a task inteira, do começo ao fim; nas outras, a última execução e as anteriores.
  const noFim = task.etapa === "concluida";
  const todos = task.raciocinios ?? [];
  const daqui = noFim ? todos : todos.filter((r) => r.etapa === task.etapa).reverse();
  if (!daqui.length) return null;
  const naFrente = noFim ? 0 : 1;
  const chave = (r: Raciocinio) => `${task.id}:${r.em}`;
  const deQual = (r: Raciocinio) => `${nomeDaAcao(r.acao)} · ${dataCurta(r.em)}`;
  return recolhivel(
    `${task.id}:${task.etapa}`,
    "cartao raciocinio",
    [t("Raciocínio e solução da IA"), noFim ? null : h("span", { class: "suave-texto" }, ` · ${deQual(daqui[0])}`)],
    daqui.slice(0, naFrente).map((r) => estudo(chave(r), r)),
    daqui.slice(naFrente).map((r) => recolhivel(chave(r), "", deQual(r), estudo(chave(r), r))),
  );
}

function estudo(chave: string, r: Raciocinio): HTMLElement {
  const campo = h("textarea", {
    rows: 2,
    value: respostas.get(chave) ?? "",
    placeholder: t("O que você faria? Escreva antes de ver, para comparar (fica só aqui)."),
    "aria-label": t("O que você faria"),
    oninput: () => respostas.set(chave, campo.value),
  });
  const parte = (titulo: string, ...conteudo: Filho[]) => h("div", null, h("span", { class: "rotulo" }, titulo), conteudo);
  const texto = (titulo: string, valor: string) => (valor.trim() ? parte(titulo, h("p", null, inline(valor))) : null);
  const pares = (titulo: string, itens: [string, string][]) =>
    itens.length ? parte(titulo, h("ul", null, itens.map(([nome, resto]) => h("li", null, h("strong", null, inline(nome)), resto ? [": ", inline(resto)] : null)))) : null;
  return h(
    "div",
    { class: "estudo" },
    r.pergunta.trim() ? h("p", { class: "pergunta" }, inline(r.pergunta)) : null,
    campo,
    recolhivel(
      `${chave}:solucao`,
      "",
      t("Ver como a IA resolveu"),
      texto(t("O problema"), r.problema),
      r.caminho.length ? parte(t("O caminho"), h("ol", null, r.caminho.map((passo) => h("li", null, inline(passo))))) : null,
      pares(t("O que ela deixou de lado"), r.alternativas.map((a) => [a.opcao, a.por_que_nao])),
      texto(t("A solução"), r.solucao),
      pares(t("Para estudar"), r.estudar.map((e) => [e.conceito, e.onde])),
    ),
  );
}
