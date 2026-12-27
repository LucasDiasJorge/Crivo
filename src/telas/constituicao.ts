/**
 * Tela da Constituição: os artigos fixos (só leitura) e o editor do
 * `.memoria/constituicao.md` (os artigos do projeto e os arquivos protegidos), e
 * os anexos (componentes/anexos.ts).
 *
 * A tela pede o conteúdo ao Rust quando abre e mostra o resumo do que ele
 * entendeu (artigos A1, A2… e padrões protegidos). Salvar devolve o resumo novo.
 */

import { api } from "../api.js";
import { cartaoAnexos } from "../componentes/anexos.js";
import { avisar, tentar } from "../componentes/avisos.js";
import { cartaoErroRepetido } from "../componentes/erros-repetidos.js";
import { editorMarkdown } from "../componentes/editor-markdown.js";
import { formulario, guardado } from "../componentes/nao-salvo.js";
import { cabecalho, paginaQueBusca, paginaVazia } from "../componentes/pagina.js";
import { h, trocar } from "../dom.js";
import { estado, noWorkspace, pastaAtual, rotuloDoEscopo } from "../estado.js";
import type { VisaoConstituicao } from "../tipos.js";
import { t, traduzir } from "../i18n.js";
import { confirmarPorCima } from "./ambiente.js";

export function desenharConstituicao(): HTMLElement {
  if (!estado.projeto?.preparado) return paginaVazia(t("Prepare o projeto primeiro (Visão do projeto)."));
  const pagina = paginaQueBusca(api.lerConstituicao(pastaAtual()), (c) => conteudo(c, redesenhar));
  // Um artigo novo (de um erro repetido) muda o texto do editor: redesenha tudo.
  const redesenhar = (c: VisaoConstituicao): void => trocar(pagina, conteudo(c, redesenhar));
  return pagina;
}

/** O editor do constituicao.md e o resumo do que o Rust entendeu dele. */
interface Edicao {
  secao: HTMLElement;
  resumo: HTMLElement;
  desenharResumo(c: VisaoConstituicao): void;
  /** Salva o que estiver por salvar. `false` = você desistiu. */
  salvarSeMudou(): Promise<boolean>;
}

function novaEdicao(c: VisaoConstituicao, chave: string): Edicao {
  const resumo = h("div", { class: "coluna" });
  const form = formulario(chave, c.existe ? "" : t("ainda não existe: salve para criar"));
  /** O texto do arquivo quando o editor abriu (ou salvou). */
  let noArquivo = c.texto;

  const desenharResumo = (atual: VisaoConstituicao) => trocar(resumo, cartaoDoProjeto(atual), cartaoHerdados(atual));

  const gravar = async (): Promise<boolean> => {
    // O editor pode estar aberto há um tempo: um erro repetido que virou artigo, ou você no editor de código.
    if ((await api.lerConstituicao(pastaAtual())).texto !== noArquivo && !(await confirmarPorCima(".memoria/constituicao.md"))) return false;
    await form.gravar(async () => {
      const nova = await api.salvarConstituicao(pastaAtual(), editor.texto());
      noArquivo = nova.texto;
      desenharResumo(nova);
    });
    return true;
  };
  const salvar = () =>
    tentar(async () => {
      if (await gravar()) avisar(t("Constituição salva. Vale a partir da próxima execução."));
    });
  const editor = editorMarkdown({
    texto: c.texto,
    rotulo: t("Constituição"),
    aoMudar: form.mudou,
    aoSalvar: salvar,
  });
  const secao = h(
    "section",
    { class: "cartao" },
    h("div", { class: "cartao-topo" }, h("span", { class: "caminho" }, t(".memoria/constituicao.md")), h("div", { class: "botoes" }, form.situacao, editor.alternador)),
    editor.corpo,
    h(
      "div",
      { class: "cartao-topo" },
      h(
        "span",
        { class: "pequeno-texto" },
        t("Itens de lista em "),
        h("code", null, t("## Artigos")),
        t(" e em "),
        h("code", null, t("## Arquivos protegidos")),
        t(" (padrões estilo .gitignore)."),
      ),
      h("button", { class: "botao primario", onclick: salvar }, t("Salvar")),
    ),
  );
  const edicao: Edicao = { secao, resumo, desenharResumo, salvarSeMudou: async () => !form.sujo() || (await gravar()) };
  form.prender(secao, edicao);
  return edicao;
}

function conteudo(c: VisaoConstituicao, redesenhar: (c: VisaoConstituicao) => void): HTMLElement[] {
  const chave = `constituicao/${pastaAtual()}`;
  const { secao, resumo, desenharResumo, salvarSeMudou } = guardado<Edicao>(chave) ?? novaEdicao(c, chave);
  desenharResumo(c);

  return [
    cabecalho(
      rotuloDoEscopo(),
      t("Constituição"),
      t("Regras que todo agente cumpre, em toda task. Vão no prompt de todos, antes de qualquer outra instrução. As marcadas como garantidas o app também impõe: bloqueando no Claude Code ou barrando no gate."),
      noWorkspace() ? h("p", { class: "suave-texto" }, t("A do workspace vale em todos os projetos dele, inclusive nas tasks que moram em cada projeto.")) : null,
    ),
    h(
      "div",
      { class: "grade-task" },
      h(
        "div",
        { class: "coluna" },
        // O que está no editor e ainda não foi salvo vai primeiro.
        c.erros_repetidos.map((e) => cartaoErroRepetido(e, { antes: salvarSeMudou, depois: redesenhar })),
        cartaoFixos(c),
        secao,
        cartaoAnexos(c.anexos),
      ),
      h("aside", { class: "coluna coluna-lateral" }, resumo),
    ),
  ];
}

/** O que vem dos workspaces do projeto (só leitura: muda-se lá). `null` se não há. */
function cartaoHerdados(c: VisaoConstituicao): HTMLElement | null {
  if (!c.herdados.length) return null;
  // A mesma numeração do prompt: W1, W2… seguindo de um workspace para o outro.
  let numero = 0;
  return h(
    "section",
    { class: "cartao" },
    c.herdados.map((w) => [
      h("span", { class: "rotulo" }, t("Do workspace {nome}", { nome: w.workspace })),
      h(
        "ul",
        { class: "lista" },
        w.artigos.map((a) => h("li", null, h("span", null, h("strong", null, `W${++numero}. `), a))),
        w.protegidos.map((p) => h("li", null, h("code", null, p))),
      ),
    ]).flat(),
    h("p", { class: "pequeno-texto" }, t("Também vale aqui. Para mudar, abra o workspace.")),
  );
}

function cartaoFixos(c: VisaoConstituicao): HTMLElement {
  return h(
    "section",
    { class: "cartao" },
    h("div", { class: "cartao-topo" }, h("span", { class: "rotulo" }, t("Artigos fixos")), h("span", { class: "pequeno-texto" }, t("vêm com o app, não se mudam"))),
    h(
      "ul",
      { class: "lista" },
      c.fixos.map((a) =>
        h(
          "li",
          null,
          h("span", null, h("strong", null, `${a.id}. `), traduzir(a.texto)),
          a.garantido ? h("span", { class: "selo ok" }, t("garantido pelo app")) : h("span", { class: "selo" }, t("no prompt")),
        ),
      ),
    ),
  );
}

/** O que o Rust entendeu do arquivo: os artigos numerados e os padrões protegidos. */
function cartaoDoProjeto(c: VisaoConstituicao): HTMLElement {
  return h(
    "section",
    { class: "cartao" },
    h("span", { class: "rotulo" }, noWorkspace() ? t("Artigos do workspace ({length})", { length: c.artigos.length }) : t("Artigos do projeto ({length})", { length: c.artigos.length })),
    c.artigos.length
      ? h(
          "ol",
          { class: "lista" },
          c.artigos.map((a, i) => h("li", null, h("span", null, h("strong", null, `A${i + 1}. `), a))),
        )
      : h("p", { class: "vazio" }, t("Nenhum ainda.")),
    h("span", { class: "rotulo" }, t("Arquivos protegidos ({length})", { length: c.protegidos.length })),
    c.protegidos.length
      ? h(
          "ul",
          { class: "lista" },
          c.protegidos.map((p) => h("li", null, h("code", null, p))),
        )
      : h("p", { class: "vazio" }, t("Nenhum.")),
    h(
      "p",
      { class: "pequeno-texto" },
      t("Protegido = o Claude Code recusa editar (Edit/Write) e o gate de Implementar, Revisar e QA barra se o arquivo mudar por outro caminho."),
    ),
  );
}
