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
    h("p", { class: "vazio" }, "Carregando…"),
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
    placeholder: "https://suaempresa.atlassian.net",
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
      "Token pessoal (Jira Server / Data Center)",
    ),
    h(
      "option",
      { value: "basico", selected: c.jira_autenticacao === "basico" },
      "E-mail + API token (Jira Cloud)",
    ),
  );
  const email = h("input", {
    type: "email",
    value: c.jira_email,
    placeholder: "só no Jira Cloud",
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
      ? "•••••• guardado no cofre do Windows"
      : "cole o token aqui",
    autocomplete: "off",
  });

  const salvar = async () => {
    try {
      let nova = await api.salvarIntegracoes(c);
      if (token.value.trim()) nova = await api.guardarTokenJira(token.value);
      avisar("Integrações salvas.");
      desenharDeNovo(nova);
    } catch (erro) {
      avisarErro(erro);
    }
  };
  const esquecer = async () => {
    try {
      desenharDeNovo(await api.esquecerTokenJira());
      avisar("Token apagado do cofre.");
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
      h("span", { class: "rotulo" }, "Integrações"),
      h("h1", null, "Jira e GitHub"),
      h(
        "p",
        { class: "suave-texto" },
        "Traga as tasks do quadro do Jira e as issues do GitHub para a Entrada do projeto, atualizadas sozinhas. Cada item vira uma task com um clique.",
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
          h("h2", null, "Sua conta"),
          h("span", { class: "pequeno-texto" }, "vale para todos os projetos"),
        ),
        campo("Endereço do Jira", url),
        campo("Autenticação", autenticacao),
        campo("E-mail (Jira Cloud)", email),
        campo(
          "Token do Jira",
          token,
          "Fica no Gerenciador de Credenciais do Windows, nunca num arquivo.",
        ),
        campo(
          "Atualizar a cada (segundos)",
          intervalo,
          "Mínimo 15. Padrão 60.",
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
          h("button", { class: "botao primario", onclick: salvar }, "Salvar"),
          v.jira_token_guardado
            ? h(
                "button",
                { class: "botao fantasma", onclick: esquecer },
                "Apagar o token",
              )
            : null,
        ),
      ),
      estado.projeto?.preparado
        ? cartaoFontes(estado.projeto.config)
        : h(
            "p",
            { class: "vazio" },
            "Abra (e prepare) um projeto para escolher de onde vêm as tasks dele.",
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
      avisar("Fontes do projeto salvas. Buscando…");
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
      h("h2", null, `Fontes de ${estado.projeto?.nome ?? ""}`),
      h("span", { class: "pequeno-texto" }, ".memoria/projeto.json"),
    ),
    campo(
      "Quadro do Jira (id)",
      texto(
        f.jira_quadro,
        "ex.: 42 (o número na URL do board)",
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
      "Com quadro, filtra o quadro; sem quadro, é a busca inteira.",
    ),
    campo(
      "Repositório do GitHub",
      texto(
        f.github_repositorio,
        "dono/repositorio",
        (v) => (f.github_repositorio = v),
      ),
    ),
    campo(
      "Filtro do GitHub",
      texto(
        f.github_filtro,
        "is:open assignee:@me",
        (v) => (f.github_filtro = v),
      ),
    ),
    h(
      "div",
      { class: "botoes" },
      h(
        "button",
        { class: "botao primario", onclick: salvar },
        "Salvar fontes",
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
      h("h2", null, "Entrada"),
      h("span", { class: "ponto-vivo", title: "atualiza sozinha" }),
    ),
    h(
      "div",
      { class: "botoes" },
      v?.atualizado_em
        ? h(
            "span",
            { class: "pequeno-texto" },
            `atualizado ${dataCurta(v.atualizado_em)} · a cada ${v.intervalo_segundos}s`,
          )
        : null,
      h(
        "button",
        {
          class: "botao fantasma pequeno",
          onclick: () =>
            void api.atualizarEntrada().then(() => avisar("Buscando…")),
        },
        "Atualizar",
      ),
    ),
  );
  if (!v || !v.configurada) {
    cartao.append(
      topo,
      h(
        "p",
        { class: "suave-texto" },
        "Traga as tasks do Jira e as issues do GitHub deste projeto. ",
      ),
      h(
        "button",
        {
          class: "botao secundario",
          style: "align-self:flex-start",
          onclick: () => definir({ tela: "integracoes", visao: null }),
        },
        "Configurar Jira e GitHub",
      ),
    );
    return cartao;
  }
  cartao.append(
    topo,
    ...v.erros.map((e) =>
      h("p", { class: "pequeno-texto", style: "color:var(--erro)" }, e),
    ),
    v.itens.length
      ? h("ul", { class: "lista" }, v.itens.map(itemDaEntrada))
      : h("p", { class: "vazio" }, "Nada na Entrada."),
  );
  return cartao;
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
          i.origem === "jira" ? "Jira" : "GitHub",
        ),
        h("strong", { class: "mono" }, i.chave),
        i.mudou ? h("span", { class: "selo aviso" }, "novo / mudou") : null,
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
          "Abrir task",
        )
      : h(
          "button",
          { class: "botao primario pequeno", onclick: criar },
          "Criar task",
        ),
  );
}
