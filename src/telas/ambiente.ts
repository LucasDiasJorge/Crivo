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

import { abrirArquivo } from "../acoes/projeto.js";
import { api } from "../api.js";
import { avisar, avisarErro } from "../componentes/avisos.js";
import { confirmar } from "../componentes/dialogo.js";
import { formulario, guardado } from "../componentes/nao-salvo.js";
import { h, trocar } from "../dom.js";
import { estado, noWorkspace, pastaAtual, rotuloDoEscopo } from "../estado.js";
import type { ArquivoDado, Variavel, VisaoAmbiente } from "../tipos.js";
import { numero, t } from "../i18n.js";

export function desenharAmbiente(): HTMLElement {
  const pagina = h("div", { class: "pagina" }, h("p", { class: "vazio" }, t("Carregando…")));
  if (!estado.projeto?.preparado) {
    trocar(pagina, h("p", { class: "vazio" }, t("Prepare o projeto primeiro (Visão do projeto).")));
    return pagina;
  }
  api
    .lerAmbiente(pastaAtual(), null)
    // Outra tela já entrou no lugar: não leva para esta o que está em edição lá.
    .then((a) => pagina.isConnected && trocar(pagina, ...conteudo(a)))
    .catch(avisarErro);
  return pagina;
}

function conteudo(a: VisaoAmbiente): HTMLElement[] {
  return [
    h(
      "header",
      { class: "cabecalho" },
      h("span", { class: "rotulo" }, rotuloDoEscopo()),
      h("h1", null, t("Ambiente e dados de teste")),
      h(
        "p",
        { class: "suave-texto" },
        t("O que o QA e o Desenvolvedor precisam para testar de verdade. Os valores nunca vão para o prompt: chegam como variáveis de ambiente do processo, e o que voltar com um segredo é mascarado."),
      ),
      noWorkspace() ? h("p", { class: "suave-texto" }, t("Vale nas tasks do workspace. As tasks de cada projeto usam o ambiente dele.")) : null,
    ),
    h("div", { class: "grade-2" }, cartaoVariaveis(a), cartaoDados(a.dados, null)),
  ];
}

/** O arquivo mudou desde que o editor abriu (outra tela, outro programa): gravar por cima? */
export function confirmarPorCima(arquivo: string): Promise<boolean> {
  return confirmar(
    t("Gravar por cima de {arquivo}?", { arquivo }),
    t("O arquivo mudou depois que você começou a editar aqui. Gravar troca o que está nele pelo seu texto. Se cancelar, o seu texto continua no editor."),
    t("Gravar por cima"),
  );
}

function cartaoVariaveis(inicial: VisaoAmbiente): HTMLElement {
  const chave = `ambiente/${pastaAtual()}`;
  // Você estava editando: volta de onde parou.
  const emEdicao = guardado<HTMLElement>(chave);
  if (emEdicao) return emEdicao;
  const cartao = h("section", { class: "cartao" });
  const form = formulario(chave);
  form.prender(cartao, cartao);
  let editando = false;
  let atual = inicial;

  const fechar = () => {
    editando = false;
    form.soltar();
    desenhar();
  };
  const abrir = () => {
    editando = true;
    form.mudou();
    desenhar();
  };
  const desenhar = () => {
    const area = h("textarea", { class: "editor", style: "min-height:240px", spellcheck: "false", value: atual.texto });
    const salvar = async () => {
      try {
        if ((await api.lerAmbiente(pastaAtual(), null)).texto !== atual.texto && !(await confirmarPorCima(".memoria/ambiente/comum.env"))) return;
        atual = await api.salvarAmbiente(pastaAtual(), null, area.value);
        fechar();
        avisar(t("Variáveis salvas (fora do Git)."));
      } catch (erro) {
        avisarErro(erro);
      }
    };
    trocar(
      cartao,
      h(
        "div",
        { class: "cartao-topo" },
        h("span", { class: "rotulo" }, t("Variáveis de ambiente")),
        h("span", { class: "caminho" }, t(".memoria/ambiente/comum.env · fora do Git")),
      ),
      editando
        ? [
            area,
            h("p", { class: "pequeno-texto" }, t("Uma "), h("code", null, t("NOME=valor")), t(" por linha. "), h("code", null, "#"), t(" comenta.")),
            h(
              "div",
              { class: "botoes" },
              h("button", { class: "botao primario", onclick: salvar }, t("Salvar")),
              h("button", { class: "botao secundario", onclick: fechar }, t("Cancelar")),
            ),
          ]
        : [
            tabelaVariaveis(atual.variaveis),
            h("div", { class: "botoes" }, h("button", { class: "botao secundario", onclick: abrir }, t("Editar"))),
          ],
      atual.erros.length ? h("div", { class: "cartao suave" }, h("span", { class: "rotulo" }, t("Linhas ignoradas")), atual.erros.map((e) => h("div", { class: "pequeno-texto" }, e))) : null,
      h(
        "p",
        { class: "pequeno-texto" },
        t("Nomes com SENHA, TOKEN, SECRET, KEY, CHAVE, PASS… são segredos: mascarados no que volta e caçados no código pelo gate (Constituição F3)."),
      ),
    );
  };
  desenhar();
  return cartao;
}

/** Tabela nome/valor; o valor de segredo fica escondido até clicar em "mostrar". */
export function tabelaVariaveis(variaveis: Variavel[]): HTMLElement {
  if (!variaveis.length) return h("p", { class: "vazio" }, t("Nenhuma variável. Ex.: BASE_URL, USUARIO_QA, SENHA_QA."));
  return h(
    "div",
    { class: "tabela-envoltorio" },
    h(
      "table",
      { class: "tabela" },
      h("thead", null, h("tr", null, h("th", null, t("Nome")), h("th", null, t("Valor")), h("th", null, ""))),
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
                t("mostrar"),
              )
            : null;
          return h(
            "tr",
            null,
            h("td", { class: "mono" }, v.nome, v.segredo ? h("span", { class: "selo aviso", style: "margin-left:8px" }, t("segredo")) : null),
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
      h("span", { class: "rotulo" }, t("Dados de teste")),
      h("span", { class: "caminho" }, taskId ? t("tasks/{taskId}/dados + .memoria/dados", { taskId }) : t(".memoria/dados")),
    ),
    proprios.length
      ? h(
          "ul",
          { class: "lista" },
          proprios.map((d) =>
            h(
              "li",
              null,
              h("span", { class: "mono" }, d.caminho, d.da_task ? h("span", { class: "selo destaque", style: "margin-left:8px" }, t("da task")) : null),
              h(
                "div",
                { class: "botoes" },
                h("span", { class: "pequeno-texto" }, tamanho(d.bytes)),
                h("button", { class: "botao fantasma pequeno", onclick: () => abrirArquivo(d.caminho) }, t("Abrir")),
              ),
            ),
          ),
        )
      : h("p", { class: "vazio" }, t("Nenhum arquivo. Ponha aqui payloads, massas de dados e coleções .http (sem segredos: vão para o Git).")),
    h("div", { class: "botoes" }, h("button", { class: "botao secundario", onclick: abrirPasta }, t("Abrir pasta"))),
  );
}

/** 2048 → "2,0 KB". Usada também nos anexos da Constituição. */
export function tamanho(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  return bytes < 1024 * 1024 ? `${numero(bytes / 1024, 1)} KB` : `${numero(bytes / 1024 / 1024, 1)} MB`;
}
