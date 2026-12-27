/**
 * O código da task: a branch dela e, se você quiser, uma cópia do código só dela
 * (um `git worktree`), para duas tasks andarem sem uma pisar na outra.
 *
 * É o único lugar em que o Crivo escreve no seu Git além de atualizar a principal, e
 * só com um clique seu. Commit, push e PR continuam com você. O lado do Rust: copia.rs.
 */

import { criarBranch, criarCopia, tirarCopia } from "../acoes/codigo.js";
import { h, porId, trocar } from "../dom.js";
import { estado } from "../estado.js";
import type { CopiaDoCodigo, VisaoTask } from "../tipos.js";
import { t } from "../i18n.js";
import { caixa, campo, texto } from "./campos.js";
import { abrirFormulario } from "./dialogo.js";

/** Os selos e o botão do cabeçalho da task. */
export function codigoDaTask(v: VisaoTask): HTMLElement[] {
  const copia = v.task.copias[0];
  const temGit = v.branch !== null || v.projetos.some((p) => p.branch);
  // Na concluída, só resta tirar a cópia. Em outro PC, o Git é de lá.
  const mexe = temGit && !estado.outroPc && (v.task.etapa !== "concluida" || copia);
  return [
    v.branch ? h("span", null, t("branch {branch}", { branch: v.branch })) : null,
    copia ? h("span", { class: "selo destaque", title: v.task.copias.map((c) => c.pasta).join("\n") }, t("cópia do código")) : null,
    mexe ? h("button", { class: "botao fantasma pequeno", disabled: estado.executando !== null, onclick: () => abrir(v) }, copia ? t("Cópia do código…") : t("Criar branch…")) : null,
  ].filter((e) => e !== null);
}

const abrir = (v: VisaoTask) => (v.task.copias.length ? jaTemCopia(v.task.copias) : novaBranch(v));

function jaTemCopia(copias: CopiaDoCodigo[]): void {
  const dialogo = porId<HTMLDialogElement>("dialogo");
  trocar(
    dialogo,
    h(
      "div",
      { class: "coluna" },
      h("h2", null, t("A cópia do código desta task")),
      h("p", { class: "suave-texto" }, t("Os agentes, os testes e o diff desta task usam estas pastas. A sua pasta de sempre fica livre.")),
      h("ul", { class: "lista-simples" }, copias.map((c) => h("li", { class: "mono quebra" }, c.pasta))),
      h("p", { class: "pequeno-texto" }, t("Tirar a cópia apaga a pasta, e a branch {branch} fica com os commits dela. Com algo sem commit, o Git não deixa tirar.", { branch: copias[0].branch })),
      h(
        "div",
        { class: "botoes", style: "justify-content:flex-end" },
        h("button", { type: "button", class: "botao secundario", onclick: () => dialogo.close() }, t("Cancelar")),
        h("button", { type: "button", class: "botao perigo", onclick: () => (dialogo.close(), void tirarCopia()) }, t("Tirar a cópia")),
      ),
    ),
  );
  dialogo.showModal();
}

function novaBranch(v: VisaoTask): void {
  const base = v.branch_base || "main";
  let nome = v.branch_sugerida;
  let onde: "aqui" | "copia" = "aqui";
  let daPrincipal = v.branch !== base;
  const linhaPrincipal = caixa(t("Partir da {base}, e não da branch de agora", { base }), daPrincipal, (sim) => (daPrincipal = sim));
  const opcao = (valor: typeof onde, titulo: string, texto: string) =>
    h(
      "label",
      { class: "marcar" },
      h("input", { type: "radio", name: "onde", checked: valor === onde, onchange: () => ((onde = valor), (linhaPrincipal.hidden = valor === "copia")) }),
      h("span", null, titulo, h("span", { class: "pequeno-texto" }, texto)),
    );
  abrirFormulario({
    titulo: t("A branch da task"),
    corpo: [
      campo(t("Nome"), texto(nome, (valor) => (nome = valor), { required: true, spellcheck: "false" })),
      opcao("aqui", t("Na pasta do projeto"), t("Troca a branch da sua pasta. O que você tem sem commit vai junto; se houver conflito, nada muda.")),
      opcao("copia", t("Numa cópia do código, só desta task"), t("Uma pasta ao lado do projeto, a partir da {base}. Outra task pode andar na sua pasta sem uma atrapalhar a outra.", { base })),
      linhaPrincipal,
      h("p", { class: "pequeno-texto" }, t("Numa task com mais de um projeto, vale para todos. O Crivo não commita nem envia nada.")),
    ],
    enviar: t("Criar"),
    aoEnviar: () => void (onde === "copia" ? criarCopia(nome) : criarBranch(nome, daPrincipal)),
  });
}
