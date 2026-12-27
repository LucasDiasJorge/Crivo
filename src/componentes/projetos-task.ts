/**
 * Os projetos de uma task (task que mexe em mais de um projeto).
 *
 * - A barra, logo abaixo das etapas: o principal e os outros, com a branch e o
 *   papel de cada um. Do QA em diante, o que mudou em cada um. Numa
 *   task de workspace não há principal: só os projetos dele.
 * - O diálogo "Projetos da task": incluir um projeto (dos recentes ou outra
 *   pasta), dizer o papel dele, tirar.
 *
 * O que isso muda no fluxo está em src-tauri/src/multiprojeto.rs.
 */

import { abrirTask } from "../acoes.js";
import { api } from "../api.js";
import { h, porId, trocar } from "../dom.js";
import { estado, noWorkspace, pastaAtual } from "../estado.js";
import type { VisaoTask } from "../tipos.js";
import { avisar, avisarErro } from "./avisos.js";
import { editorDeProjetos } from "./lista-projetos.js";
import { listaDeArquivos } from "./mudancas.js";
import { t } from "../i18n.js";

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
        noWorkspace() ? null : h("span", { class: "selo destaque", title: t("principal: onde a task mora") }, principal),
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
    oQueMudou(v),
  );
}

/** Em Implementar e Revisar, o cartão "Mudanças no código" já mostra todos os projetos. */
function oQueMudou(v: VisaoTask): HTMLElement | null {
  const arquivos = v.mudancas?.arquivos ?? [];
  if (!v.projetos.length || !arquivos.length || ["implementar", "revisar"].includes(v.task.etapa)) return null;
  return h("details", null, h("summary", null, t("O que mudou em cada projeto")), listaDeArquivos(v, arquivos, true));
}

async function abrirDialogo(v: VisaoTask): Promise<void> {
  const dialogo = porId<HTMLDialogElement>("dialogo");
  const recentes = await api.projetosRecentes().catch(() => [] as string[]);
  // Num workspace, primeiro os projetos dele.
  const doWorkspace = estado.projeto?.workspace?.projetos.filter((p) => p.existe).map((p) => p.pasta) ?? [];
  const editor = editorDeProjetos({
    inicial: v.task.projetos,
    sugestoes: [...new Set([...doWorkspace, ...recentes])].filter((p) => p !== pastaAtual()),
    vazio: noWorkspace() ? t("Nenhum projeto ainda. Inclua ao menos um.") : t("Só o projeto principal."),
    dicaPapel: t("Papel na task (ex.: API do backend)"),
  });

  const salvar = async () => {
    try {
      await api.definirProjetosDaTask(pastaAtual(), v.task.id, editor.lista().filter((p) => p.pasta.trim()));
      dialogo.close();
      avisar(t("Projetos da task salvos."));
      await abrirTask(v.task.id);
    } catch (erro) {
      avisarErro(erro);
    }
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
        t("Quando a task mexe em mais de um projeto (ex.: a API e o app). Todos os agentes recebem acesso a eles, as decisões de cada um e o pedido de manter os contratos coerentes; o diff, a verificação e os gates cobrem todos."),
      ),
      editor.elemento,
      h(
        "div",
        { class: "botoes", style: "justify-content:flex-end" },
        h("button", { type: "button", class: "botao secundario", onclick: () => dialogo.close() }, t("Cancelar")),
        h("button", { type: "submit", class: "botao primario" }, t("Salvar")),
      ),
    ),
  );
  dialogo.showModal();
}
