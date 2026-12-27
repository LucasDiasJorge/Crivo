/**
 * Equipe e configuração: o comando de teste, a branch base e a nota mínima (só num
 * projeto: um workspace usa os dos projetos dele) e, para cada agente, a ferramenta, o modelo, o esforço e a skill.
 */

import { abrirAgente, recarregarProjeto } from "../acoes.js";
import { api } from "../api.js";
import { avisar, avisarErro } from "../componentes/avisos.js";
import { cartaoConfigIlegivel } from "../componentes/config-ilegivel.js";
import { aplicarMudancas, formulario, guardado, redesenhar } from "../componentes/nao-salvo.js";
import { h, trocar } from "../dom.js";
import { estado, noWorkspace, pastaAtual } from "../estado.js";
import { nomeDaAcao } from "../componentes/historico.js";
import type { Acao, ConfigAgente, ConfigProjeto, Ferramenta, InfoFerramenta, ModeloDaAcao, Papel, VisaoAgente } from "../tipos.js";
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
  // E os campos que um PC com um Crivo anterior não manda.
  config.checagens ??= [];
  config.contrato_api ??= "";
  config.teto_usd ??= 0;
  config.tentativas ??= 2;
  config.comando_copia ??= "";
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
            campoTexto(t("Contrato da API (arquivo OpenAPI)"), config.contrato_api, (v) => (config.contrato_api = v), "docs/openapi.yaml"),
            campoTexto(t("Preparar a cópia do código de uma task"), config.comando_copia, (v) => (config.comando_copia = v), "npm ci"),
            campoTexto(t("Executável do claude (vazio = PATH)"), config.executavel_claude, (v) => (config.executavel_claude = v)),
            campoTexto(t("Executável do copilot (vazio = PATH)"), config.executavel_copilot, (v) => (config.executavel_copilot = v)),
          ),
          h("p", { class: "pequeno-texto" }, t("Com o contrato da API preenchido, o gate compara o de antes e o de agora e trava se a mudança quebrar quem usa a API.")),
        ),
    noWorkspace() ? null : cartaoChecagens(config, form.mudou),
    cartaoGastoEQuedas(config),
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
      if (ajuste.ferramenta !== escolha.ferramenta) esquecerModelosPorAcao(ajuste);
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
        esquecerModelosPorAcao(ajuste);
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
    modelosPorAcao(f.papel, ajuste, idLista),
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

// --- Um modelo por ação ------------------------------------------------------------

/** Quem faz mais de um trabalho: corrigir um teste não pede o mesmo modelo que implementar. */
const ACOES_DO_PAPEL: Partial<Record<Papel, Acao[]>> = {
  desenvolvedor: ["implementar", "corrigir_verificacao", "corrigir_revisao", "corrigir_qa"],
  qa: ["qa", "retestar_qa"],
};

/** O modelo de uma ferramenta não serve na outra. Fica vazio, e não apagado: vazio = o do agente. */
function esquecerModelosPorAcao(ajuste: ConfigAgente): void {
  for (const a of Object.values(ajuste.por_acao ?? {})) a.modelo = "";
}

function modelosPorAcao(papel: Papel, ajuste: ConfigAgente, idLista: string): HTMLElement | null {
  const acoes = ACOES_DO_PAPEL[papel];
  if (!acoes || ajuste.ferramenta === "copilot_vscode") return null; // lá, o modelo é o do chat
  const da = (acao: Acao) => ajuste.por_acao?.[acao];
  const mudar = (acao: Acao, mudanca: Partial<ModeloDaAcao>) => {
    ajuste.por_acao = { ...ajuste.por_acao, [acao]: { ...(da(acao) ?? { modelo: "", esforco: "" }), ...mudanca } };
  };
  const proprios = acoes.filter((a) => da(a)?.modelo || da(a)?.esforco).length;
  return h(
    "details",
    null,
    h("summary", null, proprios ? t("Outro modelo em {n} trabalho(s)", { n: proprios }) : t("Outro modelo em cada trabalho")),
    h("p", { class: "pequeno-texto", style: "margin-top:8px" }, t("Um modelo menor costuma bastar para corrigir ou testar de novo. Vazio = o do agente.")),
    h(
      "div",
      { class: "por-acao" },
      acoes.map((acao) => [
        h("span", null, nomeDaAcao(acao)),
        h("input", { type: "text", list: idLista, "aria-label": t("Modelo para {acao}", { acao: nomeDaAcao(acao) }), value: da(acao)?.modelo ?? "", placeholder: ajuste.modelo || t("o do agente"), oninput: (e: Event) => mudar(acao, { modelo: (e.target as HTMLInputElement).value }) }),
        h(
          "select",
          { "aria-label": t("Esforço para {acao}", { acao: nomeDaAcao(acao) }), onchange: (e: Event) => mudar(acao, { esforco: (e.target as HTMLSelectElement).value }) },
          ESFORCOS.map(([valor, rotulo]) => h("option", { value: valor, selected: (da(acao)?.esforco ?? "") === valor }, valor ? rotulo : t("o do agente"))),
        ),
      ]),
    ),
  );
}

// --- Checagens, gasto e quedas -----------------------------------------------------

/** Lint, tipos e formatação: rodam com os testes, antes de o Revisor gastar tokens. */
function cartaoChecagens(config: ConfigProjeto, mudou: () => void): HTMLElement {
  const lista = h("div", { class: "coluna" });
  const desenhar = () =>
    trocar(
      lista,
      config.checagens.map((c, i) =>
        h(
          "div",
          { class: "linha-checagem" },
          h("input", { type: "text", "aria-label": t("Nome da checagem"), value: c.nome, placeholder: t("Lint"), oninput: (e: Event) => (c.nome = (e.target as HTMLInputElement).value) }),
          h("input", { type: "text", class: "mono", "aria-label": t("Comando"), value: c.comando, placeholder: "npm run lint", oninput: (e: Event) => (c.comando = (e.target as HTMLInputElement).value) }),
          h("button", { type: "button", class: "botao fantasma pequeno", onclick: () => (config.checagens.splice(i, 1), mudou(), desenhar()) }, t("Tirar")),
        ),
      ),
    );
  desenhar();
  return h(
    "section",
    { class: "cartao", style: "margin-bottom:24px" },
    h("h2", null, t("Checagens antes do Revisor")),
    h("p", { class: "suave-texto" }, t("Lint, tipos, formatação: comandos que rodam junto dos testes. O que eles pegam, o Desenvolvedor corrige antes, e o Revisor não gasta tokens com isso.")),
    lista,
    h("div", { class: "botoes" }, h("button", { type: "button", class: "botao secundario pequeno", onclick: () => (config.checagens.push({ nome: "", comando: "" }), mudou(), desenhar()) }, t("+ Checagem"))),
  );
}

/** O teto por task e o que fazer quando a conexão ou o limite de uso caem. */
function cartaoGastoEQuedas(config: ConfigProjeto): HTMLElement {
  const numero = (rotulo: string, valor: number, atributos: Record<string, string>, aoMudar: (v: number) => void) =>
    h("label", { class: "campo" }, h("span", null, rotulo), h("input", { type: "number", min: "0", ...atributos, value: String(valor), oninput: (e: Event) => aoMudar(Number((e.target as HTMLInputElement).value)) }));
  return h(
    "section",
    { class: "cartao", style: "margin-bottom:24px" },
    h("h2", null, t("Gasto e quedas")),
    h(
      "div",
      { class: "campos" },
      numero(t("Teto de gasto por task, em dólares (0 = sem teto)"), config.teto_usd, { step: "0.5" }, (v) => (config.teto_usd = v)),
      numero(t("Tentar de novo quando a rede ou o limite caem (vezes)"), config.tentativas, { step: "1", max: "5" }, (v) => (config.tentativas = v)),
    ),
    h("p", { class: "pequeno-texto" }, t("No teto, os agentes param entre uma execução e outra, e a task pergunta se você libera mais. Uma execução que já começou vai até o fim. O Copilot não informa o custo: com ele, o teto não conta.")),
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
