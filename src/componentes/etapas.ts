/**
 * A barra de etapas no topo da task: feitas, atual e futuras.
 *
 * Com `aoClicar`, ela vira navegação:
 * - uma etapa feita abre para ver (só leitura: a task não sai de onde está);
 * - a atual volta ao normal;
 * - a próxima é o mesmo que "Avançar" (com o gate);
 * - as depois da próxima não abrem: cada etapa tem o seu gate.
 * O celular usa a barra sem `aoClicar` (só mostra).
 */

import { h } from "../dom.js";
import type { Etapa } from "../tipos.js";
import { ETAPAS, indiceEtapa } from "../tipos.js";
import { t } from "../i18n.js";

export interface OpcoesBarraEtapas {
  /** A etapa que está aberta para ver (diferente da atual), se houver. */
  vista?: Etapa | null;
  /** O que fazer no clique numa etapa. Sem isto, a barra só mostra. */
  aoClicar?: (etapa: Etapa) => void;
}

export function barraEtapas(atual: Etapa, opcoes: OpcoesBarraEtapas = {}): HTMLElement {
  const iAtual = indiceEtapa(atual);
  return h(
    "ol",
    { class: "etapas", "aria-label": t("Etapas da task") },
    ETAPAS.map((e, i) => {
      const situacao = i < iAtual ? "feita" : i === iAtual ? "atual" : "futura";
      const vista = opcoes.vista === e.id && i !== iAtual;
      const conteudo = [
        h("span", { class: "bolinha" }, i < iAtual ? "✓" : String(i + 1)),
        h("span", { class: "nome-etapa" }, e.nome),
        h("span", { class: "quem" }, e.quem),
      ];
      const clicavel = opcoes.aoClicar !== undefined && i <= iAtual + 1;
      const dica =
        i < iAtual ? t("Ver {nome} (só leitura)", { nome: e.nome }) : i === iAtual ? t("{nome}: a etapa atual", { nome: e.nome }) : t("Avançar para {nome}", { nome: e.nome });
      return h(
        "li",
        { class: `etapa ${situacao}${vista ? " vista" : ""}`, "aria-current": i === iAtual ? "step" : null },
        clicavel
          ? h("button", { type: "button", class: "etapa-botao", title: dica, onclick: () => opcoes.aoClicar?.(e.id) }, conteudo)
          : conteudo,
      );
    }),
  );
}
