/**
 * O cartão de chamar um funcionário de IA: quem é, com que modelo, um campo
 * opcional de instrução e o botão. (Não há teto de gasto: o custo aparece depois.)
 */

import { executarAcao } from "../acoes.js";
import { h } from "../dom.js";
import { estado } from "../estado.js";
import type { Acao, Papel } from "../tipos.js";
import { t } from "../i18n.js";

interface Opcoes {
  papel: Papel;
  acao: Acao;
  /** Texto do botão. */
  rotulo: string;
  /** Uma frase sobre o que vai acontecer. */
  descricao: string;
  /** Desabilita o botão e mostra o motivo. */
  bloqueio?: string;
  /** Destaque visual quando é o próximo passo natural. */
  principal?: boolean;
}

export function cartaoFuncionario(o: Opcoes): HTMLElement {
  const perfil = estado.equipe.find((f) => f.papel === o.papel);
  const instrucao = h("input", { type: "text", placeholder: t("Instrução extra (opcional): ex. foque em segurança") });
  const ocupado = estado.executando !== null;

  const botao = h(
    "button",
    {
      class: `botao ${o.principal ? "primario" : "secundario"}`,
      disabled: ocupado || Boolean(o.bloqueio),
      onclick: () => executarAcao(o.acao, instrucao.value),
    },
    o.rotulo,
  );

  return h(
    "section",
    { class: "cartao" },
    h(
      "div",
      { class: "cartao-topo" },
      h("span", { class: "rotulo" }, perfil?.nome ?? o.papel),
      perfil
        ? h(
            "span",
            { class: "pequeno-texto" },
            perfil.config.modelo,
          )
        : null,
    ),
    h("p", { class: "suave-texto" }, o.descricao),
    instrucao,
    h("div", { class: "botoes" }, botao, o.bloqueio ? h("span", { class: "pequeno-texto" }, o.bloqueio) : null),
  );
}
