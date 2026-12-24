/**
 * Workspaces na tela: o diálogo "Abrir workspace", o de criar e editar, e os
 * cartões da Visão geral (os projetos e as tasks de cada um).
 *
 * O que é um workspace e o que ele muda está em src-tauri/src/workspace.rs. Aqui
 * basta saber que ele se abre como um projeto (`abrirProjeto` com a pasta dele) e
 * que `estado.projeto.workspace` diz que é um.
 */

import { abrirProjeto, abrirTask } from "../acoes.js";
import { api } from "../api.js";
import { h, porId, trocar } from "../dom.js";
import { definir, estado } from "../estado.js";
import type { ItemWorkspace, ProjetoDaTask, ProjetoDoWorkspace, ResumoProjeto, ResumoWorkspace } from "../tipos.js";
import { nomeEtapa } from "../tipos.js";
import { botaoAtualizar } from "./atualizar-git.js";
import { avisar, avisarErro } from "./avisos.js";
import { confirmar } from "./dialogo.js";
import { editorDeProjetos, linhaAbrir } from "./lista-projetos.js";
import { t } from "../i18n.js";

// --- Abrir ------------------------------------------------------------------------

/** "Abrir workspace…": escolher um dos que existem, criar outro ou importar do VS Code. */
export async function abrirListaDeWorkspaces(): Promise<void> {
  const dialogo = porId<HTMLDialogElement>("dialogo");
  let lista: ItemWorkspace[];
  try {
    lista = await api.listarWorkspaces();
  } catch (erro) {
    // Ex.: um outro PC com o Crivo de antes dos workspaces.
    avisarErro(erro);
    return;
  }
  const abrir = (pasta: string) => {
    dialogo.close();
    void abrirProjeto(pasta);
  };
  trocar(
    dialogo,
    h(
      "form",
      { method: "dialog" },
      h("h2", null, t("Abrir workspace")),
      lista.length
        ? h(
            "ul",
            { class: "lista-abrir" },
            lista.map((w) =>
              linhaAbrir({
                icone: "camadas",
                nome: w.nome,
                detalhe: [...w.projetos, w.tasks_em_andamento ? t("{n} task(s) em andamento", { n: w.tasks_em_andamento }) : ""].filter(Boolean).join(" · "),
                abrir: () => abrir(w.pasta),
              }),
            ),
          )
        : h("p", { class: "suave-texto" }, t("Reúna projetos que andam juntos, como a API e o app: as tasks, as decisões e as regras do workspace valem para todos.")),
      h(
        "div",
        { class: "botoes" },
        // Criar mexe nas pastas do PC: no outro PC, só lá.
        estado.outroPc
          ? null
          : [
              h("button", { type: "button", class: "botao secundario", onclick: () => void abrirDialogo({ pasta: null, nome: "", projetos: [] }) }, t("Novo workspace…")),
              h("button", { type: "button", class: "botao fantasma", onclick: () => void importar() }, t("Importar do VS Code…")),
            ],
        h("button", { type: "submit", class: "botao fantasma", style: "margin-left:auto" }, t("Fechar")),
      ),
    ),
  );
  dialogo.showModal();
}

async function importar(): Promise<void> {
  try {
    const i = await api.importarWorkspace();
    if (i) await abrirDialogo({ pasta: null, nome: i.nome, projetos: i.projetos, ignoradas: i.ignoradas });
  } catch (erro) {
    avisarErro(erro);
  }
}

// --- Criar e editar ---------------------------------------------------------------

interface Rascunho {
  /** A pasta do workspace que está sendo editado; `null` = um novo. */
  pasta: string | null;
  nome: string;
  projetos: ProjetoDaTask[];
  /** Pastas do `.code-workspace` que não existem neste PC. */
  ignoradas?: string[];
}

async function abrirDialogo(r: Rascunho): Promise<void> {
  const dialogo = porId<HTMLDialogElement>("dialogo");
  const editor = editorDeProjetos({
    inicial: r.projetos,
    sugestoes: await api.projetosRecentes().catch(() => [] as string[]),
    vazio: t("Nenhum projeto ainda. Inclua ao menos um."),
    dicaPapel: t("O que ele é (ex.: API do backend)"),
  });
  const nome = h("input", { type: "text", value: r.nome, placeholder: t("Loja online") });

  const salvar = async () => {
    try {
      const pasta = r.pasta ?? (await api.criarWorkspace(nome.value, editor.lista()));
      if (r.pasta) await api.salvarWorkspace(r.pasta, nome.value, editor.lista());
      dialogo.close();
      avisar(r.pasta ? t("Workspace salvo.") : t("Workspace criado."));
      await abrirProjeto(pasta);
    } catch (erro) {
      avisarErro(erro);
    }
  };

  trocar(
    dialogo,
    h(
      "form",
      { method: "dialog", onsubmit: (e: Event) => (e.preventDefault(), void salvar()) },
      h("h2", null, r.pasta ? t("Editar workspace") : t("Novo workspace")),
      h(
        "p",
        { class: "suave-texto" },
        t("Vários projetos com um escopo em comum. O workspace tem tasks, decisões, Constituição e ambiente próprios, guardados fora dos projetos. A pasta de cada projeto continua como está."),
      ),
      h("label", { class: "campo" }, h("span", null, t("Nome")), nome),
      h("span", { class: "rotulo" }, t("Projetos")),
      editor.elemento,
      r.ignoradas?.length ? h("p", { class: "pequeno-texto" }, t("Ficaram de fora, porque não existem neste PC: {pastas}", { pastas: r.ignoradas.join(", ") })) : null,
      h(
        "div",
        { class: "botoes", style: "justify-content:flex-end" },
        h("button", { type: "button", class: "botao secundario", onclick: () => dialogo.close() }, t("Cancelar")),
        h("button", { type: "submit", class: "botao primario" }, r.pasta ? t("Salvar") : t("Criar")),
      ),
    ),
  );
  // Vindo de "Abrir workspace", o diálogo já está aberto: só o conteúdo muda.
  if (!dialogo.open) dialogo.showModal();
  if (!r.nome) nome.focus();
}

async function apagar(p: ResumoProjeto): Promise<void> {
  const sim = await confirmar(
    t("Apagar o workspace {nome}?", { nome: p.nome }),
    t("Apaga as {tasks} task(s) e as {decisoes} decisão(ões) do próprio workspace, sem volta. Os projetos, e o que está na .memoria de cada um, ficam como estão.", { tasks: p.tasks.length, decisoes: p.decisoes }),
    t("Apagar"),
  );
  if (!sim) return;
  try {
    await api.apagarWorkspace(p.pasta);
    definir({ projeto: null, equipe: [], entrada: null, visao: null, etapaVista: null, tela: "inicio" });
    avisar(t("Workspace apagado."));
  } catch (erro) {
    avisarErro(erro);
  }
}

// --- Visão geral de um workspace --------------------------------------------------

/** Os projetos do workspace, com a branch e o que está em andamento em cada um. */
export function cartaoProjetosDoWorkspace(p: ResumoProjeto, w: ResumoWorkspace): HTMLElement {
  const editar = () => void abrirDialogo({ pasta: p.pasta, nome: p.nome, projetos: w.projetos.map((m) => ({ pasta: m.pasta, papel: m.papel })) });
  const ocupado = estado.executando !== null;
  return h(
    "section",
    { class: "cartao" },
    h(
      "div",
      { class: "cartao-topo" },
      h("h2", null, t("Projetos")),
      h(
        "div",
        { class: "botoes" },
        estado.outroPc
          ? null
          : [
              h("button", { class: "botao fantasma pequeno", title: w.arquivo_vscode, onclick: () => void api.abrirNoVsCode(p.pasta).catch(avisarErro) }, t("Abrir no VS Code")),
              h("button", { class: "botao fantasma pequeno", disabled: ocupado, onclick: () => void apagar(p) }, t("Apagar…")),
              h("button", { class: "botao secundario pequeno", disabled: ocupado, onclick: editar }, t("Editar…")),
            ],
        botaoAtualizar(),
      ),
    ),
    h("ul", { class: "lista" }, w.projetos.map(linhaProjeto)),
  );
}

function linhaProjeto(m: ProjetoDoWorkspace): HTMLElement {
  const ativas = m.tasks.filter((i) => i.etapa !== "concluida").length;
  const detalhes = [m.branch ? t("branch {branch}", { branch: m.branch }) : "", ativas ? t("{n} task(s) em andamento", { n: ativas }) : ""].filter(Boolean);
  return h(
    "li",
    null,
    h(
      "div",
      null,
      h("strong", null, m.nome),
      m.papel ? h("span", { class: "suave-texto" }, ` · ${m.papel}`) : null,
      h("div", { class: "pequeno-texto mono" }, m.pasta),
      detalhes.length ? h("div", { class: "pequeno-texto" }, detalhes.join(" · ")) : null,
    ),
    m.existe
      ? h(
          "div",
          { class: "botoes" },
          m.preparado ? null : h("span", { class: "selo", title: t("Sem .memoria própria. As tasks do workspace funcionam mesmo assim.") }, t("não preparado")),
          h("button", { class: "botao secundario pequeno", onclick: () => void abrirProjeto(m.pasta) }, t("Abrir")),
        )
      : h("span", { class: "selo erro" }, t("pasta não encontrada")),
  );
}

/** As tasks em andamento que moram em cada projeto do workspace (`null` se não há). */
export function cartaoTasksDosProjetos(w: ResumoWorkspace): HTMLElement | null {
  const itens = w.projetos.flatMap((m) => m.tasks.filter((i) => i.etapa !== "concluida").map((i) => ({ m, i })));
  if (!itens.length) return null;
  const abrir = async (pasta: string, id: string) => {
    await abrirProjeto(pasta);
    await abrirTask(id);
  };
  return h(
    "section",
    { class: "cartao" },
    h("h2", null, t("Tasks dos projetos")),
    h("p", { class: "pequeno-texto" }, t("As que estão em andamento e moram em um projeto só.")),
    h(
      "ul",
      { class: "lista" },
      itens.map(({ m, i }) =>
        h(
          "li",
          null,
          h("div", null, h("strong", null, i.titulo), h("div", { class: "pequeno-texto" }, `${m.nome} · ${i.id}`)),
          h(
            "div",
            { class: "botoes" },
            i.perguntas ? h("span", { class: "selo aviso" }, t("{perguntas} pergunta(s)", { perguntas: i.perguntas })) : null,
            h("span", { class: "selo" }, nomeEtapa(i.etapa)),
            h("button", { class: "botao secundario pequeno", onclick: () => void abrir(m.pasta, i.id) }, t("Abrir")),
          ),
        ),
      ),
    ),
  );
}
