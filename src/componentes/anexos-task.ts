/**
 * Os anexos que vieram com a task do Jira ou a issue do GitHub (anexos_da_task.rs): os
 * agentes leem, e você abre daqui. Numa task nova, a busca começa sozinha.
 *
 * Só este cartão se redesenha: o que você estiver escrevendo na spec continua lá.
 * Serve ao PC e ao celular.
 */

import { dataCurta, h, tamanho } from "../dom.js";
import { t, traduzir } from "../i18n.js";
import type { AnexoDaTask, AnexosDaTask, VisaoTask } from "../tipos.js";

export interface AcoesDosAnexos {
  /** Baixa e devolve como ficou; `null` se falhou (o aviso já apareceu). */
  carregar: () => Promise<AnexosDaTask | null>;
  /** Sem ela (no celular, o arquivo está no PC), a lista é só para ver. */
  abrir?: (anexo: AnexoDaTask) => void;
}

/** O que a tela redesenhada precisa lembrar, pelo endereço do item de origem. */
const abertos = new Set<string>();
const buscando = new Set<string>();
const tentados = new Set<string>();

export function cartaoAnexosDaTask(v: VisaoTask, acoes: AcoesDosAnexos): HTMLElement | null {
  const { origem, etapa } = v.task;
  if (!origem) return null;
  const chave = `${v.task.id} ${origem.url}`;

  const buscar = async () => {
    if (buscando.has(chave)) return;
    buscando.add(chave);
    tentados.add(chave);
    trocarCartao(v.anexos);
    const novos = await acoes.carregar();
    buscando.delete(chave);
    trocarCartao(novos ?? v.anexos);
  };
  // O cartão na tela pode já ser outro, de um redesenho no meio da busca, ou o de outra task.
  const trocarCartao = (anexos: AnexosDaTask) => {
    const atual = document.getElementById("cartao-anexos");
    if (atual?.dataset["de"] === chave) atual.replaceWith(cartaoAnexosDaTask({ ...v, anexos }, acoes)!);
  };

  const { arquivos, faltam, buscados_em } = v.anexos;
  const ocupado = buscando.has(chave);
  if (etapa === "especificar" && !buscados_em && !tentados.has(chave)) queueMicrotask(() => void buscar());

  const situacao = ocupado ? t("buscando…") : buscados_em ? String(arquivos.length) : t("ainda não buscados");
  const el: HTMLDetailsElement = h(
    "details",
    { id: "cartao-anexos", class: "cartao anexos-da-task", "data-de": chave, open: abertos.has(chave), ontoggle: () => (el.open ? abertos.add(chave) : abertos.delete(chave)) },
    h(
      "summary",
      null,
      origem.origem === "jira" ? t("Anexos do Jira") : t("Anexos do GitHub"),
      h("span", { class: "suave-texto" }, ` · ${situacao}`),
      faltam.length ? h("span", { class: "selo aviso" }, faltam.length === 1 ? t("1 não veio") : t("{n} não vieram", { n: faltam.length })) : null,
    ),
    arquivos.length || faltam.length
      ? h(
          "ul",
          { class: "lista" },
          arquivos.map((a) => linha(a, acoes.abrir)),
          faltam.map((f) => h("li", null, h("div", null, h("span", { class: "mono" }, f.nome), h("div", { class: "pequeno-texto" }, traduzir(f.motivo))))),
        )
      : null,
    h(
      "div",
      { class: "cartao-topo" },
      h("span", { class: "pequeno-texto" }, buscados_em ? t("Buscados em {data}. Os agentes leem os que ajudam.", { data: dataCurta(buscados_em) }) : t("Os arquivos ficam na pasta da task, e os agentes leem os que ajudam.")),
      h("button", { class: "botao secundario pequeno", disabled: ocupado, onclick: () => void buscar() }, buscados_em ? t("Buscar de novo") : t("Buscar anexos")),
    ),
  );
  return el;
}

function linha(a: AnexoDaTask, abrir: AcoesDosAnexos["abrir"]): HTMLElement {
  return h(
    "li",
    null,
    h("div", null, h("span", { class: "mono" }, a.nome), a.legivel ? null : h("div", { class: "pequeno-texto" }, t("Só para você: os agentes não leem este formato."))),
    h("div", { class: "botoes" }, h("span", { class: "pequeno-texto" }, tamanho(a.bytes)), abrir ? h("button", { class: "botao fantasma pequeno", onclick: () => abrir(a) }, t("Abrir")) : null),
  );
}
