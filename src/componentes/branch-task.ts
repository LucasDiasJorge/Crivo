/**
 * O código da task: a branch dela e, se você quiser, uma cópia do código só dela
 * (um `git worktree`), para duas tasks andarem sem uma pisar na outra.
 *
 * É o único lugar em que o Crivo escreve no seu Git além de atualizar a principal, e
 * só com um clique seu. Commit, push e PR continuam com você. O lado do Rust: copia.rs.
 */

import { criarBranch, criarCopia, tirarCopia } from "../acoes.js";
import { h, porId, trocar } from "../dom.js";
import { estado } from "../estado.js";
import type { VisaoTask } from "../tipos.js";
import { t } from "../i18n.js";

/** Os selos e o botão do cabeçalho da task. */
export function codigoDaTask(v: VisaoTask): HTMLElement[] {
  const copia = v.task.copias?.[0];
  const temGit = v.branch !== null || v.projetos.some((p) => p.branch);
  // Na concluída, só resta tirar a cópia. Em outro PC, o Git é de lá.
  const mexe = temGit && !estado.outroPc && v.branch_sugerida !== undefined && (v.task.etapa !== "concluida" || copia);
  return [
    v.branch ? h("span", null, t("branch {branch}", { branch: v.branch })) : null,
    copia ? h("span", { class: "selo destaque", title: v.task.copias?.map((c) => c.pasta).join("\n") }, t("cópia do código")) : null,
    mexe ? h("button", { class: "botao fantasma pequeno", disabled: estado.executando !== null, onclick: () => abrir(v) }, copia ? t("Cópia do código…") : t("Criar branch…")) : null,
  ].filter((e) => e !== null);
}

function abrir(v: VisaoTask): void {
  const dialogo = porId<HTMLDialogElement>("dialogo");
  const fechar = h("button", { type: "button", class: "botao secundario", onclick: () => dialogo.close() }, t("Cancelar"));
  const copias = v.task.copias ?? [];
  trocar(dialogo, copias.length ? jaTemCopia(dialogo, copias, fechar) : novaBranch(dialogo, v, fechar));
  dialogo.showModal();
}

function jaTemCopia(dialogo: HTMLDialogElement, copias: NonNullable<VisaoTask["task"]["copias"]>, fechar: HTMLElement): HTMLElement {
  return h(
    "div",
    { class: "coluna" },
    h("h2", null, t("A cópia do código desta task")),
    h("p", { class: "suave-texto" }, t("Os agentes, os testes e o diff desta task usam estas pastas. A sua pasta de sempre fica livre.")),
    h("ul", { class: "lista-simples" }, copias.map((c) => h("li", { class: "mono quebra" }, c.pasta))),
    h("p", { class: "pequeno-texto" }, t("Tirar a cópia apaga a pasta, e a branch {branch} fica com os commits dela. Com algo sem commit, o Git não deixa tirar.", { branch: copias[0].branch })),
    h(
      "div",
      { class: "botoes", style: "justify-content:flex-end" },
      fechar,
      h("button", { type: "button", class: "botao perigo", onclick: () => (dialogo.close(), void tirarCopia()) }, t("Tirar a cópia")),
    ),
  );
}

function novaBranch(dialogo: HTMLDialogElement, v: VisaoTask, fechar: HTMLElement): HTMLElement {
  const base = v.branch_base || "main";
  const nome = h("input", { type: "text", value: v.branch_sugerida ?? "", required: true, spellcheck: "false" });
  let onde: "aqui" | "copia" = "aqui";
  const daPrincipal = h("input", { type: "checkbox", checked: v.branch !== base });
  const linhaPrincipal = h("label", { class: "opcao" }, daPrincipal, h("span", null, t("Partir da {base}, e não da branch de agora", { base })));
  const opcao = (valor: typeof onde, titulo: string, texto: string) =>
    h(
      "label",
      { class: "marcar" },
      h("input", { type: "radio", name: "onde", checked: valor === onde, onchange: () => ((onde = valor), (linhaPrincipal.hidden = valor === "copia")) }),
      h("span", null, titulo, h("span", { class: "pequeno-texto" }, texto)),
    );
  const criar = () => {
    dialogo.close();
    void (onde === "copia" ? criarCopia(nome.value) : criarBranch(nome.value, daPrincipal.checked));
  };
  return h(
    "form",
    { method: "dialog", onsubmit: (e: Event) => (e.preventDefault(), criar()) },
    h("h2", null, t("A branch da task")),
    h("label", { class: "campo" }, h("span", null, t("Nome")), nome),
    opcao("aqui", t("Na pasta do projeto"), t("Troca a branch da sua pasta. O que você tem sem commit vai junto; se houver conflito, nada muda.")),
    opcao("copia", t("Numa cópia do código, só desta task"), t("Uma pasta ao lado do projeto, a partir da {base}. Outra task pode andar na sua pasta sem uma atrapalhar a outra.", { base })),
    linhaPrincipal,
    h("p", { class: "pequeno-texto" }, t("Numa task com mais de um projeto, vale para todos. O Crivo não commita nem envia nada.")),
    h("div", { class: "botoes", style: "justify-content:flex-end" }, fechar, h("button", { type: "submit", class: "botao primario" }, t("Criar"))),
  );
}
