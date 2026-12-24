/**
 * Jira e GitHub: a configuração das integrações e a Entrada (as tasks e issues
 * do projeto aberto, atualizadas ao vivo).
 *
 * - Sua configuração (vale para todos os projetos): endereço e autenticação do
 *   Jira (o token vai para o Gerenciador de Credenciais do Windows), o GitHub
 *   pelo `gh` e o intervalo de atualização.
 * - Do projeto (`projeto.json` › fontes): o quadro/JQL do Jira e o repositório
 *   do GitHub.
 * - A Entrada aparece na Visão do projeto (`cartaoEntrada`), e o evento
 *   "entrada" troca só esse cartão, sem redesenhar a tela.
 *
 * O lado do Rust: integracoes.rs (buscar) e entrada.rs (ao vivo).
 */

import { abrirTask, recarregarProjeto } from "../acoes.js";
import { aoEventoEntrada, api } from "../api.js";
import { avisar, avisarErro } from "../componentes/avisos.js";
import { dataCurta, h, trocar } from "../dom.js";
import { definir, estado, pastaAtual } from "../estado.js";
import type {
  ConfigProjeto,
  ItemDaEntrada,
  VisaoEntrada,
  VisaoIntegracoes,
} from "../tipos.js";
import { t, traduzir } from "../i18n.js";

/** Liga o evento da Entrada (uma vez, em main.ts). */
export async function iniciarEntrada(): Promise<void> {
  await aoEventoEntrada((v) => {
    // Sem redesenhar a tela (o editor da spec perderia o cursor): só o cartão.
    definir({ entrada: v }, false);
    document.getElementById("cartao-entrada")?.replaceWith(cartaoEntrada());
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
  api
    .lerIntegracoes()
    .then((v) => trocar(pagina, ...conteudo(v)))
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

function conteudo(v: VisaoIntegracoes): HTMLElement[] {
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
      let nova = await api.salvarIntegracoes(c);
      if (token.value.trim()) nova = await api.guardarTokenJira(token.value);
      avisar(t("Integrações salvas."));
      desenharDeNovo(nova);
    } catch (erro) {
      avisarErro(erro);
    }
  };
  const esquecer = async () => {
    try {
      desenharDeNovo(await api.esquecerTokenJira());
      avisar(t("Token apagado do cofre."));
    } catch (erro) {
      avisarErro(erro);
    }
  };
  // A tela relê tudo do Rust ao redesenhar (o token nunca volta para a tela).
  const desenharDeNovo = (_nova: VisaoIntegracoes) => definir({});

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
      h(
        "section",
        { class: "cartao" },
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
          v.jira_token_guardado
            ? h(
                "button",
                { class: "botao fantasma", onclick: esquecer },
                t("Apagar o token"),
              )
            : null,
        ),
      ),
      estado.projeto?.preparado
        ? cartaoFontes(estado.projeto.config)
        : h(
            "p",
            { class: "vazio" },
            t("Abra (e prepare) um projeto para escolher de onde vêm as tasks dele."),
          ),
    ),
  ];
}

type ConfigIntegracoesAuth = "bearer" | "basico";

/** O quadro/JQL e o repositório deste projeto (gravados no projeto.json). */
function cartaoFontes(config: ConfigProjeto): HTMLElement {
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
      await api.salvarConfig(pastaAtual(), copia);
      await recarregarProjeto();
      avisar(t("Fontes do projeto salvas. Buscando…"));
    } catch (erro) {
      avisarErro(erro);
    }
  };
  return h(
    "section",
    { class: "cartao" },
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
    ),
  );
}

// --- A Entrada, na Visão do projeto ---------------------------------------------------

/** O cartão da Entrada. Trocado no lugar a cada evento "entrada". */
export function cartaoEntrada(): HTMLElement {
  const v: VisaoEntrada | null =
    estado.entrada && estado.entrada.pasta === estado.projeto?.pasta
      ? estado.entrada
      : null;
  const cartao = h("section", { class: "cartao", id: "cartao-entrada" });
  const topo = h(
    "div",
    { class: "cartao-topo" },
    h(
      "div",
      { class: "botoes" },
      h("h2", null, t("Entrada")),
      h("span", { class: "ponto-vivo", title: t("atualiza sozinha") }),
    ),
    h(
      "div",
      { class: "botoes" },
      v?.atualizado_em
        ? h(
            "span",
            { class: "pequeno-texto" },
            t("atualizado {v} · a cada {intervalo_segundos}s", { v: dataCurta(v.atualizado_em), intervalo_segundos: v.intervalo_segundos }),
          )
        : null,
      h(
        "button",
        {
          class: "botao fantasma pequeno",
          onclick: () =>
            void api.atualizarEntrada().then(() => avisar(t("Buscando…"))),
        },
        t("Atualizar"),
      ),
    ),
  );
  if (!v || !v.configurada) {
    cartao.append(
      topo,
      h(
        "p",
        { class: "suave-texto" },
        t("Traga as tasks do Jira e as issues do GitHub para cá."),
      ),
      h(
        "button",
        {
          class: "botao secundario",
          style: "align-self:flex-start",
          onclick: () => definir({ tela: "integracoes", visao: null }),
        },
        t("Configurar Jira e GitHub"),
      ),
    );
    return cartao;
  }
  cartao.append(
    topo,
    ...v.erros.map((e) =>
      h("p", { class: "pequeno-texto", style: "color:var(--erro)" }, traduzir(e)),
    ),
    ...(v.itens.length ? comPesquisa(v) : [h("p", { class: "vazio" }, t("Nada na Entrada."))]),
  );
  return cartao;
}

/** O que está escrito na pesquisa da Entrada, e de que projeto. (Só da tela.) */
let pesquisa = { pasta: "", texto: "" };

const semAcento = (s: string): string => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

/** O item tem todas as palavras da pesquisa, em qualquer ordem e em qualquer campo à vista? */
function combina(i: ItemDaEntrada, texto: string): boolean {
  const alvo = semAcento([i.origem, i.chave, i.titulo, i.estado, i.tipo, i.responsavel, ...i.etiquetas].join(" "));
  return semAcento(texto).split(/\s+/).every((palavra) => alvo.includes(palavra));
}

/** O campo de pesquisa e a lista. Digitar troca só a lista. */
function comPesquisa(v: VisaoEntrada): HTMLElement[] {
  if (pesquisa.pasta !== v.pasta) pesquisa = { pasta: v.pasta, texto: "" };
  const lista = h("div");
  const conta = h("span", { class: "pequeno-texto", role: "status" });
  const filtrar = () => {
    const itens = v.itens.filter((i) => combina(i, pesquisa.texto));
    conta.textContent = pesquisa.texto.trim() ? t("{v} de {total}", { v: itens.length, total: v.itens.length }) : "";
    trocar(
      lista,
      itens.length
        ? h("ul", { class: "lista" }, itens.map(itemDaEntrada))
        : h("p", { class: "vazio" }, t("Nada encontrado. A Entrada traz até 50 itens de cada fonte: para trazer outros, mude a JQL ou o filtro em Jira e GitHub.")),
    );
  };
  const campo = h("input", {
    type: "search",
    id: "pesquisa-entrada",
    value: pesquisa.texto,
    placeholder: t("Pesquisar por chave, título, status, responsável…"),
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
  // A Entrada se atualiza sozinha e troca o cartão: quem está digitando não perde o cursor.
  const antigo = document.activeElement;
  if (antigo instanceof HTMLInputElement && antigo.id === campo.id) {
    const { selectionStart, selectionEnd } = antigo;
    queueMicrotask(() => {
      campo.focus({ preventScroll: true });
      campo.setSelectionRange(selectionStart, selectionEnd);
    });
  }
  return [h("div", { class: "pesquisa-entrada" }, campo, conta), lista];
}

function itemDaEntrada(i: ItemDaEntrada): HTMLElement {
  const criar = async () => {
    try {
      const visao = await api.criarTaskDeItem(pastaAtual(), i);
      await recarregarProjeto();
      await abrirTask(visao.task.id);
    } catch (erro) {
      avisarErro(erro);
    }
  };
  return h(
    "li",
    null,
    h(
      "div",
      null,
      h(
        "div",
        { class: "botoes" },
        h(
          "span",
          { class: `selo ${i.origem === "jira" ? "destaque" : ""}` },
          i.origem === "jira" ? t("Jira") : t("GitHub"),
        ),
        h("strong", { class: "mono" }, i.chave),
        i.mudou ? h("span", { class: "selo aviso" }, t("novo / mudou")) : null,
      ),
      h("div", null, i.titulo),
      h(
        "div",
        { class: "pequeno-texto" },
        [
          i.estado,
          i.responsavel,
          i.etiquetas.join(", "),
          dataCurta(i.atualizado_em),
        ]
          .filter(Boolean)
          .join(" · "),
      ),
    ),
    i.task_id
      ? h(
          "button",
          {
            class: "botao secundario pequeno",
            onclick: () => abrirTask(i.task_id!),
          },
          t("Abrir task"),
        )
      : h(
          "button",
          { class: "botao primario pequeno", onclick: criar },
          t("Criar task"),
        ),
  );
}
