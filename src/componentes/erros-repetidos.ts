/**
 * O mesmo erro em várias tasks: o cartão sugere um artigo para a Constituição,
 * que vai no prompt de todo agente. Você muda o texto, aceita ou diz que não é
 * uma regra; nos dois casos ele não volta. Quem conta é o Rust (erros_repetidos.rs).
 */

import { api } from "../api.js";
import { h } from "../dom.js";
import { pastaAtual } from "../estado.js";
import type { ErroRepetido, VisaoConstituicao } from "../tipos.js";
import { t } from "../i18n.js";
import { avisar, avisarErro } from "./avisos.js";

interface Opcoes {
  /** Antes de gravar (a tela da Constituição salva o que está no editor). `false` = não grava. */
  antes?: () => Promise<boolean>;
  depois: (c: VisaoConstituicao) => unknown;
}

/** O artigo como você o deixou, por projeto e erro: a tela pode se redesenhar antes de você decidir. */
const escritos = new Map<string, string>();

export function cartaoErroRepetido(e: ErroRepetido, opcoes: Opcoes): HTMLElement {
  const chave = `${pastaAtual()}/${e.tipo}`;
  const artigo = h("textarea", { rows: 2, value: escritos.get(chave) ?? e.regra, "aria-label": t("Artigo sugerido"), oninput: () => escritos.set(chave, artigo.value) });

  const decidir = async (texto: string) => {
    botoes.forEach((b) => (b.disabled = true));
    try {
      if (opcoes.antes && !(await opcoes.antes())) {
        botoes.forEach((b) => (b.disabled = false));
        return;
      }
      const c = await api.decidirErroRepetido(pastaAtual(), e.tipo, texto);
      escritos.delete(chave);
      if (texto) avisar(t("Virou artigo da Constituição. Vale a partir da próxima execução."));
      await opcoes.depois(c);
    } catch (erro) {
      avisarErro(erro);
      botoes.forEach((b) => (b.disabled = false));
    }
  };
  const botoes = [
    h("button", { class: "botao secundario pequeno", onclick: () => void (artigo.value.trim() ? decidir(artigo.value.trim()) : artigo.focus()) }, t("Virar artigo da Constituição")),
    h("button", { class: "botao fantasma pequeno", onclick: () => void decidir("") }, t("Não é uma regra")),
  ];

  return h(
    "section",
    { class: "cartao" },
    h("div", { class: "cartao-topo" }, h("span", { class: "rotulo" }, t("O mesmo erro em {n} tasks", { n: e.casos.length })), h("span", { class: "pequeno-texto mono" }, e.tipo)),
    artigo,
    h("div", { class: "botoes" }, botoes),
    h(
      "details",
      null,
      h("summary", { class: "pequeno-texto" }, t("Onde apareceu")),
      h("ul", { class: "lista" }, e.casos.map((c) => h("li", null, h("span", null, h("strong", null, c.titulo), ` · ${c.problema}`)))),
    ),
  );
}
