/**
 * Jira e GitHub: a configuração das integrações.
 *
 * - Sua conta (vale para todos os projetos): endereço e autenticação do Jira (o token
 *   vai para o Gerenciador de Credenciais do Windows), o GitHub pelo `gh` e o
 *   intervalo de atualização.
 * - Do projeto (`projeto.json` › fontes): o quadro/JQL do Jira e o repositório do GitHub.
 * - Os avisos no Slack ou no Teams.
 *
 * O que chega aparece na Visão geral (componentes/entrada.ts).
 */

import { recarregarProjeto } from "../acoes/projeto.js";
import { api } from "../api.js";
import { avisar, tentar } from "../componentes/avisos.js";
import { caixa, campo, numero, seletor, texto } from "../componentes/campos.js";
import { aplicarMudancas, cartaoComSalvar, type Formulario, redesenhar } from "../componentes/nao-salvo.js";
import { cabecalho, paginaQueBusca } from "../componentes/pagina.js";
import { type Filho, h } from "../dom.js";
import { estado, pastaAtual } from "../estado.js";
import { t, traduzir } from "../i18n.js";
import type { ConfigProjeto, VisaoAvisos, VisaoIntegracoes } from "../tipos.js";

export function desenharIntegracoes(): HTMLElement {
  // Os avisos são do PC em que o Crivo roda: ao controlar outro, o cartão não aparece.
  return paginaQueBusca(Promise.all([api.lerIntegracoes(), estado.outroPc ? null : api.lerAvisos()]), ([v, avisos]) => [
    cabecalho(t("Integrações"), t("Jira e GitHub"), t("Traga as tasks do quadro do Jira e as issues do GitHub para a Entrada do projeto, atualizadas sozinhas. Cada item vira uma task com um clique.")),
    h(
      "div",
      { class: "grade-2" },
      cartaoConta(v),
      estado.projeto?.preparado ? cartaoFontes(estado.projeto.config) : h("p", { class: "vazio" }, t("Abra (e prepare) um projeto para escolher de onde vêm as tasks dele.")),
      avisos ? cartaoAvisos(avisos) : null,
    ),
  ]);
}

const topo = (titulo: string, lado: Filho) => h("div", { class: "cartao-topo" }, h("h2", null, titulo), lado);

/** Um segredo do cofre: a tela nunca o recebe de volta, só sabe se há um. */
const segredo = (guardado: boolean, pedir: string) => h("input", { type: "password", placeholder: guardado ? t("•••••• guardado no cofre do Windows") : pedir, autocomplete: "off" });

const botaoSalvar = (salvar: () => unknown, form: Formulario, rotulo: string, ...outros: Filho[]) =>
  h("div", { class: "botoes" }, h("button", { class: "botao primario", onclick: salvar }, rotulo), outros, form.situacao);

/** O Jira, o GitHub e o intervalo: valem para todos os projetos. */
function cartaoConta(v: VisaoIntegracoes): HTMLElement {
  return cartaoComSalvar("integracoes/conta", (form) => {
    const c = { ...v.config };
    const token = segredo(v.jira_token_guardado, t("cole o token aqui"));
    const salvar = () =>
      tentar(async () => {
        await form.gravar(async () => {
          await api.salvarIntegracoes(c);
          if (token.value.trim()) await api.guardarTokenJira(token.value);
        });
        avisar(t("Integrações salvas."));
        redesenhar(); // relê tudo do Rust
      });
    const esquecer = () =>
      tentar(async () => {
        await api.esquecerTokenJira();
        // Aqui mesmo: com algo por salvar, este cartão continua o mesmo.
        token.placeholder = t("cole o token aqui");
        apagar.remove();
        redesenhar();
        avisar(t("Token apagado do cofre."));
      });
    const apagar = h("button", { class: "botao fantasma", onclick: esquecer }, t("Apagar o token"));
    return [
      topo(t("Sua conta"), h("span", { class: "pequeno-texto" }, t("vale para todos os projetos"))),
      campo(t("Endereço do Jira"), texto(c.jira_url, (x) => (c.jira_url = x), { type: "url", placeholder: t("https://suaempresa.atlassian.net") })),
      campo(
        t("Autenticação"),
        seletor(
          [
            ["bearer", t("Token pessoal (Jira Server / Data Center)")],
            ["basico", t("E-mail + API token (Jira Cloud)")],
          ],
          c.jira_autenticacao,
          (x) => (c.jira_autenticacao = x),
        ),
      ),
      campo(t("E-mail (Jira Cloud)"), texto(c.jira_email, (x) => (c.jira_email = x), { type: "email", placeholder: t("só no Jira Cloud") })),
      campo(t("Token do Jira"), token, t("Fica no Gerenciador de Credenciais do Windows, nunca num arquivo.")),
      campo(t("Atualizar a cada (segundos)"), numero(c.intervalo_segundos, (x) => (c.intervalo_segundos = x), { min: "15", step: "15" }), t("Mínimo 15. Padrão 60.")),
      h("p", { class: `selo ${v.github_pronto ? "ok" : "aviso"}`, style: "align-self:flex-start" }, v.github),
      botaoSalvar(salvar, form, t("Salvar"), v.jira_token_guardado ? apagar : null),
    ];
  });
}

/** O quadro/JQL e o repositório deste projeto (gravados no projeto.json). */
function cartaoFontes(config: ConfigProjeto): HTMLElement {
  return cartaoComSalvar(`integracoes/fontes/${pastaAtual()}`, (form) => {
    const copia = structuredClone(config);
    const f = copia.fontes;
    const linha = (rotulo: string, chave: keyof typeof f, placeholder: string, dica?: string) => campo(rotulo, texto(f[chave], (x) => (f[chave] = x), { placeholder }), dica);
    const salvar = () =>
      tentar(async () => {
        // Sobre a config de agora: a equipe pode ter mudado enquanto isto estava aberto.
        await form.gravar(() => api.salvarConfig(pastaAtual(), aplicarMudancas(config, copia, estado.projeto?.config ?? config)));
        await recarregarProjeto();
        avisar(t("Fontes do projeto salvas. Buscando…"));
      });
    return [
      topo(t("Fontes de {v}", { v: estado.projeto?.nome ?? "" }), h("span", { class: "pequeno-texto" }, t(".memoria/projeto.json"))),
      linha(t("Quadro do Jira (id)"), "jira_quadro", t("ex.: 42 (o número na URL do board)")),
      linha("JQL", "jira_jql", "project = ABC AND assignee = currentUser() AND statusCategory != Done", t("Com quadro, filtra o quadro; sem quadro, é a busca inteira.")),
      linha(t("Repositório do GitHub"), "github_repositorio", "dono/repositorio"),
      linha(t("Filtro do GitHub"), "github_filtro", t("is:open assignee:@me")),
      botaoSalvar(salvar, form, t("Salvar fontes")),
    ];
  });
}

/** Um aviso no Slack ou no Teams quando algo espera você. */
function cartaoAvisos(v: VisaoAvisos): HTMLElement {
  return cartaoComSalvar("integracoes/avisos", (form) => {
    const c = { ...v.config };
    const endereco = segredo(Boolean(v.canal), t("cole o endereço do webhook"));
    const marca = (rotulo: string, qual: keyof typeof c) => caixa(rotulo, c[qual], (x) => (c[qual] = x));
    const fazer = (acao: () => Promise<unknown>, pronto: string) => async () => {
      await tentar(async () => {
        await acao();
        avisar(pronto);
      });
      redesenhar();
    };
    const gravar = () =>
      form.gravar(async () => {
        if (endereco.value.trim()) await api.guardarWebhook(endereco.value);
        await api.salvarAvisos(c);
      });
    return [
      topo(t("Avisos no Slack ou no Teams"), v.canal ? h("span", { class: "selo ok" }, v.canal) : h("span", { class: "selo" }, t("desligado"))),
      h("p", { class: "suave-texto" }, t("Uma mensagem no canal quando um agente pergunta, falha ou termina. Vão só o nome do projeto, o título da task e o que aconteceu: nem código, nem spec.")),
      campo(t("Endereço do webhook"), endereco, t("No Slack, crie um Incoming Webhook. No Teams, um fluxo que publica no canal quando recebe um webhook. O endereço fica no cofre do Windows.")),
      marca(t("Quando um agente pergunta algo"), "perguntas"),
      marca(t("Quando uma execução falha"), "falhas"),
      marca(t("Quando uma execução termina"), "fins"),
      marca(t("Só quando o Crivo não está na frente"), "so_longe"),
      v.ultimo_erro ? h("p", { class: "aviso-script erro" }, t("O último aviso não chegou: {erro}", { erro: traduzir(v.ultimo_erro) })) : null,
      botaoSalvar(
        fazer(gravar, t("Avisos salvos.")),
        form,
        t("Salvar"),
        v.canal
          ? [
              h("button", { class: "botao secundario", onclick: fazer(api.testarAviso, t("Mensagem de teste enviada.")) }, t("Testar")),
              h("button", { class: "botao fantasma", onclick: fazer(api.esquecerWebhook, t("Endereço apagado do cofre.")) }, t("Apagar o endereço")),
            ]
          : null,
      ),
    ];
  });
}
