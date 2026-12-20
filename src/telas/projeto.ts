/**
 * Visão do projeto: preparar a .memoria (na primeira vez), as tasks e os
 * arquivos de contexto que os agentes leem (CLAUDE.md e afins).
 */

import {
  abrirArquivo,
  abrirProjeto,
  abrirTask,
  novaTask,
  prepararProjeto,
} from "../acoes.js";
import { avisar, avisarErro } from "../componentes/avisos.js";
import { custo, dataCurta, h } from "../dom.js";
import { estado } from "../estado.js";
import type { ResumoProjeto } from "../tipos.js";
import { ETAPAS, nomeEtapa } from "../tipos.js";
import { cartaoEntrada } from "./integracoes.js";

export function desenharProjeto(): HTMLElement {
  const p = estado.projeto;
  if (!p) return h("div");

  return h(
    "div",
    { class: "pagina" },
    h(
      "header",
      { class: "cabecalho" },
      h("span", { class: "rotulo" }, "Projeto"),
      h("h1", null, p.nome),
      h(
        "div",
        { class: "meta" },
        h("span", { class: "mono" }, p.pasta),
        p.branch
          ? h("span", null, `branch ${p.branch}`)
          : h("span", null, "fora do Git"),
        h("span", null, `${p.decisoes} decisão(ões) registrada(s)`),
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
        p.preparado ? cartaoTasks(p) : null,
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
 * rastreia, e o app não escreve no Git (só lê): quem roda o comando é você.
 */
function cartaoMemoriaNoGit(p: ResumoProjeto): HTMLElement {
  const comando = "git rm -r --cached .memoria";
  const copiar = async () => {
    try {
      await navigator.clipboard.writeText(comando);
      avisar("Comando copiado.");
    } catch (erro) {
      avisarErro(erro);
    }
  };
  const n = p.memoria_no_git.length;
  return h(
    "section",
    { class: "cartao atencao", style: "margin-bottom:24px" },
    h("h2", null, "A .memoria está no Git"),
    h(
      "p",
      { class: "suave-texto" },
      `${n} arquivo(s) da .memoria já estão no repositório, de antes do .gitignore. Ele impede arquivos novos, mas não tira os que o Git já rastreia. No terminal do projeto, rode:`,
    ),
    h("div", { class: "botoes" }, h("code", { class: "mono" }, comando), h("button", { class: "botao secundario pequeno", onclick: copiar }, "Copiar")),
    h("p", { class: "suave-texto" }, "Depois, commite. Os arquivos continuam no seu disco; só saem do Git."),
    h(
      "details",
      null,
      h("summary", null, "Ver os arquivos"),
      h("ul", { class: "mono" }, p.memoria_no_git.slice(0, 20).map((a) => h("li", null, a)), n > 20 ? h("li", null, `… e mais ${n - 20}`) : null),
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
    h("h2", null, "Preparar este projeto"),
    h(
      "p",
      { class: "suave-texto" },
      "O Crivo guarda tudo dentro do projeto, em .memoria/, que fica sempre fora do Git (o .gitignore lá dentro cuida disso). Nada é sobrescrito. Vai criar:",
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
        ? "CLAUDE.md já existe (fica como está)"
        : "Criar também um CLAUDE.md enxuto (regras do projeto para a IA)",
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
        "Preparar",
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
      h("h2", null, "Tasks"),
      h("button", { class: "botao primario", onclick: novaTask }, "Nova task"),
    ),
    p.tasks.length
      ? h(
          "ul",
          { class: "lista" },
          p.tasks.map((t) =>
            h(
              "li",
              null,
              h(
                "div",
                null,
                h("strong", null, t.titulo),
                h(
                  "div",
                  { class: "pequeno-texto" },
                  `${t.id} · criada ${dataCurta(t.criada_em)} · ${custo(t.custo_usd)}`,
                ),
              ),
              h(
                "div",
                { class: "botoes" },
                h(
                  "span",
                  {
                    class: `selo ${t.etapa === "concluida" ? "ok" : "destaque"}`,
                  },
                  nomeEtapa(t.etapa),
                ),
                h(
                  "button",
                  {
                    class: "botao secundario pequeno",
                    onclick: () => abrirTask(t.id),
                  },
                  "Abrir",
                ),
              ),
            ),
          ),
        )
      : h(
          "p",
          { class: "vazio" },
          "Nenhuma task. Comece por uma pequena e real.",
        ),
  );
}

function cartaoContexto(p: ResumoProjeto): HTMLElement {
  return h(
    "section",
    { class: "cartao" },
    h("h2", null, "Contexto dos agentes"),
    h(
      "p",
      { class: "pequeno-texto" },
      "O que a IA lê sobre o projeto. O Claude Code carrega o CLAUDE.md sozinho em toda execução: mantenha-o curto.",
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
            h("div", { class: "pequeno-texto" }, a.descricao),
          ),
          a.existe
            ? h(
                "div",
                { class: "botoes" },
                h("span", { class: "pequeno-texto" }, `${a.linhas} linhas`),
                h(
                  "button",
                  {
                    class: "botao fantasma pequeno",
                    onclick: () => abrirArquivo(a.caminho),
                  },
                  "Abrir",
                ),
              )
            : h("span", { class: "selo" }, "não existe"),
        ),
      ),
    ),
  );
}

function cartaoComoFunciona(): HTMLElement {
  const resumo: Record<string, string> = {
    especificar:
      "Você escreve a spec (o Especificador ajuda). Gate: objetivo, critérios testáveis, sem perguntas abertas.",
    planejar:
      "O Planejador propõe arquivos e como testar cada critério. Gate: todo critério coberto e o seu aprovo.",
    implementar:
      "O Desenvolvedor implementa. Gate: o comando de teste do projeto passa, rodado pelo app.",
    revisar:
      "O Revisor lê o diff contra a spec, o CLAUDE.md e as decisões. Gate: nada bloqueante e nota mínima.",
    qa: "O QA testa cada critério e devolve a tabela de evidências. Gate: todos passaram, no código atual.",
    concluida:
      "Você commita. Se quiser, grava decisões e aprendizados na memória do projeto.",
  };
  return h(
    "section",
    { class: "cartao suave" },
    h("span", { class: "rotulo" }, "Como uma task anda"),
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
    h("h2", null, "Tasks de outros projetos"),
    h(
      "p",
      { class: "pequeno-texto" },
      "Tasks que moram em outro projeto e também mexem neste. A spec, o plano e os contratos delas estão lá.",
    ),
    h(
      "ul",
      { class: "lista" },
      p.tasks_de_outros.map((t) =>
        h(
          "li",
          null,
          h(
            "div",
            null,
            h("strong", null, t.titulo),
            h(
              "div",
              { class: "pequeno-texto" },
              `${t.projeto_nome} · ${t.id}${t.papel ? ` · aqui: ${t.papel}` : ""}`,
            ),
          ),
          h(
            "div",
            { class: "botoes" },
            h("span", { class: "selo" }, nomeEtapa(t.etapa)),
            h(
              "button",
              {
                class: "botao secundario pequeno",
                onclick: () => abrir(t.projeto_pasta, t.id),
              },
              "Abrir",
            ),
          ),
        ),
      ),
    ),
  );
}
