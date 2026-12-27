/**
 * Jira e GitHub: a configuração das integrações e a Entrada (as tasks e issues
 * do projeto aberto, atualizadas ao vivo).
 *
 * - Sua configuração (vale para todos os projetos): endereço e autenticação do
 *   Jira (o token vai para o Gerenciador de Credenciais do Windows), o GitHub
 *   pelo `gh` e o intervalo de atualização.
 * - Do projeto (`projeto.json` › fontes): o quadro/JQL do Jira e o repositório
 *   do GitHub.
 * - A Entrada aparece na Visão geral (`secaoEntrada`), e o evento "entrada"
 *   troca só essa seção, sem redesenhar a tela.
 *
 * O lado do Rust: integracoes.rs (buscar) e entrada.rs (ao vivo).
 */

import { recarregarProjeto } from "../acoes/projeto.js";
import { abrirTask } from "../acoes/task.js";
import { api, ouvir } from "../api.js";
import { avisar, avisarErro } from "../componentes/avisos.js";
import { icone } from "../componentes/icones.js";
import { aplicarMudancas, formulario, guardado, redesenhar } from "../componentes/nao-salvo.js";
import { dataCurta, h, trocar } from "../dom.js";
import { definir, estado, pastaAtual } from "../estado.js";
import { temTodasAsPalavras } from "../texto.js";
import type {
  ConfigProjeto,
  ItemDaEntrada,
  VisaoAvisos,
  VisaoEntrada,
  VisaoIntegracoes,
} from "../tipos.js";
import { t, traduzir } from "../i18n.js";

/** Liga o evento da Entrada (uma vez, em main.ts). */
export async function iniciarEntrada(): Promise<void> {
  await ouvir<VisaoEntrada>("entrada", (v) => {
    // Sem redesenhar a tela (o editor da spec perderia o cursor): só a seção.
    definir({ entrada: v }, false);
    document.getElementById("secao-entrada")?.replaceWith(secaoEntrada());
  });
  estado.entrada = await api.lerEntrada().catch(() => null);
}

// --- A tela de configuração ----------------------------------------------------------

export function desenharIntegracoes(): HTMLElement {
  const pagina = h(
    "div",
    { class: "pagina" },
    h("p", { class: "vazio" }, t("Carregando…")),
  );
  // Os avisos são do PC em que o Crivo roda: ao controlar outro, o cartão não aparece.
  Promise.all([api.lerIntegracoes(), estado.outroPc ? null : api.lerAvisos()])
    // Outra tela já entrou no lugar: não leva para esta o que está em edição lá.
    .then(([v, avisos]) => pagina.isConnected && trocar(pagina, ...conteudo(v, avisos)))
    .catch(avisarErro);
  return pagina;
}

function campo(rotulo: string, entrada: HTMLElement, dica = ""): HTMLElement {
  return h(
    "label",
    { class: "campo" },
    h("span", null, rotulo),
    entrada,
    dica ? h("span", { class: "pequeno-texto" }, dica) : null,
  );
}

/** O Jira, o GitHub e o intervalo: valem para todos os projetos. */
function cartaoConta(v: VisaoIntegracoes): HTMLElement {
  const chave = "integracoes/conta";
  const emEdicao = guardado<HTMLElement>(chave);
  if (emEdicao) return emEdicao;
  const form = formulario(chave);
  const c = { ...v.config };
  const url = h("input", {
    type: "url",
    value: c.jira_url,
    placeholder: t("https://suaempresa.atlassian.net"),
    oninput: (e: Event) => (c.jira_url = (e.target as HTMLInputElement).value),
  });
  const autenticacao = h(
    "select",
    {
      onchange: (e: Event) =>
        (c.jira_autenticacao = (e.target as HTMLSelectElement)
          .value as ConfigIntegracoesAuth),
    },
    h(
      "option",
      { value: "bearer", selected: c.jira_autenticacao === "bearer" },
      t("Token pessoal (Jira Server / Data Center)"),
    ),
    h(
      "option",
      { value: "basico", selected: c.jira_autenticacao === "basico" },
      t("E-mail + API token (Jira Cloud)"),
    ),
  );
  const email = h("input", {
    type: "email",
    value: c.jira_email,
    placeholder: t("só no Jira Cloud"),
    oninput: (e: Event) =>
      (c.jira_email = (e.target as HTMLInputElement).value),
  });
  const intervalo = h("input", {
    type: "number",
    min: "15",
    step: "15",
    value: String(c.intervalo_segundos),
    oninput: (e: Event) =>
      (c.intervalo_segundos = Number((e.target as HTMLInputElement).value)),
  });
  const token = h("input", {
    type: "password",
    placeholder: v.jira_token_guardado
      ? t("•••••• guardado no cofre do Windows")
      : t("cole o token aqui"),
    autocomplete: "off",
  });

  const salvar = async () => {
    try {
      await form.gravar(async () => {
        await api.salvarIntegracoes(c);
        if (token.value.trim()) await api.guardarTokenJira(token.value);
      });
      avisar(t("Integrações salvas."));
      // A tela relê tudo do Rust ao redesenhar (o token nunca volta para a tela).
      redesenhar();
    } catch (erro) {
      avisarErro(erro);
    }
  };
  const esquecer = async () => {
    try {
      await api.esquecerTokenJira();
      // Aqui mesmo: com algo por salvar, este cartão continua o mesmo.
      token.placeholder = t("cole o token aqui");
      apagar.remove();
      redesenhar();
      avisar(t("Token apagado do cofre."));
    } catch (erro) {
      avisarErro(erro);
    }
  };
  const apagar = h("button", { class: "botao fantasma", onclick: esquecer }, t("Apagar o token"));

  const cartao = h(
    "section",
    { class: "cartao", oninput: form.mudou },
    h(
      "div",
      { class: "cartao-topo" },
      h("h2", null, t("Sua conta")),
      h("span", { class: "pequeno-texto" }, t("vale para todos os projetos")),
    ),
    campo(t("Endereço do Jira"), url),
    campo(t("Autenticação"), autenticacao),
    campo(t("E-mail (Jira Cloud)"), email),
    campo(
      t("Token do Jira"),
      token,
      t("Fica no Gerenciador de Credenciais do Windows, nunca num arquivo."),
    ),
    campo(
      t("Atualizar a cada (segundos)"),
      intervalo,
      t("Mínimo 15. Padrão 60."),
    ),
    h(
      "p",
      {
        class: `selo ${v.github_pronto ? "ok" : "aviso"}`,
        style: "align-self:flex-start",
      },
      v.github,
    ),
    h(
      "div",
      { class: "botoes" },
      h("button", { class: "botao primario", onclick: salvar }, t("Salvar")),
      v.jira_token_guardado ? apagar : null,
      form.situacao,
    ),
  );
  form.prender(cartao, cartao);
  return cartao;
}

function conteudo(v: VisaoIntegracoes, avisos: VisaoAvisos | null): HTMLElement[] {
  return [
    h(
      "header",
      { class: "cabecalho" },
      h("span", { class: "rotulo" }, t("Integrações")),
      h("h1", null, t("Jira e GitHub")),
      h(
        "p",
        { class: "suave-texto" },
        t("Traga as tasks do quadro do Jira e as issues do GitHub para a Entrada do projeto, atualizadas sozinhas. Cada item vira uma task com um clique."),
      ),
    ),
    h(
      "div",
      { class: "grade-2" },
      cartaoConta(v),
      estado.projeto?.preparado
        ? cartaoFontes(estado.projeto.config)
        : h(
            "p",
            { class: "vazio" },
            t("Abra (e prepare) um projeto para escolher de onde vêm as tasks dele."),
          ),
      avisos ? cartaoAvisos(avisos) : null,
    ),
  ];
}

/** Um aviso no Slack ou no Teams quando algo espera você. */
function cartaoAvisos(v: VisaoAvisos): HTMLElement {
  const chave = "integracoes/avisos";
  const emEdicao = guardado<HTMLElement>(chave);
  if (emEdicao) return emEdicao;
  const form = formulario(chave);
  const c = { ...v.config };
  const endereco = h("input", {
    type: "password",
    placeholder: v.canal ? t("•••••• guardado no cofre do Windows") : t("cole o endereço do webhook"),
    autocomplete: "off",
  });
  const marca = (rotulo: string, qual: keyof typeof c) =>
    h("label", { class: "opcao" }, h("input", { type: "checkbox", checked: c[qual], onchange: (e: Event) => (c[qual] = (e.target as HTMLInputElement).checked) }), h("span", null, rotulo));
  const fazer = async (acao: () => Promise<unknown>, pronto: string) => {
    try {
      await acao();
      avisar(pronto);
    } catch (erro) {
      avisarErro(erro);
    }
    redesenhar();
  };
  const salvar = () =>
    fazer(
      () =>
        form.gravar(async () => {
          if (endereco.value.trim()) await api.guardarWebhook(endereco.value);
          await api.salvarAvisos(c);
        }),
      t("Avisos salvos."),
    );
  const cartao = h(
    "section",
    { class: "cartao", oninput: form.mudou },
    h("div", { class: "cartao-topo" }, h("h2", null, t("Avisos no Slack ou no Teams")), v.canal ? h("span", { class: "selo ok" }, v.canal) : h("span", { class: "selo" }, t("desligado"))),
    h("p", { class: "suave-texto" }, t("Uma mensagem no canal quando um agente pergunta, falha ou termina. Vão só o nome do projeto, o título da task e o que aconteceu: nem código, nem spec.")),
    campo(t("Endereço do webhook"), endereco, t("No Slack, crie um Incoming Webhook. No Teams, um fluxo que publica no canal quando recebe um webhook. O endereço fica no cofre do Windows.")),
    marca(t("Quando um agente pergunta algo"), "perguntas"),
    marca(t("Quando uma execução falha"), "falhas"),
    marca(t("Quando uma execução termina"), "fins"),
    marca(t("Só quando o Crivo não está na frente"), "so_longe"),
    v.ultimo_erro ? h("p", { class: "aviso-script erro" }, t("O último aviso não chegou: {erro}", { erro: traduzir(v.ultimo_erro) })) : null,
    h(
      "div",
      { class: "botoes" },
      h("button", { class: "botao primario", onclick: () => void salvar() }, t("Salvar")),
      v.canal ? h("button", { class: "botao secundario", onclick: () => void fazer(() => api.testarAviso(), t("Mensagem de teste enviada.")) }, t("Testar")) : null,
      v.canal ? h("button", { class: "botao fantasma", onclick: () => void fazer(() => api.esquecerWebhook(), t("Endereço apagado do cofre.")) }, t("Apagar o endereço")) : null,
      form.situacao,
    ),
  );
  form.prender(cartao, cartao);
  return cartao;
}

type ConfigIntegracoesAuth = "bearer" | "basico";

/** O quadro/JQL e o repositório deste projeto (gravados no projeto.json). */
function cartaoFontes(config: ConfigProjeto): HTMLElement {
  const chave = `integracoes/fontes/${pastaAtual()}`;
  const emEdicao = guardado<HTMLElement>(chave);
  if (emEdicao) return emEdicao;
  const form = formulario(chave);
  const copia: ConfigProjeto = structuredClone(config);
  const f = copia.fontes;
  const texto = (valor: string, dica: string, mudar: (v: string) => void) =>
    h("input", {
      type: "text",
      value: valor,
      placeholder: dica,
      oninput: (e: Event) => mudar((e.target as HTMLInputElement).value),
    });
  const salvar = async () => {
    try {
      // Sobre a config de agora: a equipe pode ter mudado enquanto isto estava aberto.
      const atual = estado.projeto?.config ?? config;
      await form.gravar(() => api.salvarConfig(pastaAtual(), aplicarMudancas(config, copia, atual)));
      await recarregarProjeto();
      avisar(t("Fontes do projeto salvas. Buscando…"));
    } catch (erro) {
      avisarErro(erro);
    }
  };
  const cartao = h(
    "section",
    { class: "cartao", oninput: form.mudou },
    h(
      "div",
      { class: "cartao-topo" },
      h("h2", null, t("Fontes de {v}", { v: estado.projeto?.nome ?? "" })),
      h("span", { class: "pequeno-texto" }, t(".memoria/projeto.json")),
    ),
    campo(
      t("Quadro do Jira (id)"),
      texto(
        f.jira_quadro,
        t("ex.: 42 (o número na URL do board)"),
        (v) => (f.jira_quadro = v),
      ),
    ),
    campo(
      "JQL",
      texto(
        f.jira_jql,
        "project = ABC AND assignee = currentUser() AND statusCategory != Done",
        (v) => (f.jira_jql = v),
      ),
      t("Com quadro, filtra o quadro; sem quadro, é a busca inteira."),
    ),
    campo(
      t("Repositório do GitHub"),
      texto(
        f.github_repositorio,
        "dono/repositorio",
        (v) => (f.github_repositorio = v),
      ),
    ),
    campo(
      t("Filtro do GitHub"),
      texto(
        f.github_filtro,
        t("is:open assignee:@me"),
        (v) => (f.github_filtro = v),
      ),
    ),
    h(
      "div",
      { class: "botoes" },
      h(
        "button",
        { class: "botao primario", onclick: salvar },
        t("Salvar fontes"),
      ),
      form.situacao,
    ),
  );
  form.prender(cartao, cartao);
  return cartao;
}

// --- A Entrada, na Visão do projeto ---------------------------------------------------

/** Quantos itens aparecem antes de "Mostrar todos". */
const PRIMEIROS = 6;

/** A Entrada, na Visão geral. Trocada no lugar a cada evento "entrada". */
export function secaoEntrada(): HTMLElement {
  const v: VisaoEntrada | null =
    estado.entrada && estado.entrada.pasta === estado.projeto?.pasta
      ? estado.entrada
      : null;
  const secao = h("section", { class: "secao", id: "secao-entrada" });
  if (!v || !v.configurada) {
    secao.append(
      h(
        "div",
        { class: "secao-topo" },
        h("h2", null, t("Entrada")),
        h(
          "button",
          { class: "botao secundario pequeno", onclick: () => definir({ tela: "integracoes", visao: null }) },
          t("Configurar Jira e GitHub"),
        ),
      ),
      h("p", { class: "secao-vazia" }, t("Traga as tasks do Jira e as issues do GitHub para cá.")),
    );
    return secao;
  }
  const quando = v.atualizado_em
    ? t("atualizado {v} · a cada {intervalo_segundos}s", { v: dataCurta(v.atualizado_em), intervalo_segundos: v.intervalo_segundos })
    : "";
  const { campo, conta, lista } = comPesquisa(v);
  secao.append(
    h(
      "div",
      { class: "secao-topo" },
      h("h2", null, t("Entrada"), conta),
      h(
        "div",
        { class: "botoes" },
        v.itens.length ? campo : null,
        h(
          "button",
          {
            class: "icone-botao",
            title: [t("Atualizar"), quando].filter(Boolean).join("\n"),
            "aria-label": t("Atualizar"),
            onclick: () => void api.atualizarEntrada().then(() => avisar(t("Buscando…"))),
          },
          icone("atualizar", 16),
        ),
      ),
    ),
    ...v.erros.map((e) => h("p", { class: "secao-vazia", style: "color:var(--erro)" }, traduzir(e))),
    v.itens.length ? lista : h("p", { class: "secao-vazia" }, t("Nada na Entrada.")),
  );
  return secao;
}

/** O que está escrito na pesquisa da Entrada, se a lista está inteira, e de que projeto. (Só da tela.) */
let pesquisa = { pasta: "", texto: "", todos: false };

/** O item tem todas as palavras da pesquisa, em qualquer ordem e em qualquer campo à vista? */
function combina(i: ItemDaEntrada, texto: string): boolean {
  return temTodasAsPalavras([i.origem, i.chave, i.titulo, i.estado, i.tipo, i.responsavel, ...i.etiquetas], texto);
}

/** O campo de pesquisa, a conta ao lado do título e a lista. Digitar troca só a lista e a conta. */
function comPesquisa(v: VisaoEntrada): { campo: HTMLElement; conta: HTMLElement; lista: HTMLElement } {
  if (pesquisa.pasta !== v.pasta) pesquisa = { pasta: v.pasta, texto: "", todos: false };
  // Com uma fonte só, dizer "Jira" em toda linha não ajuda.
  const variasFontes = new Set(v.itens.map((i) => i.origem)).size > 1;
  const lista = h("div");
  const conta = h("span", { class: "conta", role: "status" });
  const filtrar = () => {
    const pesquisando = pesquisa.texto.trim() !== "";
    const itens = v.itens.filter((i) => combina(i, pesquisa.texto));
    const aVista = pesquisando || pesquisa.todos ? itens : itens.slice(0, PRIMEIROS);
    conta.textContent = pesquisando ? t("{v} de {total}", { v: itens.length, total: v.itens.length }) : v.itens.length ? String(v.itens.length) : "";
    const mostrarTodos = () => {
      pesquisa.todos = true;
      filtrar();
      // O botão sai da tela: o foco segue para o primeiro item que apareceu.
      lista.querySelectorAll<HTMLElement>("li")[PRIMEIROS]?.querySelector("button")?.focus({ preventScroll: true });
    };
    trocar(
      lista,
      itens.length
        ? h("ul", { class: "linhas" }, aVista.map((i) => itemDaEntrada(i, variasFontes)))
        : h("p", { class: "secao-vazia" }, t("Nada encontrado. A Entrada traz até 50 itens de cada fonte: para trazer outros, mude a JQL ou o filtro em Jira e GitHub.")),
      aVista.length < itens.length ? h("button", { class: "botao fantasma pequeno mostrar-todos", onclick: mostrarTodos }, t("Mostrar todos ({n})", { n: itens.length })) : null,
    );
  };
  const campo = h("input", {
    type: "search",
    id: "pesquisa-entrada",
    value: pesquisa.texto,
    placeholder: t("Pesquisar na Entrada"),
    title: t("Pesquisar por chave, título, status, responsável…"),
    "aria-label": t("Pesquisar na Entrada"),
    spellcheck: "false",
    oninput: () => {
      pesquisa.texto = campo.value;
      filtrar();
    },
    onkeydown: (e: KeyboardEvent) => {
      if (e.key !== "Escape" || !campo.value) return;
      e.preventDefault();
      campo.value = pesquisa.texto = "";
      filtrar();
    },
  });
  filtrar();
  // A Entrada se atualiza sozinha e troca a seção: quem está digitando não perde o cursor.
  const antigo = document.activeElement;
  if (antigo instanceof HTMLInputElement && antigo.id === campo.id) {
    const { selectionStart, selectionEnd } = antigo;
    queueMicrotask(() => {
      campo.focus({ preventScroll: true });
      campo.setSelectionRange(selectionStart, selectionEnd);
    });
  }
  return { campo, conta, lista };
}

function itemDaEntrada(i: ItemDaEntrada, comFonte: boolean): HTMLElement {
  const criar = async () => {
    try {
      const visao = await api.criarTaskDeItem(pastaAtual(), i);
      await recarregarProjeto();
      await abrirTask(visao.task.id);
    } catch (erro) {
      avisarErro(erro);
    }
  };
  const fonte = i.origem === "jira" ? t("Jira") : t("GitHub");
  return h(
    "li",
    { class: "linha linha-entrada" },
    h("span", { class: "mono", title: fonte }, i.chave),
    h(
      "span",
      { class: "principal" },
      h("span", { class: "titulo" }, i.titulo, i.mudou ? h("span", { class: "selo aviso" }, t("novo / mudou")) : null),
      h("span", { class: "detalhe" }, [comFonte ? fonte : "", i.responsavel, dataCurta(i.atualizado_em), i.etiquetas.join(", ")].filter(Boolean).join(" · ")),
    ),
    h("span", { class: "detalhe" }, i.estado),
    i.task_id
      ? h("button", { class: "botao fantasma pequeno", onclick: () => abrirTask(i.task_id!) }, t("Abrir task"))
      : h("button", { class: "botao secundario pequeno", onclick: criar }, t("Criar task")),
  );
}
