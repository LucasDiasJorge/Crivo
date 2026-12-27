/** O pacote inicial da Biblioteca: o que cada agente recebe. Sai da lista quando não falta nada. */

import { type Filho, h } from "../../dom.js";
import { t, traduzir } from "../../i18n.js";
import type { Conceito, VisaoBiblioteca } from "../../tipos.js";
import { pacotePendente, tamanhoEmTokens } from "./consultas.js";

export function pacote(b: VisaoBiblioteca, abrir: (chave: string) => void, usar: (naEquipe: boolean) => void): Filho {
  const falta = pacotePendente(b);
  const conceito = (id: string) => b.conceitos.find((c) => c.id === id) ?? b.exemplos.find((c) => c.id === id);
  return [
    h(
      "div",
      { class: "biblioteca-titulo" },
      h(
        "div",
        null,
        h("h2", null, t("Pacote inicial")),
        h("p", { class: "suave-texto" }, t("Até três conceitos por agente, escolhidos para o que cada um faz. Só acrescenta: o que você já escreveu ou escolheu fica como está. Clique em um para ler.")),
      ),
    ),
    h(
      "div",
      { class: "botoes" },
      falta?.naEquipe ? h("button", { class: "botao primario", onclick: () => usar(true) }, t("Dar aos agentes deste projeto")) : null,
      falta?.naBiblioteca ? h("button", { class: `botao ${falta.naEquipe ? "secundario" : "primario"}`, onclick: () => usar(false) }, t("Pôr na biblioteca")) : null,
    ),
    h(
      "ul",
      { class: "biblioteca-pacote" },
      b.pacote.map((p) => {
        const seus = p.conceitos.map(conceito).filter((c): c is Conceito => !!c);
        return h(
          "li",
          null,
          h("strong", null, traduzir(p.nome)),
          h("div", null, seus.map((c) => h("button", { class: "biblioteca-link", onclick: () => abrir(c.id) }, c.titulo))),
          h("span", { class: "pequeno-texto" }, tamanhoEmTokens(...seus.map((c) => c.texto))),
        );
      }),
    ),
  ];
}
