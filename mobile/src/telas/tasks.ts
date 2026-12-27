/** O projeto aberto no celular: as tasks, a Entrada (Jira e GitHub) e o resumo das análises. */

import { tentar } from "../../../src/componentes/avisos.js";
import { perguntar } from "../../../src/componentes/dialogo.js";
import { filtroDeTags } from "../../../src/componentes/tags.js";
import { dataCurta, h } from "../../../src/dom.js";
import { t } from "../../../src/i18n.js";
import { nomeEtapa } from "../../../src/nomes.js";
import type { ItemDaEntrada, ResumoProjeto, VisaoAnalises, VisaoTask } from "../../../src/tipos.js";
import { pc } from "../api.js";
import { definir, estado, pasta } from "../estado.js";
import { linhaDeAbrir } from "./projetos.js";

/** Mostrar as concluídas? (Igual à barra lateral do PC.) */
let verConcluidas = false;

/** Abre a task que a chamada devolver. */
const irPara = (chamada: () => Promise<VisaoTask>) => tentar(async () => definir({ visao: await chamada(), tela: "task" }));
const abrirTask = (id: string) => irPara(() => pc.abrirTask(pasta(), id));

export function telaTasks(): HTMLElement {
  const projeto = estado.projeto;
  if (!projeto) return h("div");
  const nova = async () => {
    const titulo = await perguntar({ titulo: t("Nova task"), campo: t("Título"), confirmar: t("Criar") });
    if (titulo) await irPara(() => pc.criarTask(pasta(), titulo));
  };
  const { fileira, tasks } = filtroDeTags(projeto.pasta, projeto.tasks, () => definir({}));
  const ativas = tasks.filter((item) => item.etapa !== "concluida");
  const concluidas = tasks.filter((item) => item.etapa === "concluida");
  const linha = (item: ResumoProjeto["tasks"][number]) =>
    h(
      "li",
      null,
      h(
        "button",
        { class: "item-toque", onclick: () => abrirTask(item.id) },
        h("span", { class: "nome" }, item.titulo),
        item.perguntas ? h("span", { class: "conta-perguntas", title: t("{perguntas} pergunta(s) esperando você", { perguntas: item.perguntas }) }, String(item.perguntas)) : null,
        h("span", { class: "etapa-mini" }, nomeEtapa(item.etapa)),
      ),
    );

  const entrada = h("div");
  const analises = h("div");
  void desenharEntrada(entrada, projeto);
  void desenharAnalises(analises, projeto);

  return h(
    "div",
    { class: "coluna" },
    h(
      "section",
      { class: "cartao" },
      h("div", { class: "cartao-topo" }, h("span", { class: "rotulo" }, t("Tasks")), h("button", { class: "botao secundario pequeno", onclick: nova }, t("+ nova"))),
      fileira,
      h(
        "ul",
        { class: "lista lista-toque" },
        ativas.length ? ativas.map(linha) : h("li", { class: "vazio" }, t("Nenhuma task em andamento.")),
        concluidas.length
          ? h(
              "li",
              null,
              h(
                "button",
                {
                  class: `lateral-concluidas ${verConcluidas ? "aberto" : ""}`,
                  onclick: () => {
                    verConcluidas = !verConcluidas;
                    definir({});
                  },
                },
                t("{v} Concluídas ({length})", { v: verConcluidas ? "▾" : "▸", length: concluidas.length }),
              ),
            )
          : null,
        verConcluidas ? concluidas.map(linha) : null,
      ),
    ),
    entrada,
    cartaoEscopo(projeto),
    analises,
  );
}

/** Num workspace, os projetos dele; num projeto, os workspaces de que faz parte. */
function cartaoEscopo(projeto: ResumoProjeto): HTMLElement | null {
  const itens = projeto.workspace
    ? projeto.workspace.projetos.filter((m) => m.existe).map((m) => linhaDeAbrir(m.pasta, m.nome, m.papel))
    : projeto.workspaces.map((w) => linhaDeAbrir(w.pasta, w.nome, ""));
  if (!itens.length) return null;
  return h(
    "section",
    { class: "cartao" },
    h("span", { class: "rotulo" }, projeto.workspace ? t("Projetos do workspace") : t("Workspaces deste projeto")),
    h("ul", { class: "lista lista-toque" }, itens),
  );
}

/** A Entrada (Jira/GitHub) deste projeto, se tiver fontes configuradas. */
async function desenharEntrada(alvo: HTMLElement, projeto: ResumoProjeto): Promise<void> {
  try {
    const v = await pc.lerEntrada(projeto.pasta);
    if (v.pasta !== projeto.pasta || !v.configurada) return;
    const item = (i: ItemDaEntrada) =>
      h(
        "li",
        { class: "item-entrada" },
        h(
          "div",
          null,
          h(
            "div",
            { class: "botoes" },
            h("span", { class: `selo ${i.origem === "jira" ? "destaque" : ""}` }, i.origem === "jira" ? t("Jira") : t("GitHub")),
            h("strong", { class: "mono" }, i.chave),
            i.mudou ? h("span", { class: "selo aviso" }, t("mudou")) : null,
          ),
          h("div", null, i.titulo),
          h("div", { class: "pequeno-texto" }, [i.estado, i.responsavel].filter(Boolean).join(" · ")),
        ),
        i.task_id
          ? h("button", { class: "botao fantasma pequeno", onclick: () => abrirTask(i.task_id!) }, t("Abrir"))
          : h("button", { class: "botao secundario pequeno", onclick: () => irPara(() => pc.criarTaskDeItem(projeto.pasta, i)) }, t("Criar task")),
      );
    alvo.replaceWith(
      h(
        "section",
        { class: "cartao" },
        h("div", { class: "cartao-topo" }, h("span", { class: "rotulo" }, t("Entrada · Jira e GitHub")), v.atualizado_em ? h("span", { class: "pequeno-texto" }, dataCurta(v.atualizado_em)) : null),
        v.itens.length ? h("ul", { class: "lista" }, v.itens.map(item)) : h("p", { class: "vazio" }, t("Nada na Entrada.")),
      ),
    );
  } catch {
    // Sem Entrada: nada a mostrar.
  }
}

/** O resumo do harness e das regras de negócio (gerados no PC). */
async function desenharAnalises(alvo: HTMLElement, projeto: ResumoProjeto): Promise<void> {
  let v: VisaoAnalises;
  try {
    v = await pc.lerAnalises(projeto.pasta);
  } catch {
    return;
  }
  if (!v.harness && !v.regras) return;
  alvo.replaceWith(
    h(
      "section",
      { class: "cartao" },
      h("span", { class: "rotulo" }, t("Harness e regras de negócio")),
      v.regras
        ? h(
            "div",
            null,
            h("strong", null, v.regras.titulo),
            h("div", { class: "pequeno-texto" }, t("{fluxos} fluxos · {regras} regras · {atencao_alta} riscos altos · {v}", { fluxos: v.regras.fluxos, regras: v.regras.regras, atencao_alta: v.regras.atencao_alta, v: dataCurta(v.regras.em) })),
          )
        : null,
      v.harness
        ? h("div", { class: "pequeno-texto" }, v.harness.aplicado_em ? t("Harness aplicado em {v}", { v: dataCurta(v.harness.aplicado_em) }) : t("Harness gerado, ainda não aplicado (aplique no PC)."))
        : null,
    ),
  );
}
