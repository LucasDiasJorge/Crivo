/**
 * A última execução do Desenvolvedor, em uma linha: desfazer (ou refazer) o que ela
 * mudou no código. O Rust confere tudo antes de tocar em algo (voltar_atras.rs).
 */

import { voltarAtras } from "../acoes/codigo.js";
import { dataCurta, h } from "../dom.js";
import { estado } from "../estado.js";
import type { VisaoTask } from "../tipos.js";
import { t } from "../i18n.js";

/** `null` se não há execução guardada. */
export function linhaVoltarAtras(v: VisaoTask): HTMLElement | null {
  const u = v.voltar_atras;
  if (!u) return null;
  return h(
    "div",
    { class: "cartao-topo linha-voltar-atras", title: u.arquivos.join("\n") + (u.total > u.arquivos.length ? "\n…" : "") },
    h(
      "span",
      { class: "pequeno-texto" },
      u.desfeito ? t("Execução de {v} desfeita · {n} arquivo(s)", { v: dataCurta(u.em), n: u.total }) : t("Última execução: {v} · {n} arquivo(s)", { v: dataCurta(u.em), n: u.total }),
    ),
    h("button", { class: "botao fantasma pequeno", disabled: estado.executando !== null, onclick: () => void voltarAtras() }, u.desfeito ? t("Refazer") : t("Desfazer…")),
  );
}
