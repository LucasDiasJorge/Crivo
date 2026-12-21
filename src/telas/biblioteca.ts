/**
 * Biblioteca de conceitos: o que você estuda (em livros, cursos), escrito como
 * instrução curta para os funcionários aplicarem. É pessoal e vale para todos
 * os projetos (fica na pasta de dados do app, não na .memoria).
 *
 * Aqui você cria, edita e apaga conceitos, e adiciona os exemplos. Quem usa cada
 * um se escolhe na tela de cada funcionário.
 */

import { abrirFuncionario } from "../acoes.js";
import { api } from "../api.js";
import { avisar, avisarErro } from "../componentes/avisos.js";
import { confirmar } from "../componentes/dialogo.js";
import { h, trocar } from "../dom.js";
import { estado } from "../estado.js";
import type { Conceito, Papel, VisaoBiblioteca } from "../tipos.js";
import { t } from "../i18n.js";

export function desenharBiblioteca(): HTMLElement {
  const pagina = h("div", { class: "pagina" }, h("p", { class: "vazio" }, t("Carregando…")));
  api
    .listarBiblioteca()
    .then((b) => montar(pagina, b))
    .catch(avisarErro);
  return pagina;
}

/** Desenha a tela; `editando` = o conceito no editor (novo: id vazio), ou nenhum. */
function montar(pagina: HTMLElement, b: VisaoBiblioteca, editando: Conceito | null = null): void {
  const redesenhar = (nova: VisaoBiblioteca, emEdicao: Conceito | null = null) => montar(pagina, nova, emEdicao);

  const apagar = async (c: Conceito) => {
    if (!(await confirmar(t("Apagar \"{titulo}\"?", { titulo: c.titulo }), t("Os funcionários que o usam deixam de recebê-lo (em todos os projetos)."), t("Apagar")))) return;
    try {
      redesenhar(await api.apagarConceito(c.id));
    } catch (erro) {
      avisarErro(erro);
    }
  };
  const adicionarExemplo = async (id: string) => {
    try {
      redesenhar(await api.adicionarExemplo(id));
      avisar(t("Adicionado à sua biblioteca. Edite à vontade: agora é seu."));
    } catch (erro) {
      avisarErro(erro);
    }
  };

  trocar(
    pagina,
    h(
      "header",
      { class: "cabecalho" },
      h("span", { class: "rotulo" }, t("Pessoal · vale para todos os projetos")),
      h("h1", null, t("Biblioteca de conceitos")),
      h(
        "p",
        { class: "suave-texto" },
        t("O que você estuda, escrito como instrução curta: TDD, padrões de teste, técnicas de revisão. Depois, em cada funcionário, escolha quais ele aplica. Curto é melhor: o texto vai no prompt dele em toda execução."),
      ),
    ),
    h(
      "div",
      { class: "grade-2" },
      h(
        "div",
        { class: "coluna" },
        h("div", { class: "botoes" }, h("button", { class: "botao primario", onclick: () => redesenhar(b, { id: "", titulo: "", fonte: "", texto: "" }) }, t("Novo conceito"))),
        b.conceitos.length
          ? b.conceitos.map((c) => cartaoConceito(c, () => redesenhar(b, c), () => apagar(c)))
          : h("p", { class: "vazio" }, t("Sua biblioteca está vazia. Comece por um exemplo ao lado ou escreva o seu.")),
      ),
      h(
        "div",
        { class: "coluna" },
        editando ? editor(editando, (nova) => redesenhar(nova), () => redesenhar(b)) : null,
        b.exemplos.length ? cartaoExemplos(b.exemplos, adicionarExemplo) : null,
      ),
    ),
  );
}

/** Quem usa o conceito no projeto aberto (pelos ids em projeto.json › equipe). */
function usadoPor(id: string): { papel: Papel; nome: string }[] {
  const equipe = estado.projeto?.config.equipe ?? {};
  return estado.equipe.filter((f) => (equipe[f.papel]?.conceitos ?? f.config.conceitos).includes(id)).map((f) => ({ papel: f.papel, nome: f.nome }));
}

function tokens(texto: string): number {
  return Math.ceil(texto.length / 4);
}

function cartaoConceito(c: Conceito, editar: () => void, apagar: () => void): HTMLElement {
  const usam = usadoPor(c.id);
  return h(
    "section",
    { class: "cartao" },
    h("div", { class: "cartao-topo" }, h("h3", null, c.titulo), h("span", { class: "pequeno-texto" }, t("~{tokens} tokens", { tokens: tokens(c.texto) }))),
    c.fonte ? h("span", { class: "pequeno-texto" }, c.fonte) : null,
    h("pre", { class: "pequeno-texto", style: "font-family:var(--fonte);white-space:pre-wrap;max-height:9em;overflow:hidden" }, c.texto),
    h(
      "div",
      { class: "cartao-topo" },
      h(
        "div",
        { class: "botoes" },
        estado.projeto
          ? usam.length
            ? usam.map((u) => h("button", { class: "selo destaque", style: "border:none;cursor:pointer", onclick: () => abrirFuncionario(u.papel) }, u.nome))
            : h("span", { class: "pequeno-texto" }, t("Nenhum funcionário deste projeto usa."))
          : null,
      ),
      h("div", { class: "botoes" }, h("button", { class: "botao fantasma pequeno", onclick: editar }, t("Editar")), h("button", { class: "botao fantasma pequeno", onclick: apagar }, t("Apagar"))),
    ),
  );
}

function editor(c: Conceito, salvo: (b: VisaoBiblioteca) => void, cancelar: () => void): HTMLElement {
  const titulo = h("input", { type: "text", value: c.titulo, placeholder: t("Ex.: TDD: vermelho, verde, refatorar") });
  const fonte = h("input", { type: "text", value: c.fonte, placeholder: t("Ex.: Kent Beck, Test-Driven Development: By Example") });
  const texto = h("textarea", {
    class: "editor",
    style: "min-height:260px",
    value: c.texto,
    placeholder: t("Instruções curtas, uma por linha. Ex.:\n- Escreva o teste antes do código e veja-o falhar.\n- Um comportamento por teste."),
  });
  const contador = h("span", { class: "pequeno-texto" }, t("~{tokens} tokens", { tokens: tokens(c.texto) }));
  texto.addEventListener("input", () => (contador.textContent = t("~{tokens} tokens", { tokens: tokens(texto.value) })));

  const salvar = async () => {
    try {
      salvo(await api.salvarConceito({ id: c.id, titulo: titulo.value, fonte: fonte.value, texto: texto.value }));
      avisar(t("Conceito salvo."));
    } catch (erro) {
      avisarErro(erro);
    }
  };

  return h(
    "section",
    { class: "cartao destaque" },
    h("span", { class: "rotulo" }, c.id ? t("Editar conceito") : t("Novo conceito")),
    h("label", { class: "campo" }, h("span", null, t("Título")), titulo),
    h("label", { class: "campo" }, h("span", null, t("Fonte (livro, autor)")), fonte),
    h("label", { class: "campo" }, h("span", null, t("O conceito, como instrução")), texto),
    h(
      "div",
      { class: "cartao-topo" },
      contador,
      h("div", { class: "botoes" }, h("button", { class: "botao secundario", onclick: cancelar }, t("Cancelar")), h("button", { class: "botao primario", onclick: salvar }, t("Salvar"))),
    ),
  );
}

function cartaoExemplos(exemplos: Conceito[], adicionar: (id: string) => void): HTMLElement {
  return h(
    "section",
    { class: "cartao suave" },
    h("span", { class: "rotulo" }, t("Exemplos para começar")),
    h("p", { class: "pequeno-texto" }, t("Resumos curtos, escritos para o app. Adicione e reescreva com as suas palavras e as suas leituras.")),
    h(
      "ul",
      { class: "lista" },
      exemplos.map((e) =>
        h(
          "li",
          null,
          h("div", null, h("strong", null, e.titulo), h("div", { class: "pequeno-texto" }, e.fonte)),
          h("button", { class: "botao secundario pequeno", onclick: () => adicionar(e.id) }, t("Adicionar")),
        ),
      ),
    ),
  );
}
