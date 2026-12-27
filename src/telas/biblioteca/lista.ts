/** A lista da Biblioteca: o pacote inicial, os seus conceitos e os exemplos, com a busca. */

import { icone } from "../../componentes/icones.js";
import { type Filho, h } from "../../dom.js";
import { estado } from "../../estado.js";
import { t } from "../../i18n.js";
import type { Conceito, VisaoBiblioteca } from "../../tipos.js";
import { PACOTE, pacotePendente, sugeridoPara, usadoPor } from "./consultas.js";

/** O que a lista precisa saber da tela, e o que ela pede. */
interface Lista {
  busca: string;
  /** O item em destaque: vazio enquanto se escreve um conceito novo. */
  atual: string;
  abrir: (chave: string) => void;
  adicionar: (id: string) => void;
}

export function itensDaLista(b: VisaoBiblioteca, { busca, atual, abrir, adicionar }: Lista): Filho[] {
  const procurado = simples(busca.trim());
  const combina = (c: Conceito) => simples([c.titulo, c.fonte, c.texto, ...usadoPor(c.id), ...sugeridoPara(b, c.id)].join("\n")).includes(procurado);
  const meus = b.conceitos.filter(combina);
  const exemplos = b.exemplos.filter(combina);

  const linha = (chave: string, titulo: string, detalhe: string, acao: Filho = null) =>
    h(
      "li",
      { class: "biblioteca-item" },
      h(
        "button",
        { class: "abrir", "data-foco": chave, "aria-current": chave === atual ? "true" : null, onclick: () => abrir(chave) },
        h("span", { class: "nome" }, titulo),
        h("span", { class: "detalhe" }, detalhe),
      ),
      acao,
    );
  const grupo = (titulo: string, quantos: number, itens: Filho) => [h("h2", { class: "biblioteca-grupo" }, titulo, h("span", null, String(quantos))), itens];

  if (procurado && !meus.length && !exemplos.length) return [h("p", { class: "biblioteca-nada" }, t("Nada com \"{busca}\".", { busca: busca.trim() }))];
  return [
    !procurado && pacotePendente(b) ? h("ul", null, linha(PACOTE, t("Pacote inicial"), t("Conceitos prontos para cada agente"))) : null,
    meus.length || !procurado
      ? grupo(
          t("Seus conceitos"),
          meus.length,
          meus.length
            ? h("ul", null, meus.map((c) => linha(c.id, c.titulo, estado.equipe.length ? usadoPor(c.id).join(", ") || t("Nenhum agente aplica") : c.fonte)))
            : h("p", { class: "biblioteca-nada" }, t("Nenhum ainda. Leia um exemplo e adicione, ou escreva o seu.")),
        )
      : null,
    exemplos.length
      ? grupo(
          t("Exemplos"),
          exemplos.length,
          h(
            "ul",
            null,
            exemplos.map((e) => {
              const rotulo = t("Adicionar \"{titulo}\" à biblioteca", { titulo: e.titulo });
              return linha(e.id, e.titulo, e.fonte, h("button", { class: "icone-botao", "data-foco": `mais:${e.id}`, title: rotulo, "aria-label": rotulo, onclick: () => adicionar(e.id) }, icone("mais", 15)));
            }),
          ),
        )
      : null,
  ];
}

/** "Código" e "codigo" são a mesma busca. */
function simples(texto: string): string {
  return texto.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}
