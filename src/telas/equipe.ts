/**
 * Equipe e configuração: o comando de teste, a branch base, a nota mínima e,
 * para cada funcionário, a ferramenta, o modelo, o esforço e a skill.
 */

import { abrirFuncionario, recarregarProjeto } from "../acoes.js";
import { api } from "../api.js";
import { avisar, avisarErro } from "../componentes/avisos.js";
import { h } from "../dom.js";
import { definir, estado, pastaAtual } from "../estado.js";
import type { ConfigProjeto, Ferramenta, InfoFerramenta, Papel, VisaoFuncionario } from "../tipos.js";

/** As ferramentas e os modelos de cada uma (vêm do Rust: ferramentas.rs). */
let catalogo: InfoFerramenta[] = [];
const ESFORCOS = [
  ["", "padrão"],
  ["low", "baixo"],
  ["medium", "médio"],
  ["high", "alto"],
];

export function desenharEquipe(): HTMLElement {
  const projeto = estado.projeto;
  if (!projeto) return h("div");
  if (!projeto.preparado) {
    return h("div", { class: "pagina pagina-estreita" }, h("p", { class: "vazio" }, "Prepare o projeto primeiro (Visão do projeto)."));
  }

  // O catálogo vem uma vez do Rust; quando chegar, a tela se redesenha.
  if (!catalogo.length) {
    api.listarFerramentas(projeto.pasta).then((c) => ((catalogo = c), definir({}))).catch(avisarErro);
  }

  // Uma cópia da config para editar; só vai ao disco no "Salvar".
  const config: ConfigProjeto = structuredClone(projeto.config);

  const campoTexto = (rotulo: string, valor: string, aoMudar: (v: string) => void, dica = "") =>
    h(
      "label",
      { class: "campo" },
      h("span", null, rotulo),
      h("input", { type: "text", value: valor, placeholder: dica, oninput: (e: Event) => aoMudar((e.target as HTMLInputElement).value) }),
    );
  const campoNumero = (rotulo: string, valor: number, passo: string, aoMudar: (v: number) => void) =>
    h(
      "label",
      { class: "campo" },
      h("span", null, rotulo),
      h("input", { type: "number", step: passo, value: String(valor), oninput: (e: Event) => aoMudar(Number((e.target as HTMLInputElement).value)) }),
    );

  const salvar = async () => {
    try {
      await api.salvarConfig(pastaAtual(), config);
      avisar("Configuração salva em .memoria/projeto.json");
      await recarregarProjeto();
    } catch (erro) {
      avisarErro(erro);
    }
  };

  return h(
    "div",
    { class: "pagina" },
    h(
      "header",
      { class: "cabecalho" },
      h("span", { class: "rotulo" }, "Configuração"),
      h("h1", null, "Equipe e projeto"),
      h("p", { class: "suave-texto" }, "Gravado em .memoria/projeto.json. Modelos menores custam menos: use opus só onde o raciocínio paga."),
    ),
    h(
      "section",
      { class: "cartao", style: "margin-bottom:24px" },
      h("h2", null, "Projeto"),
      h(
        "div",
        { class: "campos" },
        campoTexto("Comando de teste (gate de Implementar)", config.comando_teste, (v) => (config.comando_teste = v), "cargo test"),
        campoTexto("Branch base (diff do Revisor)", config.branch_base, (v) => (config.branch_base = v), "main"),
        campoNumero("Nota mínima da revisão (0–10)", config.nota_minima, "0.5", (v) => (config.nota_minima = v)),
        campoNumero("Limite do diff (caracteres)", config.limite_diff, "1000", (v) => (config.limite_diff = v)),
        campoTexto("Executável do claude (vazio = PATH)", config.executavel_claude, (v) => (config.executavel_claude = v)),
        campoTexto("Executável do copilot (vazio = PATH)", config.executavel_copilot, (v) => (config.executavel_copilot = v)),
      ),
    ),
    cartaoQaRodando(config),
    h("h2", { style: "margin-bottom:12px" }, "Equipe"),
    h(
      "div",
      { class: "grade-cartoes" },
      estado.equipe.map((f) => cartaoMembro(f, config)),
    ),
    h("div", { class: "rodape-etapa" }, h("span", { class: "pequeno-texto" }, "As mudanças valem para as próximas execuções."), h("button", { class: "botao primario", onclick: salvar }, "Salvar")),
  );
}

function cartaoMembro(f: VisaoFuncionario, config: ConfigProjeto): HTMLElement {
  // Garante uma entrada editável para este papel na cópia da config.
  const ajuste = (config.equipe[f.papel] ??= { ...f.config });

  ajuste.ferramenta ??= "claude_code";
  const info = catalogo.find((c) => c.id === ajuste.ferramenta);
  // Cada cartão tem a sua lista de sugestões (depende da ferramenta escolhida nele).
  const idLista = `modelos-${f.papel}`;
  const modelo = h("input", {
    type: "text",
    value: ajuste.modelo,
    list: idLista,
    disabled: ajuste.ferramenta === "copilot_vscode",
    placeholder: ajuste.ferramenta === "copilot_vscode" ? "escolhido no VS Code" : "",
    oninput: (e: Event) => (ajuste.modelo = (e.target as HTMLInputElement).value),
  });
  const ferramenta = h(
    "select",
    {
      onchange: (e: Event) => {
        ajuste.ferramenta = (e.target as HTMLSelectElement).value as Ferramenta;
        // Modelo de uma ferramenta não serve na outra: sugere o primeiro da nova.
        ajuste.modelo = catalogo.find((c) => c.id === ajuste.ferramenta)?.modelos[0]?.[0] ?? "";
        (e.target as HTMLElement).closest(".cartao")?.replaceWith(cartaoMembro(f, config));
      },
    },
    (catalogo.length ? catalogo : [{ id: ajuste.ferramenta, nome: ajuste.ferramenta, instalada: true } as InfoFerramenta]).map((c) =>
      h("option", { value: c.id, selected: ajuste.ferramenta === c.id }, `${c.nome}${c.instalada ? "" : " (não instalado)"}`),
    ),
  );
  const esforco = h(
    "select",
    { onchange: (e: Event) => (ajuste.esforco = (e.target as HTMLSelectElement).value) },
    ESFORCOS.map(([valor, rotulo]) => h("option", { value: valor, selected: ajuste.esforco === valor }, rotulo)),
  );

  return h(
    "section",
    { class: "cartao" },
    h(
      "div",
      { class: "cartao-topo" },
      h("h3", null, f.nome),
      f.edita_codigo ? h("span", { class: "selo aviso" }, "edita código") : h("span", { class: "selo" }, "só lê"),
    ),
    h("p", { class: "suave-texto" }, f.descricao),
    h("p", { class: "pequeno-texto mono" }, f.ferramentas.join(" · ")),
    h(
      "div",
      { class: "resumo-funcionario" },
      h("span", { class: "pequeno-texto" }, `Constituição própria: ${f.config.artigos.length} artigo(s) · ${f.config.conceitos.length} conceito(s)`),
      h("button", { class: "botao secundario pequeno", onclick: () => abrirFuncionario(f.papel) }, "Abrir"),
    ),
    h(
      "div",
      { class: "campos" },
      h("label", { class: "campo" }, h("span", null, "Ferramenta"), ferramenta),
      h("label", { class: "campo" }, h("span", null, "Modelo"), modelo),
      h("label", { class: "campo" }, h("span", null, "Esforço"), esforco),
    ),
    h("datalist", { id: idLista }, (info?.modelos ?? []).map(([id, rotulo]) => h("option", { value: id }, rotulo))),
    info?.limites ? h("p", { class: "pequeno-texto", style: "color:var(--aviso)" }, info.limites) : null,
    h(
      "div",
      { class: "cartao-topo" },
      h("span", { class: "pequeno-texto" }, f.skill_personalizada ? `Skill personalizada: ${f.arquivo_skill}` : "Skill padrão"),
      h(
        "div",
        { class: "botoes" },
        h("button", { class: "botao fantasma pequeno", onclick: () => personalizar(f.papel) }, f.skill_personalizada ? "Editar skill" : "Personalizar skill"),
        f.skill_personalizada ? h("button", { class: "botao fantasma pequeno", onclick: () => restaurar(f.papel) }, "Voltar ao padrão") : null,
      ),
    ),
  );
}

export async function personalizar(papel: Papel): Promise<void> {
  try {
    const caminho = await api.personalizarSkill(pastaAtual(), papel);
    avisar(`Abrindo ${caminho}`);
    await recarregarProjeto();
  } catch (erro) {
    avisarErro(erro);
  }
}

export async function restaurar(papel: Papel): Promise<void> {
  try {
    await api.restaurarSkill(pastaAtual(), papel);
    avisar("Skill padrão restaurada.");
    await recarregarProjeto();
  } catch (erro) {
    avisarErro(erro);
  }
}

/**
 * O QA com o projeto no ar: o app sobe o projeto antes do QA (e derruba
 * depois) e, se marcado, dá um navegador ao QA (Playwright MCP, perfil isolado).
 */
function cartaoQaRodando(config: ConfigProjeto): HTMLElement {
  const q = config.qa_rodando;
  const texto = (rotulo: string, valor: string, dica: string, aoMudar: (v: string) => void) =>
    h("label", { class: "campo" }, h("span", null, rotulo), h("input", { type: "text", value: valor, placeholder: dica, oninput: (e: Event) => aoMudar((e.target as HTMLInputElement).value) }));
  const marca = (rotulo: string, valor: boolean, aoMudar: (v: boolean) => void) =>
    h("label", { class: "opcao" }, h("input", { type: "checkbox", checked: valor, onchange: (e: Event) => aoMudar((e.target as HTMLInputElement).checked) }), h("span", null, rotulo));
  return h(
    "section",
    { class: "cartao", style: "margin-bottom:24px" },
    h("h2", null, "QA com o projeto rodando"),
    h(
      "p",
      { class: "suave-texto" },
      "Antes do QA, o app sobe o projeto com este comando e espera o endereço responder; no fim (ou no Parar), derruba tudo. Vazio = o QA testa só com testes e comandos.",
    ),
    h(
      "div",
      { class: "campos" },
      texto("Comando para rodar", q.comando, "npm run dev", (v) => (q.comando = v)),
      texto("Endereço quando estiver no ar", q.url, "http://localhost:5173", (v) => (q.url = v)),
      h(
        "label",
        { class: "campo" },
        h("span", null, "Esperar até (segundos)"),
        h("input", { type: "number", min: "5", step: "5", value: String(q.espera_segundos), oninput: (e: Event) => (q.espera_segundos = Number((e.target as HTMLInputElement).value)) }),
      ),
    ),
    marca("Dar um navegador ao QA (Playwright MCP, só com o Claude Code). Na primeira vez, o npx baixa o @playwright/mcp.", q.navegador, (v) => (q.navegador = v)),
    marca("Mostrar a janela do navegador enquanto testa", q.navegador_visivel, (v) => (q.navegador_visivel = v)),
    h("p", { class: "pequeno-texto" }, "O navegador abre num perfil isolado: nunca usa os seus logins nem cookies. Prints de prova ficam em .memoria/tasks/<id>/evidencias/."),
  );
}
