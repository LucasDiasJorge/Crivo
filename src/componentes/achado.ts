/** As peças do cartão de um achado da revisão que o PC e o celular dividem: os selos e o que você decide. */

import { h } from "../dom.js";
import { t } from "../i18n.js";
import { NOME_SEVERIDADE } from "../nomes.js";
import type { Achado, DecisaoAchado } from "../tipos.js";

const COR_DA_SEVERIDADE = { bloqueia: "erro", importante: "aviso", sugestao: "" };
const COR_DA_DECISAO: Partial<Record<DecisaoAchado, string>> = { aceito: "destaque", corrigido: "ok" };

/** Os achados que não pedem mais nada ficam apagados. */
export const classeDoAchado = (a: Achado): string => `achado ${a.severidade} ${["descartado", "corrigido", "adiado"].includes(a.decisao) ? "descartado" : ""}`;

export const seloDaSeveridade = (a: Achado): HTMLElement => h("span", { class: `selo ${COR_DA_SEVERIDADE[a.severidade]}` }, NOME_SEVERIDADE[a.severidade]);

export function seloDaDecisao(a: Achado): HTMLElement | null {
  const { decisao, motivo_descarte } = a;
  if (decisao === "pendente") return null;
  const texto = {
    aceito: t("aceito · vai para correção"),
    corrigido: t("corrigido à mão"),
    descartado: t("não procede: {motivo_descarte}", { motivo_descarte }),
    adiado: t("adiado (pendência): {motivo_descarte}", { motivo_descarte }),
  }[decisao];
  return h("span", { class: `selo ${COR_DA_DECISAO[decisao] ?? ""}` }, texto);
}

export function botoesDoAchado(a: Achado, decidir: (id: string, decisao: DecisaoAchado) => unknown, ocupado = false): HTMLElement {
  const botao = (rotulo: string, decisao: DecisaoAchado, classe = "fantasma") => h("button", { class: `botao ${classe} pequeno`, disabled: ocupado, onclick: () => decidir(a.id, decisao) }, rotulo);
  const corrigi = a.decisao === "pendente" || a.decisao === "aceito" ? botao(t("Já corrigi"), "corrigido") : null;
  return h(
    "div",
    { class: "botoes" },
    a.decisao === "pendente"
      ? [botao(t("Aceitar"), "aceito", "secundario"), corrigi, botao(t("Não procede…"), "descartado"), botao(t("Adiar…"), "adiado")]
      : [corrigi, botao(t("Desfazer"), "pendente")],
  );
}

/** "Aceitar os 3 sem decisão": só aparece quando há mais de um. */
export function aceitarTodos(achados: Achado[], decidir: (id: string, decisao: DecisaoAchado) => Promise<unknown>, props: { class: string; style?: string; disabled?: boolean }): HTMLElement | null {
  const pendentes = achados.filter((a) => a.decisao === "pendente");
  if (pendentes.length < 2) return null;
  const aceitar = async () => {
    for (const a of pendentes) await decidir(a.id, "aceito");
  };
  return h("button", { ...props, onclick: aceitar }, t("Aceitar os {length} sem decisão", { length: pendentes.length }));
}
