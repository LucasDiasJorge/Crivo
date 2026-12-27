/**
 * A Visão geral de um projeto ou de um workspace, em uma coluna só: os números,
 * as tasks, a Entrada, os projetos (num workspace) e os arquivos que os agentes
 * leem (CLAUDE.md e afins). Na primeira vez, preparar a .memoria.
 *
 * Sem cartões: cada seção é um título e uma lista, e a linha inteira abre o item.
 * O visual está em ui/styles/visao.css.
 */

import { abrirArquivo } from "../acoes/projeto.js";
import { novaTask } from "../acoes/task.js";
import { cartaoConfigIlegivel } from "../componentes/config-ilegivel.js";
import { secaoCopias } from "../componentes/copias.js";
import { secaoEntrada } from "../componentes/entrada.js";
import { menuDoWorkspace, secaoProjetos } from "../componentes/workspaces.js";
import { h } from "../dom.js";
import { estado } from "../estado.js";
import { t, traduzir } from "../i18n.js";
import { ETAPAS } from "../nomes.js";
import type { ResumoProjeto } from "../tipos.js";
import { cartaoMemoriaNoGit, cartaoPreparar } from "./projeto/avisos.js";
import { juntarTasks, numeros, secaoTasks } from "./projeto/tasks.js";

export function desenharProjeto(): HTMLElement {
  const p = estado.projeto;
  if (!p) return h("div");
  const w = p.workspace;
  const tasks = juntarTasks(p);

  return h(
    "div",
    { class: "pagina visao" },
    h(
      "header",
      { class: "visao-topo" },
      h(
        "div",
        { class: "visao-nome" },
        h("h1", null, p.nome),
        h(
          "div",
          { class: "visao-local" },
          h("span", { class: "mono", title: p.pasta }, p.pasta),
          w ? null : h("span", null, p.branch ? t("branch {branch}", { branch: p.branch }) : t("fora do Git")),
        ),
      ),
      h(
        "div",
        { class: "botoes" },
        w ? menuDoWorkspace(p, w) : null,
        p.preparado ? h("button", { class: "botao primario", onclick: novaTask }, t("Nova task")) : null,
      ),
    ),
    p.config_ilegivel ? cartaoConfigIlegivel(p.config_ilegivel) : null,
    p.memoria_no_git.length ? cartaoMemoriaNoGit(p) : null,
    p.preparado ? null : cartaoPreparar(p),
    tasks.length ? numeros(p, tasks) : null,
    p.preparado || tasks.length ? secaoTasks(p.pasta, tasks) : null,
    p.preparado && !tasks.length ? comoFunciona() : null,
    p.preparado ? secaoEntrada() : null,
    w ? secaoProjetos(p, w) : null,
    secaoContexto(p),
    // A cópia é do disco do PC onde o projeto está.
    p.preparado && !estado.outroPc ? secaoCopias(p.pasta) : null,
  );
}

function secaoContexto(p: ResumoProjeto): HTMLElement {
  return h(
    "section",
    { class: "secao" },
    h(
      "div",
      { class: "secao-topo" },
      h(
        "h2",
        {
          title: p.workspace
            ? t("O que vale para todos os projetos, em toda task deles. Os agentes também leem o CLAUDE.md de cada projeto.")
            : t("O que a IA lê sobre o projeto. O Claude Code carrega o CLAUDE.md sozinho em toda execução: mantenha-o curto."),
        },
        t("Contexto dos agentes"),
      ),
    ),
    h(
      "ul",
      { class: "linhas" },
      p.arquivos_contexto.map((a) =>
        h(
          "li",
          null,
          h(
            "button",
            { class: "linha linha-arquivo", disabled: !a.existe, onclick: () => abrirArquivo(a.caminho) },
            h("span", { class: "mono" }, a.caminho),
            h("span", { class: "detalhe" }, traduzir(a.descricao)),
            h("span", { class: "valor" }, a.existe ? t("{linhas} linhas", { linhas: a.linhas }) : t("não existe")),
          ),
        ),
      ),
    ),
  );
}

/** As etapas, para quem ainda não criou nenhuma task (depois, isso está no guia). */
function comoFunciona(): HTMLElement {
  const resumo: Record<string, string> = {
    especificar:
      t("O Entrevistador pergunta o que falta no escopo e você escreve a spec (o Especificador ajuda). Gate: objetivo, critérios testáveis, sem perguntas abertas."),
    planejar:
      t("O Planejador propõe arquivos e como testar cada critério. Gate: todo critério coberto e o seu aprovo."),
    implementar:
      t("O Desenvolvedor implementa. Gate: o comando de teste do projeto passa, rodado pelo app."),
    revisar:
      t("O Revisor lê o diff contra a spec, o CLAUDE.md e as decisões. Gate: nada bloqueante e nota mínima."),
    qa: t("O QA testa cada critério e devolve a tabela de evidências. Gate: todos passaram, no código atual."),
    concluida:
      t("Você commita. Se quiser, grava decisões e aprendizados na memória do projeto."),
  };
  return h(
    "section",
    { class: "secao" },
    h("div", { class: "secao-topo" }, h("h2", null, t("Como uma task anda"))),
    h("ol", { class: "linhas" }, ETAPAS.map((e) => h("li", { class: "linha linha-etapa" }, h("span", { class: "titulo" }, e.nome), h("span", { class: "detalhe" }, resumo[e.id])))),
  );
}
