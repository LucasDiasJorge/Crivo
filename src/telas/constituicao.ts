/**
 * Tela da Constituição: os artigos fixos (só leitura) e o editor do
 * `.memoria/constituicao.md` (os artigos do projeto e os arquivos protegidos).
 *
 * A tela pede o conteúdo ao Rust quando abre e mostra o resumo do que ele
 * entendeu (artigos A1, A2… e padrões protegidos). Salvar devolve o resumo novo.
 */

import { api } from "../api.js";
import { avisar, avisarErro } from "../componentes/avisos.js";
import { h, trocar } from "../dom.js";
import { estado, pastaAtual } from "../estado.js";
import type { VisaoConstituicao } from "../tipos.js";
import { t, traduzir } from "../i18n.js";

export function desenharConstituicao(): HTMLElement {
  const pagina = h("div", { class: "pagina" }, h("p", { class: "vazio" }, t("Carregando…")));
  if (!estado.projeto?.preparado) {
    trocar(pagina, h("p", { class: "vazio" }, t("Prepare o projeto primeiro (Visão do projeto).")));
    return pagina;
  }
  api
    .lerConstituicao(pastaAtual())
    .then((c) => trocar(pagina, ...conteudo(c)))
    .catch(avisarErro);
  return pagina;
}

function conteudo(c: VisaoConstituicao): HTMLElement[] {
  const resumo = h("div", { class: "coluna" });
  const situacao = h("span", { class: "pequeno-texto" }, c.existe ? "" : t("ainda não existe: salve para criar"));
  const area = h("textarea", { class: "editor", style: "min-height:46vh", spellcheck: "false", value: c.texto });

  const desenharResumo = (atual: VisaoConstituicao) => trocar(resumo, cartaoDoProjeto(atual));
  desenharResumo(c);

  const salvar = async () => {
    try {
      const nova = await api.salvarConstituicao(pastaAtual(), area.value);
      desenharResumo(nova);
      situacao.textContent = "salvo";
      avisar(t("Constituição salva. Vale a partir da próxima execução."));
    } catch (erro) {
      avisarErro(erro);
    }
  };
  area.addEventListener("input", () => (situacao.textContent = t("não salvo")));
  area.addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
      e.preventDefault();
      void salvar();
    }
  });

  return [
    h(
      "header",
      { class: "cabecalho" },
      h("span", { class: "rotulo" }, t("Projeto")),
      h("h1", null, t("Constituição")),
      h(
        "p",
        { class: "suave-texto" },
        t("Regras que todo funcionário cumpre, em toda task. Vão no prompt de todos, antes de qualquer outra instrução. As marcadas como garantidas o app também impõe: bloqueando no Claude Code ou barrando no gate."),
      ),
    ),
    h(
      "div",
      { class: "grade-task" },
      h(
        "div",
        { class: "coluna" },
        cartaoFixos(c),
        h(
          "section",
          { class: "cartao" },
          h("div", { class: "cartao-topo" }, h("span", { class: "caminho" }, t(".memoria/constituicao.md")), situacao),
          area,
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
        ),
      ),
      h("aside", { class: "coluna coluna-lateral" }, resumo),
    ),
  ];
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
    h("span", { class: "rotulo" }, t("Artigos do projeto ({length})", { length: c.artigos.length })),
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
