/**
 * Tela de Ambiente e dados de teste (do projeto).
 *
 * - Variáveis: o `.memoria/ambiente/comum.env`, fora do Git. Segredos aparecem
 *   escondidos até você clicar em "mostrar".
 * - Dados de teste: os arquivos de `.memoria/dados/` (sem segredo; fora do Git, como toda a .memoria).
 *
 * As variáveis de uma task só ficam no cartão "Ambiente de teste" da própria task
 * (componentes/ambiente-task.ts).
 */

import { abrirArquivo } from "../acoes.js";
import { api } from "../api.js";
import { avisar, avisarErro } from "../componentes/avisos.js";
import { h, trocar } from "../dom.js";
import { estado, pastaAtual } from "../estado.js";
import type { ArquivoDado, Variavel, VisaoAmbiente } from "../tipos.js";

export function desenharAmbiente(): HTMLElement {
  const pagina = h("div", { class: "pagina" }, h("p", { class: "vazio" }, "Carregando…"));
  if (!estado.projeto?.preparado) {
    trocar(pagina, h("p", { class: "vazio" }, "Prepare o projeto primeiro (Visão do projeto)."));
    return pagina;
  }
  api
    .lerAmbiente(pastaAtual(), null)
    .then((a) => trocar(pagina, ...conteudo(a)))
    .catch(avisarErro);
  return pagina;
}

function conteudo(a: VisaoAmbiente): HTMLElement[] {
  return [
    h(
      "header",
      { class: "cabecalho" },
      h("span", { class: "rotulo" }, "Projeto"),
      h("h1", null, "Ambiente e dados de teste"),
      h(
        "p",
        { class: "suave-texto" },
        "O que o QA e o Desenvolvedor precisam para testar de verdade. Os valores nunca vão para o prompt: chegam como variáveis de ambiente do processo, e o que voltar com um segredo é mascarado.",
      ),
    ),
    h("div", { class: "grade-2" }, cartaoVariaveis(a), cartaoDados(a.dados, null)),
  ];
}

function cartaoVariaveis(inicial: VisaoAmbiente): HTMLElement {
  const cartao = h("section", { class: "cartao" });
  let editando = false;
  let atual = inicial;

  const desenhar = () => {
    const area = h("textarea", { class: "editor", style: "min-height:240px", spellcheck: "false", value: atual.texto });
    const salvar = async () => {
      try {
        atual = await api.salvarAmbiente(pastaAtual(), null, area.value);
        editando = false;
        desenhar();
        avisar("Variáveis salvas (fora do Git).");
      } catch (erro) {
        avisarErro(erro);
      }
    };
    trocar(
      cartao,
      h(
        "div",
        { class: "cartao-topo" },
        h("span", { class: "rotulo" }, "Variáveis de ambiente"),
        h("span", { class: "caminho" }, ".memoria/ambiente/comum.env · fora do Git"),
      ),
      editando
        ? [
            area,
            h("p", { class: "pequeno-texto" }, "Uma ", h("code", null, "NOME=valor"), " por linha. ", h("code", null, "#"), " comenta."),
            h(
              "div",
              { class: "botoes" },
              h("button", { class: "botao primario", onclick: salvar }, "Salvar"),
              h("button", { class: "botao secundario", onclick: () => ((editando = false), desenhar()) }, "Cancelar"),
            ),
          ]
        : [
            tabelaVariaveis(atual.variaveis),
            h("div", { class: "botoes" }, h("button", { class: "botao secundario", onclick: () => ((editando = true), desenhar()) }, "Editar")),
          ],
      atual.erros.length ? h("div", { class: "cartao suave" }, h("span", { class: "rotulo" }, "Linhas ignoradas"), atual.erros.map((e) => h("div", { class: "pequeno-texto" }, e))) : null,
      h(
        "p",
        { class: "pequeno-texto" },
        "Nomes com SENHA, TOKEN, SECRET, KEY, CHAVE, PASS… são segredos: mascarados no que volta e caçados no código pelo gate (Constituição F3).",
      ),
    );
  };
  desenhar();
  return cartao;
}

/** Tabela nome/valor; o valor de segredo fica escondido até clicar em "mostrar". */
export function tabelaVariaveis(variaveis: Variavel[]): HTMLElement {
  if (!variaveis.length) return h("p", { class: "vazio" }, "Nenhuma variável. Ex.: BASE_URL, USUARIO_QA, SENHA_QA.");
  return h(
    "div",
    { class: "tabela-envoltorio" },
    h(
      "table",
      { class: "tabela" },
      h("thead", null, h("tr", null, h("th", null, "Nome"), h("th", null, "Valor"), h("th", null, ""))),
      h(
        "tbody",
        null,
        variaveis.map((v) => {
          const valor = h("span", { class: "mono" }, v.segredo ? "••••••••" : v.valor);
          const mostrar = v.segredo
            ? h(
                "button",
                {
                  class: "botao fantasma pequeno",
                  onclick: (e: Event) => {
                    const botao = e.currentTarget as HTMLButtonElement;
                    const escondido = valor.textContent === "••••••••";
                    valor.textContent = escondido ? v.valor : "••••••••";
                    botao.textContent = escondido ? "esconder" : "mostrar";
                  },
                },
                "mostrar",
              )
            : null;
          return h(
            "tr",
            null,
            h("td", { class: "mono" }, v.nome, v.segredo ? h("span", { class: "selo aviso", style: "margin-left:8px" }, "segredo") : null),
            h("td", null, valor),
            h("td", null, mostrar),
          );
        }),
      ),
    ),
  );
}

/** Lista de dados de teste com "Abrir" e "Abrir pasta". Usada também na task. */
export function cartaoDados(dados: ArquivoDado[], taskId: string | null): HTMLElement {
  const abrirPasta = async () => {
    try {
      await api.abrirPastaDados(pastaAtual(), taskId);
    } catch (erro) {
      avisarErro(erro);
    }
  };
  const proprios = taskId ? dados : dados.filter((d) => !d.da_task);
  return h(
    "section",
    { class: "cartao" },
    h(
      "div",
      { class: "cartao-topo" },
      h("span", { class: "rotulo" }, "Dados de teste"),
      h("span", { class: "caminho" }, taskId ? `tasks/${taskId}/dados + .memoria/dados` : ".memoria/dados"),
    ),
    proprios.length
      ? h(
          "ul",
          { class: "lista" },
          proprios.map((d) =>
            h(
              "li",
              null,
              h("span", { class: "mono" }, d.caminho, d.da_task ? h("span", { class: "selo destaque", style: "margin-left:8px" }, "da task") : null),
              h(
                "div",
                { class: "botoes" },
                h("span", { class: "pequeno-texto" }, tamanho(d.bytes)),
                h("button", { class: "botao fantasma pequeno", onclick: () => abrirArquivo(d.caminho) }, "Abrir"),
              ),
            ),
          ),
        )
      : h("p", { class: "vazio" }, "Nenhum arquivo. Ponha aqui payloads, massas de dados e coleções .http (sem segredos: vão para o Git)."),
    h("div", { class: "botoes" }, h("button", { class: "botao secundario", onclick: abrirPasta }, "Abrir pasta")),
  );
}

function tamanho(bytes: number): string {
  return bytes < 1024 ? `${bytes} B` : `${(bytes / 1024).toFixed(1).replace(".", ",")} KB`;
}
