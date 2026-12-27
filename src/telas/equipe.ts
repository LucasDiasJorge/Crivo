/**
 * Equipe e configuração: o comando de teste, a branch base e a nota mínima (só num
 * projeto: um workspace usa os dos projetos dele) e, para cada agente, a ferramenta, o modelo, o esforço e a skill.
 */

import { abrirAgente, recarregarProjeto } from "../acoes.js";
import { api } from "../api.js";
import { avisar, avisarErro } from "../componentes/avisos.js";
import { cartaoConfigIlegivel } from "../componentes/config-ilegivel.js";
import { aplicarMudancas, formulario, guardado, redesenhar } from "../componentes/nao-salvo.js";
import { h } from "../dom.js";
import { estado, noWorkspace, pastaAtual } from "../estado.js";
import type { ConfigProjeto, Ferramenta, InfoFerramenta, Papel, VisaoAgente } from "../tipos.js";
import { t, traduzir } from "../i18n.js";

/** As ferramentas e os modelos de cada uma (vêm do Rust: ferramentas.rs). */
let catalogo: InfoFerramenta[] = [];
const ESFORCOS = [
  ["", t("padrão")],
  ["low", t("baixo")],
  ["medium", t("médio")],
  ["high", t("alto")],
];

/** A ferramenta para a equipe toda (cartaoEquipeToda). */
interface Escolha {
  ferramenta: Ferramenta;
  modelo: string;
  esforco: string;
}

/** O que está nos campos: a config como era e com as suas mudanças. */
interface Edicao {
  antes: ConfigProjeto;
  config: ConfigProjeto;
  escolha: Escolha;
}

function novaEdicao(projeto: ConfigProjeto): Edicao {
  const config = structuredClone(projeto);
  // Garante uma entrada editável para cada papel.
  for (const f of estado.equipe) (config.equipe[f.papel] ??= { ...f.config }).ferramenta ??= "claude_code";
  return { antes: structuredClone(config), config, escolha: { ferramenta: "claude_code", modelo: "", esforco: "manter" } };
}

export function desenharEquipe(): HTMLElement {
  const projeto = estado.projeto;
  if (!projeto) return h("div");
  if (!projeto.preparado) {
    return h("div", { class: "pagina pagina-estreita" }, h("p", { class: "vazio" }, t("Prepare o projeto primeiro (Visão do projeto).")));
  }

  // O catálogo vem uma vez do Rust; quando chegar, a tela se redesenha (o que você já mudou fica).
  if (!catalogo.length) {
    api.listarFerramentas(projeto.pasta).then((c) => {
      catalogo = c;
      if (estado.tela === "equipe") redesenhar();
    }).catch(avisarErro);
  }

  // Uma cópia da config para editar; só vai ao disco no "Salvar".
  const chave = `equipe/${projeto.pasta}`;
  const form = formulario(chave);
  const edicao = guardado<Edicao>(chave) ?? novaEdicao(projeto.config);
  const { antes, config } = edicao;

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
      // Sobre a config de agora: um conceito dado pela Biblioteca enquanto isso continua lá.
      const atual = estado.projeto?.config ?? projeto.config;
      await form.gravar(() => api.salvarConfig(pastaAtual(), aplicarMudancas(antes, config, atual)));
      avisar(t("Configuração salva em .memoria/projeto.json"));
      await recarregarProjeto();
    } catch (erro) {
      avisarErro(erro);
    }
  };

  const pagina = h(
    "div",
    // Todo campo desta tela está na config: mexer em qualquer um já é "não salvo".
    { class: "pagina", oninput: form.mudou },
    projeto.config_ilegivel ? cartaoConfigIlegivel(projeto.config_ilegivel) : null,
    h(
      "header",
      { class: "cabecalho" },
      h("span", { class: "rotulo" }, t("Configuração")),
      h("h1", null, noWorkspace() ? t("Equipe do workspace") : t("Equipe e projeto")),
      h("p", { class: "suave-texto" }, t("Gravado em .memoria/projeto.json. Modelos menores custam menos: use opus só onde o raciocínio paga.")),
    ),
    // Num workspace não há o que ajustar aqui: teste, branch base, nota e
    // executáveis são os dos projetos (workspace::com_a_dos_projetos).
    noWorkspace()
      ? null
      : h(
          "section",
          { class: "cartao", style: "margin-bottom:24px" },
          h("h2", null, t("Projeto")),
          h(
            "div",
            { class: "campos" },
            campoTexto(t("Comando de teste (gate de Implementar)"), config.comando_teste, (v) => (config.comando_teste = v), t("cargo test")),
            campoTexto(t("Branch base (diff do Revisor)"), config.branch_base, (v) => (config.branch_base = v), "main"),
            campoNumero(t("Nota mínima da revisão (0–10)"), config.nota_minima, "0.5", (v) => (config.nota_minima = v)),
            campoNumero(t("Limite do diff (caracteres)"), config.limite_diff, "1000", (v) => (config.limite_diff = v)),
            campoTexto(t("Executável do claude (vazio = PATH)"), config.executavel_claude, (v) => (config.executavel_claude = v)),
            campoTexto(t("Executável do copilot (vazio = PATH)"), config.executavel_copilot, (v) => (config.executavel_copilot = v)),
          ),
        ),
    cartaoQaRodando(config),
    h("h2", { style: "margin-bottom:12px" }, t("Equipe")),
    cartaoEquipeToda(edicao, salvar),
    h(
      "div",
      { class: "grade-cartoes" },
      estado.equipe.map((f) => cartaoMembro(f, config)),
    ),
    h("div", { class: "rodape-etapa" }, h("span", { class: "pequeno-texto" }, t("As mudanças valem para as próximas execuções.")), h("div", { class: "botoes" }, form.situacao, h("button", { class: "botao primario", onclick: salvar }, t("Salvar")))),
  );
  form.prender(pagina, edicao);
  return pagina;
}

/**
 * A equipe toda de uma vez: a mesma ferramenta (e, se quiser, o mesmo modelo e
 * esforço) para todos os agentes. Aplica na cópia da config, junto com o
 * que mais você tiver mudado na tela, e salva.
 */
function cartaoEquipeToda({ config, escolha }: Edicao, salvar: () => Promise<void>): HTMLElement {
  const info = () => catalogo.find((c) => c.id === escolha.ferramenta);
  const lista = h("datalist", { id: "modelos-equipe" });
  const preencherLista = () =>
    lista.replaceChildren(...(info()?.modelos ?? []).map(([id, rotulo]) => h("option", { value: id }, traduzir(rotulo))));
  const modelo = h("input", {
    type: "text",
    list: "modelos-equipe",
    value: escolha.modelo,
    oninput: (e: Event) => (escolha.modelo = (e.target as HTMLInputElement).value),
  }) as HTMLInputElement;
  // No chat do VS Code o modelo é o que estiver escolhido lá.
  const ajustarModelo = () => {
    modelo.disabled = escolha.ferramenta === "copilot_vscode";
    modelo.placeholder = modelo.disabled ? t("escolhido no VS Code") : t("o primeiro sugerido");
  };
  ajustarModelo();
  const ferramenta = h(
    "select",
    {
      onchange: (e: Event) => {
        escolha.ferramenta = (e.target as HTMLSelectElement).value as Ferramenta;
        escolha.modelo = "";
        modelo.value = "";
        ajustarModelo();
        preencherLista();
      },
    },
    (catalogo.length ? catalogo : [{ id: "claude_code", nome: t("Claude Code"), instalada: true } as InfoFerramenta]).map((c) =>
      h("option", { value: c.id, selected: escolha.ferramenta === c.id }, `${traduzir(c.nome)}${c.instalada ? "" : t(" (não instalado)")}`),
    ),
  );
  const esforco = h(
    "select",
    { onchange: (e: Event) => (escolha.esforco = (e.target as HTMLSelectElement).value) },
    h("option", { value: "manter" }, t("manter o de cada um")),
    ESFORCOS.map(([valor, rotulo]) => h("option", { value: valor, selected: escolha.esforco === valor }, rotulo)),
  );
  preencherLista();

  const aplicar = async () => {
    const modeloFinal = escolha.ferramenta === "copilot_vscode" ? "" : escolha.modelo.trim() || (info()?.modelos[0]?.[0] ?? "");
    for (const f of estado.equipe) {
      const ajuste = (config.equipe[f.papel] ??= { ...f.config });
      ajuste.ferramenta = escolha.ferramenta;
      ajuste.modelo = modeloFinal;
      if (escolha.esforco !== "manter") ajuste.esforco = escolha.esforco;
    }
    await salvar();
  };

  return h(
    "section",
    { class: "cartao suave", style: "margin-bottom:16px" },
    h("div", { class: "cartao-topo" }, h("h3", null, t("A equipe toda")), h("span", { class: "pequeno-texto" }, t("{length} agentes", { length: estado.equipe.length }))),
    h("p", { class: "suave-texto" }, t("A mesma ferramenta para todos, de uma vez. Depois dá para ajustar um por um nos cartões abaixo.")),
    h(
      "div",
      { class: "campos" },
      h("label", { class: "campo" }, h("span", null, t("Ferramenta")), ferramenta),
      h("label", { class: "campo" }, h("span", null, t("Modelo")), modelo),
      h("label", { class: "campo" }, h("span", null, t("Esforço")), esforco),
    ),
    lista,
    h("div", { class: "botoes" }, h("button", { class: "botao primario", onclick: () => void aplicar() }, t("Aplicar a todos e salvar"))),
  );
}

function cartaoMembro(f: VisaoAgente, config: ConfigProjeto): HTMLElement {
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
    placeholder: ajuste.ferramenta === "copilot_vscode" ? t("escolhido no VS Code") : "",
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
      h("option", { value: c.id, selected: ajuste.ferramenta === c.id }, `${traduzir(c.nome)}${c.instalada ? "" : t(" (não instalado)")}`),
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
      h("h3", null, traduzir(f.nome)),
      f.edita_codigo ? h("span", { class: "selo aviso" }, t("edita código")) : h("span", { class: "selo" }, t("só lê")),
    ),
    h("p", { class: "suave-texto" }, traduzir(f.descricao)),
    h("p", { class: "pequeno-texto mono" }, f.ferramentas.join(" · ")),
    h(
      "div",
      { class: "resumo-agente" },
      h("span", { class: "pequeno-texto" }, t("Constituição própria: {length} artigo(s) · {length2} conceito(s)", { length: f.config.artigos.length, length2: f.config.conceitos.length })),
      h("button", { class: "botao secundario pequeno", onclick: () => abrirAgente(f.papel) }, t("Abrir")),
    ),
    h(
      "div",
      { class: "campos" },
      h("label", { class: "campo" }, h("span", null, t("Ferramenta")), ferramenta),
      h("label", { class: "campo" }, h("span", null, t("Modelo")), modelo),
      h("label", { class: "campo" }, h("span", null, t("Esforço")), esforco),
    ),
    h("datalist", { id: idLista }, (info?.modelos ?? []).map(([id, rotulo]) => h("option", { value: id }, traduzir(rotulo)))),
    info?.limites ? h("p", { class: "pequeno-texto", style: "color:var(--aviso)" }, traduzir(info.limites)) : null,
    h(
      "div",
      { class: "cartao-topo" },
      h("span", { class: "pequeno-texto" }, f.skill_personalizada ? t("Skill personalizada: {arquivo_skill}", { arquivo_skill: f.arquivo_skill }) : t("Skill padrão")),
      h(
        "div",
        { class: "botoes" },
        h("button", { class: "botao fantasma pequeno", onclick: () => void personalizar(f.papel).then(redesenhar) }, f.skill_personalizada ? t("Editar skill") : t("Personalizar skill")),
        f.skill_personalizada ? h("button", { class: "botao fantasma pequeno", onclick: () => void restaurar(f.papel).then(redesenhar) }, t("Voltar ao padrão")) : null,
      ),
    ),
  );
}

export async function personalizar(papel: Papel): Promise<void> {
  try {
    const caminho = await api.personalizarSkill(pastaAtual(), papel);
    avisar(t("Abrindo {caminho}", { caminho }));
    await recarregarProjeto();
  } catch (erro) {
    avisarErro(erro);
  }
}

export async function restaurar(papel: Papel): Promise<void> {
  try {
    await api.restaurarSkill(pastaAtual(), papel);
    avisar(t("Skill padrão restaurada."));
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
    h("h2", null, t("QA com o projeto rodando")),
    h(
      "p",
      { class: "suave-texto" },
      t("Antes do QA, o app sobe o projeto com este comando e espera o endereço responder; no fim (ou no Parar), derruba tudo. Vazio = o QA testa só com testes e comandos."),
    ),
    noWorkspace() ? h("p", { class: "suave-texto" }, t("Vale nas tasks do workspace, e o comando roda na pasta dele: use um que suba os projetos juntos.")) : null,
    h(
      "div",
      { class: "campos" },
      texto(t("Comando para rodar"), q.comando, t("npm run dev"), (v) => (q.comando = v)),
      texto(t("Endereço quando estiver no ar"), q.url, "http://localhost:5173", (v) => (q.url = v)),
      h(
        "label",
        { class: "campo" },
        h("span", null, t("Esperar até (segundos)")),
        h("input", { type: "number", min: "5", step: "5", value: String(q.espera_segundos), oninput: (e: Event) => (q.espera_segundos = Number((e.target as HTMLInputElement).value)) }),
      ),
    ),
    marca(t("Dar um navegador ao QA (Playwright MCP). Na primeira vez, o npx baixa o @playwright/mcp."), q.navegador, (v) => (q.navegador = v)),
    marca(t("Mostrar a janela do navegador enquanto testa"), q.navegador_visivel, (v) => (q.navegador_visivel = v)),
    h("p", { class: "pequeno-texto" }, t("Funciona com o Claude Code e com o GitHub Copilot CLI. No Copilot do VS Code, o QA usa o navegador que o chat tiver, se tiver: lá, o perfil isolado e a janela não dependem do Crivo.")),
    h("p", { class: "pequeno-texto" }, t("O navegador abre num perfil isolado: nunca usa os seus logins nem cookies. Prints de prova ficam em .memoria/tasks/<id>/evidencias/.")),
  );
}
