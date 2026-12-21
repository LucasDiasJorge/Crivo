/**
 * Os projetos de uma task (task que mexe em mais de um projeto).
 *
 * - A barra, logo abaixo das etapas: o principal e os outros, com a branch e o
 *   papel de cada um. Na Implementação em diante, o que mudou em cada um.
 * - O diálogo "Projetos da task": incluir um projeto (dos recentes ou outra
 *   pasta), dizer o papel dele, tirar.
 *
 * O que isso muda no fluxo está em src-tauri/src/multiprojeto.rs.
 */

import { abrirTask } from "../acoes.js";
import { api } from "../api.js";
import { h, porId, trocar } from "../dom.js";
import { estado, pastaAtual } from "../estado.js";
import type { ProjetoDaTask, VisaoTask } from "../tipos.js";
import { avisar, avisarErro } from "./avisos.js";
import { t } from "../i18n.js";

function nomeDaPasta(p: string): string {
  return p.split(/[\\/]/).filter(Boolean).pop() ?? p;
}

export function barraProjetos(v: VisaoTask): HTMLElement {
  const principal = estado.projeto?.nome ?? "";
  return h(
    "section",
    { class: "cartao suave", style: "padding:10px 14px;margin-bottom:var(--e4)" },
    h(
      "div",
      { class: "cartao-topo" },
      h(
        "div",
        { class: "botoes" },
        h("span", { class: "rotulo" }, t("Projetos")),
        h("span", { class: "selo destaque", title: t("principal: onde a task mora") }, principal),
        v.projetos.map((p) =>
          h(
            "span",
            { class: `selo ${p.existe ? "" : "erro"}`, title: `${p.pasta}${p.branch ? t(" · branch {branch}", { branch: p.branch }) : ""}` },
            p.papel ? `${p.nome} · ${p.papel}` : p.nome,
          ),
        ),
      ),
      h("button", { class: "botao fantasma pequeno", disabled: estado.executando !== null, onclick: () => void abrirDialogo(v) }, v.projetos.length ? t("Gerenciar") : t("+ outro projeto")),
    ),
    v.projetos.some((p) => p.diff_estatistica.trim())
      ? h(
          "details",
          null,
          h("summary", null, t("O que mudou nos outros projetos")),
          v.projetos.filter((p) => p.diff_estatistica.trim()).map((p) => h("div", null, h("strong", null, p.nome), h("pre", { class: "mono estatistica" }, p.diff_estatistica.trim()))),
        )
      : null,
  );
}

async function abrirDialogo(v: VisaoTask): Promise<void> {
  const dialogo = porId<HTMLDialogElement>("dialogo");
  // Rascunho da lista; só vai para o Rust no "Salvar".
  let lista: ProjetoDaTask[] = v.task.projetos.map((p) => ({ ...p }));
  const recentes = (await api.projetosRecentes().catch(() => [] as string[])).filter((p) => p !== pastaAtual());

  const salvar = async () => {
    try {
      await api.definirProjetosDaTask(pastaAtual(), v.task.id, lista.filter((p) => p.pasta.trim()));
      dialogo.close();
      avisar(t("Projetos da task salvos."));
      await abrirTask(v.task.id);
    } catch (erro) {
      avisarErro(erro);
    }
  };

  const desenhar = () => {
    const escolha = h(
      "select",
      null,
      h("option", { value: "" }, t("Escolha um projeto recente…")),
      recentes.filter((r) => !lista.some((p) => p.pasta === r)).map((r) => h("option", { value: r }, nomeDaPasta(r))),
    );
    const incluir = (pasta: string | null) => {
      if (!pasta) return;
      lista = [...lista, { pasta, papel: "" }];
      desenhar();
    };
    trocar(
      dialogo,
      h(
        "form",
        { method: "dialog", onsubmit: (e: Event) => (e.preventDefault(), void salvar()) },
        h("h2", null, t("Projetos da task")),
        h(
          "p",
          { class: "suave-texto" },
          t("Quando a task mexe em mais de um projeto (ex.: a API e o app). Todos os funcionários recebem acesso a eles, as decisões de cada um e o pedido de manter os contratos coerentes; o diff, a verificação e os gates cobrem todos."),
        ),
        lista.length
          ? h(
              "ul",
              { class: "lista" },
              lista.map((p, i) =>
                h(
                  "li",
                  null,
                  h(
                    "div",
                    { class: "campo", style: "flex:1" },
                    h("strong", null, nomeDaPasta(p.pasta)),
                    h("span", { class: "pequeno-texto mono" }, p.pasta),
                    h("input", {
                      type: "text",
                      value: p.papel,
                      placeholder: t("Papel na task (ex.: API do backend)"),
                      oninput: (e: Event) => (lista[i].papel = (e.target as HTMLInputElement).value),
                    }),
                  ),
                  h("button", { type: "button", class: "botao fantasma pequeno", onclick: () => ((lista = lista.filter((_, j) => j !== i)), desenhar()) }, t("Tirar")),
                ),
              ),
            )
          : h("p", { class: "vazio" }, t("Só o projeto principal.")),
        h(
          "div",
          { class: "botoes" },
          escolha,
          h("button", { type: "button", class: "botao secundario pequeno", onclick: () => incluir(escolha.value) }, t("Incluir")),
          h("button", { type: "button", class: "botao fantasma pequeno", onclick: async () => incluir(await api.escolherPasta().catch(() => null)) }, t("Outra pasta…")),
        ),
        h(
          "div",
          { class: "botoes", style: "justify-content:flex-end" },
          h("button", { type: "button", class: "botao secundario", onclick: () => dialogo.close() }, t("Cancelar")),
          h("button", { type: "submit", class: "botao primario" }, t("Salvar")),
        ),
      ),
    );
  };
  desenhar();
  dialogo.showModal();
}
