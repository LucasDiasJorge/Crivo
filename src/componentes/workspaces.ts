/**
 * Workspaces na tela: o diálogo "Abrir workspace", o de criar e editar, e o que
 * a Visão geral mostra a mais num workspace (o menu do topo e os projetos).
 *
 * O que é um workspace e o que ele muda está em src-tauri/src/workspace.rs. Aqui
 * basta saber que ele se abre como um projeto (`abrirProjeto` com a pasta dele) e
 * que `estado.projeto.workspace` diz que é um.
 */

import { abrirProjeto } from "../acoes/projeto.js";
import { api } from "../api.js";
import { h, porId, trocar } from "../dom.js";
import { definir, estado } from "../estado.js";
import type { ProjetoDaTask, ProjetoDoWorkspace, ResumoProjeto, ResumoWorkspace } from "../tipos.js";
import { avisar, avisarErro, tentar } from "./avisos.js";
import { campo } from "./campos.js";
import { abrirFormulario, confirmar } from "./dialogo.js";
import { editorDeProjetos, linhaAbrir } from "./lista-projetos.js";
import { type ItemMenu, menu } from "./menu.js";
import { t } from "../i18n.js";

// --- Abrir ------------------------------------------------------------------------

/** "Abrir workspace…": escolher um dos que existem, criar outro ou importar do VS Code. */
export async function abrirListaDeWorkspaces(): Promise<void> {
  const dialogo = porId<HTMLDialogElement>("dialogo");
  const lista = await tentar(api.listarWorkspaces);
  if (!lista) return;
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
  await tentar(async () => {
    const i = await api.importarWorkspace();
    if (i) await abrirDialogo({ pasta: null, nome: i.nome, projetos: i.projetos, ignoradas: i.ignoradas });
  });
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
  const editor = editorDeProjetos({
    inicial: r.projetos,
    sugestoes: await api.projetosRecentes().catch(() => [] as string[]),
    vazio: t("Nenhum projeto ainda. Inclua ao menos um."),
    dicaPapel: t("O que ele é (ex.: API do backend)"),
  });
  const nome = h("input", { type: "text", value: r.nome, placeholder: t("Loja online") });
  abrirFormulario({
    titulo: r.pasta ? t("Editar workspace") : t("Novo workspace"),
    texto: t("Vários projetos com um escopo em comum. O workspace tem tasks, decisões, Constituição e ambiente próprios, guardados fora dos projetos. A pasta de cada projeto continua como está."),
    corpo: [
      campo(t("Nome"), nome),
      h("span", { class: "rotulo" }, t("Projetos")),
      editor.elemento,
      r.ignoradas?.length ? h("p", { class: "pequeno-texto" }, t("Ficaram de fora, porque não existem neste PC: {pastas}", { pastas: r.ignoradas.join(", ") })) : null,
    ],
    enviar: r.pasta ? t("Salvar") : t("Criar"),
    aoEnviar: async () => {
      const pasta = r.pasta ?? (await api.criarWorkspace(nome.value, editor.lista()));
      if (r.pasta) await api.salvarWorkspace(r.pasta, nome.value, editor.lista());
      avisar(r.pasta ? t("Workspace salvo.") : t("Workspace criado."));
      void abrirProjeto(pasta);
    },
  });
  if (!r.nome) nome.focus();
}

async function apagar(p: ResumoProjeto): Promise<void> {
  const sim = await confirmar(
    t("Apagar o workspace {nome}?", { nome: p.nome }),
    t("Apaga as {tasks} task(s) e as {decisoes} decisão(ões) do próprio workspace, sem volta. Os projetos, e o que está na .memoria de cada um, ficam como estão.", { tasks: p.tasks.length, decisoes: p.decisoes }),
    t("Apagar"),
  );
  if (!sim) return;
  await tentar(async () => {
    await api.apagarWorkspace(p.pasta);
    definir({ projeto: null, equipe: [], entrada: null, visao: null, etapaVista: null, tela: "inicio" });
    avisar(t("Workspace apagado."));
  });
}

// --- Visão geral de um workspace --------------------------------------------------

/** O menu "⋯" do topo: o que se faz de vez em quando com o workspace inteiro. */
export function menuDoWorkspace(p: ResumoProjeto, w: ResumoWorkspace): HTMLElement | null {
  if (estado.outroPc) return null; // as ações mexem no PC de lá
  const itens: ItemMenu[] = [
    { rotulo: t("Abrir no VS Code"), dica: w.arquivo_vscode, aoClicar: () => void api.abrirNoVsCode(p.pasta).catch(avisarErro) },
    { rotulo: t("Apagar o workspace…"), desativado: estado.executando !== null, perigo: true, aoClicar: () => void apagar(p) },
  ];
  return menu(t("Mais ações do workspace"), itens);
}

/** Os projetos do workspace. A linha inteira abre o projeto. */
export function secaoProjetos(p: ResumoProjeto, w: ResumoWorkspace): HTMLElement {
  const editar = () => void abrirDialogo({ pasta: p.pasta, nome: p.nome, projetos: w.projetos.map((m) => ({ pasta: m.pasta, papel: m.papel })) });
  return h(
    "section",
    { class: "secao" },
    h(
      "div",
      { class: "secao-topo" },
      h("h2", null, t("Projetos"), h("span", { class: "conta" }, w.projetos.length)),
      estado.outroPc ? null : h("button", { class: "botao fantasma pequeno", disabled: estado.executando !== null, onclick: editar }, t("Editar…")),
    ),
    h("ul", { class: "linhas" }, w.projetos.map(linhaProjeto)),
  );
}

function linhaProjeto(m: ProjetoDoWorkspace): HTMLElement {
  return h(
    "li",
    null,
    h(
      "button",
      { class: "linha linha-projeto", disabled: !m.existe, onclick: () => void abrirProjeto(m.pasta) },
      h(
        "span",
        { class: "principal" },
        h("span", { class: "titulo" }, m.nome, m.papel ? h("span", { class: "suave-texto" }, ` · ${m.papel}`) : null),
        h("span", { class: "detalhe mono", title: m.pasta }, m.pasta),
      ),
      m.existe
        ? m.preparado
          ? null
          : h("span", { class: "detalhe", title: t("Sem .memoria própria. As tasks do workspace funcionam mesmo assim.") }, t("não preparado"))
        : h("span", { class: "selo erro" }, t("pasta não encontrada")),
      m.branch ? h("span", { class: "detalhe mono", title: t("branch {branch}", { branch: m.branch }) }, m.branch) : null,
    ),
  );
}
