/**
 * O cartão do gate: a lista do que precisa ser verdade para sair da etapa.
 * As checagens vêm prontas do Rust (`gates.rs`); aqui é só desenho.
 */

import { type Filho, h } from "../dom.js";
import type { Gate } from "../tipos.js";
import { nomeEtapa } from "../tipos.js";
import { t, traduzir } from "../i18n.js";

/**
 * `aoAdiar`: o que fazer no "Não travar…" de uma falha (sem ele, o link não
 * aparece). É um parâmetro para este cartão servir ao PC e ao celular.
 */
export function cartaoGate(gate: Gate, aoAdiar?: (descricao: string) => void): HTMLElement {
  const pendentes = gate.checagens.filter((c) => !c.ok && c.nivel === "bloqueia").length;
  const selo = gate.passou
    ? h("span", { class: "selo ok" }, t("liberado"))
    : h("span", { class: "selo erro" }, t("{pendentes} pendente{v}", { pendentes, v: pendentes === 1 ? "" : "s" }));

  const itens = gate.checagens.map((c) => {
    // ok → ✓ verde; falha que bloqueia → ✕ vermelho; aviso → ! amarelo.
    const classe = c.ok ? "ok" : c.nivel === "bloqueia" ? "falha" : "alerta";
    const icone = c.ok ? "✓" : c.nivel === "bloqueia" ? "✕" : "!";
    return h(
      "li",
      { class: `checagem ${classe}` },
      h("span", { class: "icone" }, icone),
      h(
        "div",
        null,
        traduzir(c.descricao),
        c.pendencia ? h("span", { class: "selo aviso", style: "margin-left:6px" }, c.pendencia) : null,
        c.ok ? null : h("span", { class: "detalhe" }, comCodigo(traduzir(c.detalhe))),
        // Uma checagem que trava e depende de outra coisa pode virar pendência.
        !c.ok && c.nivel === "bloqueia" && aoAdiar
          ? h("button", { class: "link-acao", onclick: () => aoAdiar(c.descricao), title: t("Depende de fora ou de negócio: vira pendência e não trava") }, t("Não travar…"))
          : null,
      ),
    );
  });

  return h(
    "section",
    { class: "cartao", id: "cartao-gate" },
    h("div", { class: "cartao-topo" }, h("span", { class: "rotulo" }, t("Gate · {etapa}", { etapa: nomeEtapa(gate.etapa) })), selo),
    itens.length ? h("ul", { class: "checagens" }, itens) : h("p", { class: "vazio" }, t("Sem checagens nesta etapa.")),
  );
}

/** "Preencha `## Objetivo`" → texto + <code>## Objetivo</code>. Partes ímpares do split são código. */
function comCodigo(texto: string): Filho[] {
  return texto.split("`").map((parte, i) => (i % 2 === 1 ? h("code", null, parte) : parte));
}
