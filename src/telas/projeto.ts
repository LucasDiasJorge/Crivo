/**
 * Visão do projeto: preparar a .memoria (na primeira vez), as tasks e os
 * arquivos de contexto que os agentes leem (CLAUDE.md e afins).
 *
 * Um workspace usa esta mesma tela, com os projetos dele no lugar da branch.
 */

import {
  abrirArquivo,
  abrirProjeto,
  abrirTask,
  apagarTask,
  novaTask,
  prepararProjeto,
} from "../acoes.js";
import { botaoAtualizar } from "../componentes/atualizar-git.js";
import { avisar, avisarErro } from "../componentes/avisos.js";
import { icone } from "../componentes/icones.js";
import { cartaoProjetosDoWorkspace, cartaoTasksDosProjetos } from "../componentes/workspaces.js";
import { custo, dataCurta, h } from "../dom.js";
import { estado, rotuloDoEscopo } from "../estado.js";
import type { ResumoProjeto } from "../tipos.js";
import { ETAPAS, nomeEtapa } from "../tipos.js";
import { cartaoEntrada } from "./integracoes.js";
import { t, traduzir } from "../i18n.js";

export function desenharProjeto(): HTMLElement {
  const p = estado.projeto;
  if (!p) return h("div");
  const w = p.workspace;

  return h(
    "div",
    { class: "pagina" },
    h(
      "header",
      { class: "cabecalho" },
      h("span", { class: "rotulo" }, rotuloDoEscopo()),
      h("h1", null, p.nome),
      h(
        "div",
        { class: "meta" },
        h("span", { class: "mono" }, p.pasta),
        w
          ? h("span", null, t("{n} projeto(s)", { n: w.projetos.length }))
          : p.branch
            ? h("span", null, t("branch {branch}", { branch: p.branch }))
            : h("span", null, t("fora do Git")),
        h("span", null, t("{decisoes} decisão(ões) registrada(s)", { decisoes: p.decisoes })),
        w ? null : botaoAtualizar(),
      ),
    ),
    p.memoria_no_git.length ? cartaoMemoriaNoGit(p) : null,
    p.preparado ? null : cartaoPreparar(p),
    h(
      "div",
      { class: "grade-2" },
      h(
        "div",
        { class: "coluna" },
        w ? cartaoProjetosDoWorkspace(p, w) : null,
        p.preparado ? cartaoTasks(p) : null,
        w ? cartaoTasksDosProjetos(w) : null,
        p.preparado ? cartaoEntrada() : null,
        cartaoComoFunciona(),
      ),
      h(
        "div",
        { class: "coluna" },
        p.tasks_de_outros.length ? cartaoDeOutros(p) : null,
        cartaoContexto(p),
      ),
    ),
  );
}

/**
 * Aviso: a .memoria deve ficar fora do Git, mas há arquivos dela já commitados
 * (de antes do .memoria/.gitignore). O .gitignore não tira o que o Git já
 * rastreia, e isso o app não faz por você: quem roda o comando é você.
 */
function cartaoMemoriaNoGit(p: ResumoProjeto): HTMLElement {
  const comando = t("git rm -r --cached .memoria");
  const copiar = async () => {
    try {
      await navigator.clipboard.writeText(comando);
      avisar(t("Comando copiado."));
    } catch (erro) {
      avisarErro(erro);
    }
  };
  const n = p.memoria_no_git.length;
  return h(
    "section",
    { class: "cartao atencao", style: "margin-bottom:24px" },
    h("h2", null, t("A .memoria está no Git")),
    h(
      "p",
      { class: "suave-texto" },
      t("{n} arquivo(s) da .memoria já estão no repositório, de antes do .gitignore. Ele impede arquivos novos, mas não tira os que o Git já rastreia. No terminal do projeto, rode:", { n }),
    ),
    h("div", { class: "botoes" }, h("code", { class: "mono" }, comando), h("button", { class: "botao secundario pequeno", onclick: copiar }, t("Copiar"))),
    h("p", { class: "suave-texto" }, t("Depois, commite. Os arquivos continuam no seu disco; só saem do Git.")),
    h(
      "details",
      null,
      h("summary", null, t("Ver os arquivos")),
      h("ul", { class: "mono" }, p.memoria_no_git.slice(0, 20).map((a) => h("li", null, a)), n > 20 ? h("li", null, t("… e mais {v}", { v: n - 20 })) : null),
    ),
  );
}

function cartaoPreparar(p: ResumoProjeto): HTMLElement {
  const temClaudeMd = p.arquivos_contexto.some(
    (a) => a.caminho === "CLAUDE.md" && a.existe,
  );
  const marcar = h("input", {
    type: "checkbox",
    checked: !temClaudeMd,
    disabled: temClaudeMd,
  });
  return h(
    "section",
    { class: "cartao destaque", style: "margin-bottom:24px" },
    h("h2", null, t("Preparar este projeto")),
    h(
      "p",
      { class: "suave-texto" },
      t("O Crivo guarda tudo dentro do projeto, em .memoria/, que fica sempre fora do Git (o .gitignore lá dentro cuida disso). Nada é sobrescrito. Vai criar:"),
    ),
    h(
      "ul",
      { class: "mono" },
      p.a_criar.filter((c) => c !== "CLAUDE.md").map((c) => h("li", null, c)),
    ),
    h(
      "label",
      { class: "marcar" },
      marcar,
      temClaudeMd
        ? t("CLAUDE.md já existe (fica como está)")
        : t("Criar também um CLAUDE.md enxuto (regras do projeto para a IA)"),
    ),
    h(
      "div",
      { class: "botoes" },
      h(
        "button",
        {
          class: "botao primario",
          onclick: () => prepararProjeto(marcar.checked),
        },
        t("Preparar"),
      ),
    ),
  );
}

function cartaoTasks(p: ResumoProjeto): HTMLElement {
  return h(
    "section",
    { class: "cartao" },
    h(
      "div",
      { class: "cartao-topo" },
      h("h2", null, t("Tasks")),
      h("button", { class: "botao primario", onclick: novaTask }, t("Nova task")),
    ),
    p.tasks.length
      ? h(
          "ul",
          { class: "lista" },
          p.tasks.map((item) =>
            h(
              "li",
              null,
              h(
                "div",
                null,
                h("strong", null, item.titulo),
                h(
                  "div",
                  { class: "pequeno-texto" },
                  t("{id} · criada {v} · {custo}", { id: item.id, v: dataCurta(item.criada_em), custo: custo(item.custo_usd) }),
                ),
              ),
              h(
                "div",
                { class: "botoes" },
                item.perguntas ? h("span", { class: "selo aviso" }, t("{perguntas} pergunta(s)", { perguntas: item.perguntas })) : null,
                h(
                  "span",
                  {
                    class: `selo ${item.etapa === "concluida" ? "ok" : "destaque"}`,
                  },
                  nomeEtapa(item.etapa),
                ),
                h(
                  "button",
                  {
                    class: "botao secundario pequeno",
                    onclick: () => abrirTask(item.id),
                  },
                  t("Abrir"),
                ),
                h(
                  "button",
                  {
                    class: "botao fantasma pequeno excluir",
                    title: estado.executando ? t("Espere a execução terminar para excluir") : t("Excluir a task"),
                    "aria-label": t("Excluir a task {titulo}", { titulo: item.titulo }),
                    disabled: estado.executando !== null,
                    onclick: () => void apagarTask(item),
                  },
                  icone("lixeira", 16),
                ),
              ),
            ),
          ),
        )
      : h(
          "p",
          { class: "vazio" },
          t("Nenhuma task. Comece por uma pequena e real."),
        ),
  );
}

function cartaoContexto(p: ResumoProjeto): HTMLElement {
  return h(
    "section",
    { class: "cartao" },
    h("h2", null, t("Contexto dos agentes")),
    h(
      "p",
      { class: "pequeno-texto" },
      p.workspace
        ? t("O que vale para todos os projetos, em toda task deles. Os agentes também leem o CLAUDE.md de cada projeto.")
        : t("O que a IA lê sobre o projeto. O Claude Code carrega o CLAUDE.md sozinho em toda execução: mantenha-o curto."),
    ),
    h(
      "ul",
      { class: "lista" },
      p.arquivos_contexto.map((a) =>
        h(
          "li",
          null,
          h(
            "div",
            null,
            h("span", { class: "mono" }, a.caminho),
            h("div", { class: "pequeno-texto" }, traduzir(a.descricao)),
          ),
          a.existe
            ? h(
                "div",
                { class: "botoes" },
                h("span", { class: "pequeno-texto" }, t("{linhas} linhas", { linhas: a.linhas })),
                h(
                  "button",
                  {
                    class: "botao fantasma pequeno",
                    onclick: () => abrirArquivo(a.caminho),
                  },
                  t("Abrir"),
                ),
              )
            : h("span", { class: "selo" }, t("não existe")),
        ),
      ),
    ),
  );
}

function cartaoComoFunciona(): HTMLElement {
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
    { class: "cartao suave" },
    h("span", { class: "rotulo" }, t("Como uma task anda")),
    h(
      "ol",
      { class: "lista" },
      ETAPAS.map((e) =>
        h(
          "li",
          null,
          h(
            "div",
            null,
            h("strong", null, e.nome),
            h("div", { class: "pequeno-texto" }, resumo[e.id]),
          ),
        ),
      ),
    ),
  );
}

/** Tasks de outros projetos que também mexem neste (task com vários projetos). */
function cartaoDeOutros(p: ResumoProjeto): HTMLElement {
  const abrir = async (pasta: string, id: string) => {
    await abrirProjeto(pasta);
    await abrirTask(id);
  };
  return h(
    "section",
    { class: "cartao" },
    h("h2", null, t("Tasks de fora que mexem aqui")),
    h(
      "p",
      { class: "pequeno-texto" },
      t("Tasks que moram em outro projeto, ou em um workspace, e também mexem neste. A spec, o plano e os contratos delas estão lá."),
    ),
    h(
      "ul",
      { class: "lista" },
      p.tasks_de_outros.map((item) =>
        h(
          "li",
          null,
          h(
            "div",
            null,
            h("strong", null, item.titulo),
            h(
              "div",
              { class: "pequeno-texto" },
              `${item.projeto_nome} · ${item.id}${item.papel ? t(" · aqui: {papel}", { papel: item.papel }) : ""}`,
            ),
          ),
          h(
            "div",
            { class: "botoes" },
            h("span", { class: "selo" }, nomeEtapa(item.etapa)),
            h(
              "button",
              {
                class: "botao secundario pequeno",
                onclick: () => abrir(item.projeto_pasta, item.id),
              },
              t("Abrir"),
            ),
          ),
        ),
      ),
    ),
  );
}
