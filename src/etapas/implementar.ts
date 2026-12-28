/**
 * Etapa 3 · Implementar: o Desenvolvedor implementa (ou você mesmo), e o app
 * roda o comando de teste do projeto. A verificação é o gate, local e sem IA, daqui
 * até o QA.
 */

import { irPara } from "../acoes/projeto.js";
import { adiarChecagem, executar, rodarVerificacao } from "../acoes/task.js";
import { cartaoAmbienteTask } from "../componentes/ambiente-task.js";
import { cartaoSpecLeitura } from "../componentes/editor.js";
import { cartaoAgente } from "../componentes/agente.js";
import { cartaoGate } from "../componentes/gate.js";
import { cartaoMudancas } from "../componentes/mudancas.js";
import { tituloDoRelato } from "../componentes/progresso-da-branch.js";
import { cartaoProposta } from "../componentes/proposta.js";
import { cartaoVerificacao } from "../componentes/verificacao.js";
import { dataCurta, h } from "../dom.js";
import { estado, noWorkspace } from "../estado.js";
import type { VisaoTask } from "../tipos.js";
import { t } from "../i18n.js";

export function desenharImplementar(v: VisaoTask): HTMLElement {
  const item = v.task;
  const faltaNaBranch = Boolean(item.implementacao?.da_branch && item.implementacao.pendencias.length);
  return h(
    "div",
    { class: "grade-task" },
    h(
      "div",
      { class: "coluna" },
      item.proposta ? cartaoProposta(item.proposta) : null,
      cartaoSpecLeitura(v),
      cartaoAgente({
        papel: "desenvolvedor",
        acao: "implementar",
        rotulo: faltaNaBranch ? t("Implementar o que falta") : item.implementacao ? t("Implementar de novo") : t("Implementar"),
        descricao: v.task.pequena
          ? t("Segue a spec, com a menor mudança possível, e roda o comando de teste. Nunca commita.")
          : t("Segue a spec e o plano, escreve os testes dos critérios e roda o comando de teste. Nunca commita."),
        principal: !item.implementacao || faltaNaBranch,
      }),
      item.implementacao ? cartaoRelato(v) : null,
      lugarDaVerificacao(v),
      cartaoMudancas(v),
    ),
    h("aside", { class: "coluna coluna-lateral" }, cartaoGate(v.gate, adiarChecagem), cartaoAmbienteTask(v)),
  );
}

/** O que o Desenvolvedor disse que fez. */
export function cartaoRelato(v: VisaoTask): HTMLElement {
  const r = v.task.implementacao;
  if (!r) return h("div");
  return h(
    "section",
    { class: "cartao" },
    h(
      "div",
      { class: "cartao-topo" },
      h("span", { class: "rotulo" }, tituloDoRelato(r)),
      h("span", { class: "pequeno-texto" }, dataCurta(r.em)),
    ),
    h("p", null, r.resumo),
    r.arquivos_alterados.length ? h("p", { class: "pequeno-texto mono" }, r.arquivos_alterados.join(" · ")) : null,
    r.testes_rodados ? h("p", { class: "pequeno-texto" }, t("Testes: "), h("span", { class: "mono" }, r.testes_rodados)) : null,
    r.pendencias.length
      ? h(
          "div",
          { class: "cartao suave" },
          h("span", { class: "rotulo" }, r.da_branch ? t("Falta no código") : t("Pendências para você")),
          h(
            "ul",
            null,
            r.pendencias.map((p) => h("li", null, p)),
          ),
        )
      : null,
    // Só aqui: em Revisar e no QA, quem confere o código são eles.
    v.task.etapa === "implementar"
      ? h(
          "div",
          { class: "botoes" },
          h(
            "button",
            { class: "botao fantasma pequeno", disabled: estado.executando !== null, title: t("Mexeu no código por fora? O Conferente relê o diff e diz o que já está feito em cada critério."), onclick: () => void executar("atualizar") },
            t("Reler o código da branch"),
          ),
        )
      : null,
  );
}

/** A verificação. Em Revisar e no QA, só aparece quando o gate pede os testes de novo. */
export function lugarDaVerificacao(v: VisaoTask): HTMLElement {
  if (v.task.etapa !== "implementar" && !v.gate.falta_verificar) return h("div", { id: "cartao-verificacao", hidden: true });
  return cartaoVerificacao(v, {
    rodar: () => void rodarVerificacao(),
    corrigir: () => void executar("corrigir_verificacao"),
    semComando: noWorkspace()
      ? t("Nenhum projeto do workspace tem comando de teste: configure nos Ajustes de cada um.")
      : [t("Sem comando de teste configurado. "), h("a", { href: "#", onclick: (e: Event) => (e.preventDefault(), irPara("equipe")) }, t("Configurar"))],
    ocupado: estado.executando !== null,
  });
}
