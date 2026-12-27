/**
 * O cartão de chamar um agente de IA: quem é, com que modelo, um campo
 * opcional de instrução e o botão. (O custo aparece depois; no teto da task, se houver um, o Rust recusa.)
 */

import { executarAcao } from "../acoes.js";
import { h } from "../dom.js";
import { definir, estado, pastaAtual, visaoAtual } from "../estado.js";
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

/** A instrução ainda não enviada, por task e ação: a tela pode se redesenhar enquanto você digita. */
const instrucoes = new Map<string, string>();

export function cartaoAgente(o: Opcoes): HTMLElement {
  const chave = `${pastaAtual()}/${visaoAtual().task.id}/${o.acao}`;
  const perfil = estado.equipe.find((f) => f.papel === o.papel);
  const instrucao = h("input", {
    type: "text",
    value: instrucoes.get(chave) ?? "",
    placeholder: t("Instrução extra (opcional): ex. foque em segurança"),
    oninput: () => instrucoes.set(chave, instrucao.value),
  });
  const chamar = async () => {
    const texto = instrucao.value;
    // Sai antes: a tela se redesenha assim que a resposta chega. Falhou ou parou? A instrução volta.
    instrucoes.delete(chave);
    if ((await executarAcao(o.acao, texto)) || !texto || instrucoes.has(chave)) return;
    instrucoes.set(chave, texto);
    definir({});
  };
  const ocupado = estado.executando !== null;

  const botao = h(
    "button",
    {
      class: `botao ${o.principal ? "primario" : "secundario"}`,
      disabled: ocupado || Boolean(o.bloqueio),
      onclick: () => void chamar(),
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
