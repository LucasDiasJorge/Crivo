/** O que vale para o projeto inteiro: testes, checagens, gasto e o QA com o projeto no ar. */

import { caixa, campo, numero, texto } from "../../componentes/campos.js";
import { type Filho, h, trocar } from "../../dom.js";
import { noWorkspace } from "../../estado.js";
import { t } from "../../i18n.js";
import type { ConfigProjeto } from "../../tipos.js";

const cartao = (titulo: string, ...filhos: Filho[]) => h("section", { class: "cartao", style: "margin-bottom:24px" }, h("h2", null, titulo), filhos);
const campos = (...filhos: Filho[]) => h("div", { class: "campos" }, filhos);

export function cartoesDoProjeto(config: ConfigProjeto, mudou: () => void): Filho {
  // Num workspace, teste, branch base, nota, executáveis e checagens são os dos
  // projetos (workspace::com_a_dos_projetos): não há o que ajustar aqui.
  return [noWorkspace() ? null : [cartaoProjeto(config), cartaoChecagens(config, mudou)], cartaoGastoEQuedas(config), cartaoQaRodando(config)];
}

function cartaoProjeto(config: ConfigProjeto): HTMLElement {
  return cartao(
    t("Projeto"),
    campos(
      campo(t("Comando de teste (gate de Implementar)"), texto(config.comando_teste, (v) => (config.comando_teste = v), { placeholder: t("cargo test") })),
      campo(t("Branch base (diff do Revisor)"), texto(config.branch_base, (v) => (config.branch_base = v), { placeholder: "main" })),
      campo(t("Nota mínima da revisão (0–10)"), numero(config.nota_minima, (v) => (config.nota_minima = v), { step: "0.5" })),
      campo(t("Limite do diff (caracteres)"), numero(config.limite_diff, (v) => (config.limite_diff = v), { step: "1000" })),
      campo(t("Contrato da API (arquivo OpenAPI)"), texto(config.contrato_api, (v) => (config.contrato_api = v), { placeholder: "docs/openapi.yaml" })),
      campo(t("Preparar a cópia do código de uma task"), texto(config.comando_copia, (v) => (config.comando_copia = v), { placeholder: "npm ci" })),
      campo(t("Executável do claude (vazio = PATH)"), texto(config.executavel_claude, (v) => (config.executavel_claude = v), { placeholder: "" })),
      campo(t("Executável do copilot (vazio = PATH)"), texto(config.executavel_copilot, (v) => (config.executavel_copilot = v), { placeholder: "" })),
    ),
    h("p", { class: "pequeno-texto" }, t("Com o contrato da API preenchido, o gate compara o de antes e o de agora e trava se a mudança quebrar quem usa a API.")),
  );
}

/** Lint, tipos e formatação: rodam com os testes, antes de o Revisor gastar tokens. */
function cartaoChecagens(config: ConfigProjeto, mudou: () => void): HTMLElement {
  const lista = h("div", { class: "coluna" });
  const mudar = (fazer: () => unknown) => () => {
    fazer();
    mudou();
    desenhar();
  };
  const desenhar = () =>
    trocar(
      lista,
      config.checagens.map((c, i) =>
        h(
          "div",
          { class: "linha-checagem" },
          texto(c.nome, (v) => (c.nome = v), { "aria-label": t("Nome da checagem"), placeholder: t("Lint") }),
          texto(c.comando, (v) => (c.comando = v), { class: "mono", "aria-label": t("Comando"), placeholder: "npm run lint" }),
          h("button", { type: "button", class: "botao fantasma pequeno", onclick: mudar(() => config.checagens.splice(i, 1)) }, t("Tirar")),
        ),
      ),
    );
  desenhar();
  return cartao(
    t("Checagens antes do Revisor"),
    h("p", { class: "suave-texto" }, t("Lint, tipos, formatação: comandos que rodam junto dos testes. O que eles pegam, o Desenvolvedor corrige antes, e o Revisor não gasta tokens com isso.")),
    lista,
    h("div", { class: "botoes" }, h("button", { type: "button", class: "botao secundario pequeno", onclick: mudar(() => config.checagens.push({ nome: "", comando: "" })) }, t("+ Checagem"))),
  );
}

/** O teto por task e o que fazer quando a conexão ou o limite de uso caem. */
function cartaoGastoEQuedas(config: ConfigProjeto): HTMLElement {
  return cartao(
    t("Gasto e quedas"),
    campos(
      campo(t("Teto de gasto por task, em dólares (0 = sem teto)"), numero(config.teto_usd, (v) => (config.teto_usd = v), { min: "0", step: "0.5" })),
      campo(t("Tentar de novo quando a rede ou o limite caem (vezes)"), numero(config.tentativas, (v) => (config.tentativas = v), { min: "0", step: "1", max: "5" })),
    ),
    h("p", { class: "pequeno-texto" }, t("No teto, os agentes param entre uma execução e outra, e a task pergunta se você libera mais. Uma execução que já começou vai até o fim. O Copilot não informa o custo: com ele, o teto não conta.")),
  );
}

/**
 * O QA com o projeto no ar: o app sobe o projeto antes do QA (e derruba
 * depois) e, se marcado, dá um navegador ao QA (Playwright MCP, perfil isolado).
 */
function cartaoQaRodando({ qa_rodando: q }: ConfigProjeto): HTMLElement {
  return cartao(
    t("QA com o projeto rodando"),
    h("p", { class: "suave-texto" }, t("Antes do QA, o app sobe o projeto com este comando e espera o endereço responder; no fim (ou no Parar), derruba tudo. Vazio = o QA testa só com testes e comandos.")),
    noWorkspace() ? h("p", { class: "suave-texto" }, t("Vale nas tasks do workspace, e o comando roda na pasta dele: use um que suba os projetos juntos.")) : null,
    campos(
      campo(t("Comando para rodar"), texto(q.comando, (v) => (q.comando = v), { placeholder: t("npm run dev") })),
      campo(t("Endereço quando estiver no ar"), texto(q.url, (v) => (q.url = v), { placeholder: "http://localhost:5173" })),
      campo(t("Esperar até (segundos)"), numero(q.espera_segundos, (v) => (q.espera_segundos = v), { min: "5", step: "5" })),
    ),
    caixa(t("Dar um navegador ao QA (Playwright MCP). Na primeira vez, o npx baixa o @playwright/mcp."), q.navegador, (v) => (q.navegador = v)),
    caixa(t("Mostrar a janela do navegador enquanto testa"), q.navegador_visivel, (v) => (q.navegador_visivel = v)),
    h("p", { class: "pequeno-texto" }, t("Funciona com o Claude Code e com o GitHub Copilot CLI. No Copilot do VS Code, o QA usa o navegador que o chat tiver, se tiver: lá, o perfil isolado e a janela não dependem do Crivo.")),
    h("p", { class: "pequeno-texto" }, t("O navegador abre num perfil isolado: nunca usa os seus logins nem cookies. Prints de prova ficam em .memoria/tasks/<id>/evidencias/.")),
  );
}
