/** O conceito aberto na Biblioteca: ler, dar aos agentes do projeto e editar. */

import { irPara } from "../../acoes/projeto.js";
import { campo, texto, textoLongo } from "../../componentes/campos.js";
import { type Filho, h } from "../../dom.js";
import { estado } from "../../estado.js";
import { t, traduzir } from "../../i18n.js";
import { inline, renderizarMarkdown } from "../../markdown.js";
import type { Conceito, Papel, VisaoBiblioteca } from "../../tipos.js";
import { conceitosDe, type Rascunho, sugeridoPara, tamanhoEmTokens } from "./consultas.js";

interface AcoesDoConceito {
  editar: (c: Conceito) => void;
  apagar: (c: Conceito) => void;
  adicionar: (id: string) => void;
  alternar: (papel: Papel, id: string) => void;
}

export function leitura(b: VisaoBiblioteca, id: string, acoes: AcoesDoConceito): Filho {
  const meu = b.conceitos.find((c) => c.id === id);
  const c = meu ?? b.exemplos.find((e) => e.id === id);
  if (!c) return h("p", { class: "vazio" }, t("Nenhum conceito ainda."));
  const sugestao = sugeridoPara(b, id);
  return [
    h(
      "div",
      { class: "biblioteca-titulo" },
      h("div", null, h("h2", null, c.titulo), h("p", { class: "pequeno-texto" }, [c.fonte, tamanhoEmTokens(c.texto)].filter(Boolean).join(" · "))),
      meu
        ? h("div", { class: "botoes" }, h("button", { class: "botao secundario pequeno", onclick: () => acoes.editar(c) }, t("Editar")), h("button", { class: "botao fantasma pequeno excluir", onclick: () => acoes.apagar(c) }, t("Apagar")))
        : h("button", { class: "botao primario pequeno", onclick: () => acoes.adicionar(id) }, t("Adicionar à biblioteca")),
    ),
    h("div", { class: "biblioteca-texto" }, textoDoConceito(c.texto)),
    h(
      "div",
      { class: "biblioteca-agentes" },
      h("h3", null, t("Quem aplica")),
      meu ? agentes(id, acoes.alternar) : h("p", { class: "pequeno-texto" }, t("Adicione à biblioteca para dar a um agente.")),
      sugestao.length ? h("p", { class: "pequeno-texto" }, t("Sugerido para: {v}", { v: sugestao.join(", ") })) : null,
    ),
  ];
}

/** Com marcadores, é Markdown; sem, cada linha é uma instrução e continua sendo uma linha. */
function textoDoConceito(texto: string): HTMLElement {
  if (/^\s*([-*+#>|]|\d+[.)]|```)/m.test(texto)) return renderizarMarkdown(texto);
  return h("p", { class: "markdown", style: "white-space:pre-wrap" }, inline(texto));
}

/** Um botão por agente do projeto aberto: ligado = o conceito vai no prompt dele. */
function agentes(id: string, alternar: (papel: Papel, id: string) => void): Filho {
  if (!estado.projeto) return h("p", { class: "pequeno-texto" }, t("Abra um projeto para escolher quais agentes o aplicam."));
  if (!estado.equipe.length) {
    return h("p", { class: "pequeno-texto" }, t("Prepare o projeto para escolher quais agentes o aplicam."), " ", h("button", { class: "biblioteca-link", onclick: () => irPara("projeto") }, t("Ir para o projeto")));
  }
  return [
    h("p", { class: "pequeno-texto" }, t("Neste projeto. Clique para dar ou tirar.")),
    h(
      "div",
      { class: "botoes" },
      estado.equipe.map((f) => h("button", { class: "alternar", "data-foco": f.papel, "aria-pressed": String(conceitosDe(f.papel).includes(id)), onclick: () => alternar(f.papel, id) }, traduzir(f.nome))),
    ),
  ];
}

/** O editor de um conceito. Cada campo escreve direto no rascunho. */
export function editor({ atual }: Rascunho, salvar: () => void, cancelar: () => void): HTMLElement {
  const contador = h("span", { class: "pequeno-texto" }, tamanhoEmTokens(atual.texto));
  const conceito = textoLongo(atual.texto, (v) => (contador.textContent = tamanhoEmTokens((atual.texto = v))), {
    class: "editor",
    "data-foco": "texto",
    placeholder: t("Instruções curtas, uma por linha. Ex.:\n- Escreva o teste antes do código e veja-o falhar.\n- Um comportamento por teste."),
  });
  return h(
    "div",
    { class: "biblioteca-editor" },
    h("h2", null, atual.id ? t("Editar conceito") : t("Novo conceito")),
    campo(t("Título"), texto(atual.titulo, (v) => (atual.titulo = v), { "data-foco": "titulo", placeholder: t("Ex.: TDD: vermelho, verde, refatorar") })),
    campo(t("Fonte (livro, autor)"), texto(atual.fonte, (v) => (atual.fonte = v), { "data-foco": "fonte", placeholder: t("Ex.: Kent Beck, Test-Driven Development: By Example") })),
    h("label", { class: "campo texto" }, h("span", null, t("O conceito, como instrução")), conceito),
    h(
      "div",
      { class: "cartao-topo" },
      contador,
      h("div", { class: "botoes" }, h("button", { class: "botao secundario", onclick: cancelar }, t("Cancelar")), h("button", { class: "botao primario", onclick: salvar }, t("Salvar"))),
    ),
  );
}
