/**
 * A Visão geral de um projeto ou de um workspace, em uma coluna só: os números,
 * as tasks, a Entrada, os projetos (num workspace) e os arquivos que os agentes
 * leem (CLAUDE.md e afins). Na primeira vez, preparar a .memoria.
 *
 * Sem cartões: cada seção é um título e uma lista, e a linha inteira abre o item.
 * O visual está em ui/styles/visao.css.
 */

import {
  abrirArquivo,
  abrirProjeto,
  abrirTask,
  apagarTask,
  novaTask,
  prepararProjeto,
} from "../acoes.js";
import { avisar, avisarErro } from "../componentes/avisos.js";
import { cartaoConfigIlegivel } from "../componentes/config-ilegivel.js";
import { icone } from "../componentes/icones.js";
import { secaoCopias } from "../componentes/copias.js";
import { filtroDeTags } from "../componentes/tags.js";
import { menuDoWorkspace, secaoProjetos } from "../componentes/workspaces.js";
import { custoDaTask, dataCurta, dicaDoCusto, h } from "../dom.js";
import { definir, estado } from "../estado.js";
import type { Etapa, ItemTask, ResumoProjeto } from "../tipos.js";
import { ETAPAS, etapasDa, nomeEtapa } from "../tipos.js";
import { secaoEntrada } from "./integracoes.js";
import { t, traduzir } from "../i18n.js";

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

// --- As tasks ---------------------------------------------------------------------

/** Uma task na lista: as daqui e as de outros lugares que têm a ver com este projeto. */
interface TaskNaLista {
  id: string;
  titulo: string;
  etapa: Etapa;
  pequena: boolean;
  perguntas: number;
  criada_em?: string;
  custo_usd?: number;
  custo_incompleto?: boolean;
  tags?: string[];
  /** Onde ela mora, se não for aqui. */
  de?: { nome: string; pasta: string; dica: string };
}

/**
 * Tudo em uma lista só: as tasks daqui, as de cada projeto do workspace e as de
 * outros projetos que também mexem neste (task com vários projetos).
 */
function juntarTasks(p: ResumoProjeto): TaskNaLista[] {
  const daqui = p.tasks.map((i: ItemTask): TaskNaLista => ({ ...i }));
  const dosProjetos = (p.workspace?.projetos ?? []).flatMap((m) =>
    m.tasks.map((i): TaskNaLista => ({ ...i, de: { nome: m.nome, pasta: m.pasta, dica: t("Mora só neste projeto do workspace.") } })),
  );
  const deFora = p.tasks_de_outros.map((i): TaskNaLista => ({
    id: i.id,
    titulo: i.titulo,
    etapa: i.etapa,
    pequena: i.pequena,
    tags: i.tags,
    perguntas: i.perguntas ?? 0,
    criada_em: i.criada_em,
    custo_usd: i.custo_usd,
    custo_incompleto: i.custo_incompleto,
    de: {
      nome: `${i.projeto_nome}${i.papel ? t(" · aqui: {papel}", { papel: i.papel }) : ""}`,
      pasta: i.projeto_pasta,
      dica: t("Mora em outro projeto, ou em um workspace, e também mexe neste. A spec, o plano e os contratos dela estão lá."),
    },
  }));
  return [...daqui, ...dosProjetos, ...deFora];
}

/** O resumo no topo, sobre as mesmas tasks da lista. */
function numeros(p: ResumoProjeto, tasks: TaskNaLista[]): HTMLElement {
  const concluidas = tasks.filter((i) => i.etapa === "concluida").length;
  const perguntas = tasks.reduce((soma, i) => soma + i.perguntas, 0);
  const um = (valor: string | number, rotulo: string, classe = "", title: string | null = null) => h("div", { class: classe, title }, h("dt", null, rotulo), h("dd", null, valor));
  const incompleto = tasks.some((i) => i.custo_incompleto);
  return h(
    "dl",
    { class: "visao-numeros" },
    um(tasks.length - concluidas, t("Em andamento")),
    um(perguntas, t("Perguntas para você"), perguntas ? "atencao" : ""),
    um(concluidas, t("Concluídas")),
    um(p.decisoes, t("Decisões na memória")),
    um(
      custoDaTask(tasks.reduce((soma, i) => soma + (i.custo_usd ?? 0), 0), incompleto),
      t("Custo somado das tasks"),
      "",
      incompleto ? t("A soma de todas as tasks da lista. O Copilot não informa quanto custou, então falta a parte dele.") : t("A soma de todas as tasks da lista. O de cada uma está na linha dela."),
    ),
  );
}

/** Mostrar as tasks concluídas? (Só da tela: não precisa ir para o disco.) */
let verConcluidas = false;

function secaoTasks(pasta: string, todas: TaskNaLista[]): HTMLElement {
  const { fileira, tasks } = filtroDeTags(pasta, todas, () => definir({}));
  const ativas = tasks.filter((i) => i.etapa !== "concluida");
  const concluidas = tasks.filter((i) => i.etapa === "concluida");
  const alternar = () => {
    verConcluidas = !verConcluidas;
    definir({});
  };
  return h(
    "section",
    { class: "secao" },
    h("div", { class: "secao-topo" }, h("h2", null, t("Tasks"))),
    fileira,
    ativas.length
      ? h("ul", { class: "linhas" }, ativas.map(linhaTask))
      : h("p", { class: "secao-vazia" }, tasks.length ? t("Nenhuma task em andamento.") : t("Nenhuma task. Comece por uma pequena e real.")),
    concluidas.length
      ? h(
          "button",
          { class: `lateral-concluidas ${verConcluidas ? "aberto" : ""}`, "aria-expanded": String(verConcluidas), onclick: alternar },
          icone("seta", 14),
          t("Concluídas ({length})", { length: concluidas.length }),
        )
      : null,
    verConcluidas && concluidas.length ? h("ul", { class: "linhas" }, concluidas.map(linhaTask)) : null,
  );
}

function linhaTask(i: TaskNaLista): HTMLElement {
  const abrir = async () => {
    if (i.de) await abrirProjeto(i.de.pasta);
    await abrirTask(i.id);
  };
  return h(
    "li",
    { class: "com-acao" },
    h(
      "button",
      { class: "linha linha-task", title: i.id, onclick: () => void abrir() },
      h(
        "span",
        { class: "principal" },
        h("span", { class: "titulo" }, i.titulo, i.tags?.map((tag) => h("span", { class: "selo" }, tag))),
        h(
          "span",
          { class: "detalhe" },
          i.de ? h("span", { title: i.de.dica }, i.de.nome) : null,
          i.de && i.criada_em ? " · " : null,
          i.criada_em ? t("criada {v}", { v: dataCurta(i.criada_em) }) : null,
        ),
      ),
      i.perguntas ? h("span", { class: "selo aviso" }, t("{perguntas} pergunta(s)", { perguntas: i.perguntas })) : null,
      andamento(i),
      i.custo_usd === undefined ? h("span", { class: "valor" }) : h("span", { class: "valor", title: dicaDoCusto(i.custo_incompleto) }, custoDaTask(i.custo_usd, i.custo_incompleto)),
    ),
    // A que mora em outro lugar se exclui lá.
    i.de
      ? null
      : h(
          "button",
          {
            class: "icone-botao excluir",
            title: estado.executando ? t("Espere a execução terminar para excluir") : t("Excluir a task"),
            "aria-label": t("Excluir a task {titulo}", { titulo: i.titulo }),
            disabled: estado.executando !== null,
            onclick: () => void apagarTask(i),
          },
          icone("lixeira", 16),
        ),
  );
}

/** A etapa em palavras e em traços: um por etapa de trabalho, com a atual em destaque. */
function andamento({ etapa, pequena }: { etapa: Etapa; pequena: boolean }): HTMLElement {
  const etapas = etapasDa({ pequena });
  const atual = etapas.findIndex((e) => e.id === etapa);
  const trabalho = etapas.filter((e) => e.id !== "concluida");
  return h(
    "span",
    { class: `andamento ${etapa === "concluida" ? "concluida" : ""}` },
    h("span", { class: "nome-etapa" }, nomeEtapa(etapa)),
    h("span", { class: "tracos", "aria-hidden": "true" }, trabalho.map((_, n) => h("i", { class: n < atual ? "feita" : n === atual ? "atual" : "" }))),
  );
}

// --- O contexto dos agentes -------------------------------------------------------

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

// --- Avisos do topo ---------------------------------------------------------------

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
