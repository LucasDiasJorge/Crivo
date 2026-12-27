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
import { avisar, tentar } from "../componentes/avisos.js";
import { confirmar } from "../componentes/dialogo.js";
import { formulario, guardado } from "../componentes/nao-salvo.js";
import { cabecalho, paginaQueBusca, paginaVazia } from "../componentes/pagina.js";
import { h, tamanho, trocar } from "../dom.js";
import { estado, noWorkspace, pastaAtual, rotuloDoEscopo } from "../estado.js";
import type { ArquivoDado, Variavel, VisaoAmbiente } from "../tipos.js";
import { t } from "../i18n.js";

export function desenharAmbiente(): HTMLElement {
  if (!estado.projeto?.preparado) return paginaVazia(t("Prepare o projeto primeiro (Visão do projeto)."));
  return paginaQueBusca(api.lerAmbiente(pastaAtual(), null), (a) => [
    cabecalho(
      rotuloDoEscopo(),
      t("Ambiente e dados de teste"),
      t("O que o QA e o Desenvolvedor precisam para testar de verdade. Os valores nunca vão para o prompt: chegam como variáveis de ambiente do processo, e o que voltar com um segredo é mascarado."),
      noWorkspace() ? h("p", { class: "suave-texto" }, t("Vale nas tasks do workspace. As tasks de cada projeto usam o ambiente dele.")) : null,
    ),
    h("div", { class: "grade-2" }, cartaoVariaveis(a), cartaoDados(a.dados, null)),
  ]);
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
    const salvar = () =>
      tentar(async () => {
        if ((await api.lerAmbiente(pastaAtual(), null)).texto !== atual.texto && !(await confirmarPorCima(".memoria/ambiente/comum.env"))) return;
        atual = await api.salvarAmbiente(pastaAtual(), null, area.value);
        fechar();
        avisar(t("Variáveis salvas (fora do Git)."));
      });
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

const ESCONDIDO = "••••••••";

/** Tabela nome/valor; o valor de segredo fica escondido até clicar em "mostrar". */
function tabelaVariaveis(variaveis: Variavel[]): HTMLElement {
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
          const valor = h("span", { class: "mono" }, v.segredo ? ESCONDIDO : v.valor);
          const alternar = () => {
            const mostrando = valor.textContent !== ESCONDIDO;
            valor.textContent = mostrando ? ESCONDIDO : v.valor;
            mostrar.textContent = mostrando ? t("mostrar") : t("esconder");
          };
          const mostrar = h("button", { class: "botao fantasma pequeno", onclick: alternar }, t("mostrar"));
          return h(
            "tr",
            null,
            h("td", { class: "mono" }, v.nome, v.segredo ? h("span", { class: "selo aviso", style: "margin-left:8px" }, t("segredo")) : null),
            h("td", null, valor),
            h("td", null, v.segredo ? mostrar : null),
          );
        }),
      ),
    ),
  );
}

/** Lista de dados de teste com "Abrir" e "Abrir pasta". Usada também na task. */
function cartaoDados(dados: ArquivoDado[], taskId: string | null): HTMLElement {
  const abrirPasta = () => tentar(() => api.abrirPastaDados(pastaAtual(), taskId));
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
