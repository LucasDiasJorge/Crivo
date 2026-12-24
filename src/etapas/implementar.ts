/**
 * Etapa 3 · Implementar: o Desenvolvedor implementa (ou você mesmo), e o app
 * roda o comando de teste do projeto. A verificação é o gate: local e sem IA.
 */

import { adiarChecagem, executarAcao, irPara, rodarVerificacao } from "../acoes.js";
import { cartaoAmbienteTask } from "../componentes/ambiente-task.js";
import { cartaoSpecLeitura } from "../componentes/editor.js";
import { cartaoAgente } from "../componentes/agente.js";
import { abrirDiff, podeVerDiff } from "../componentes/diff.js";
import { cartaoGate } from "../componentes/gate.js";
import { linhaVoltarAtras } from "../componentes/voltar-atras.js";
import { dataCurta, duracao, h } from "../dom.js";
import { estado, noWorkspace } from "../estado.js";
import type { VisaoTask } from "../tipos.js";
import { t } from "../i18n.js";

export function desenharImplementar(v: VisaoTask): HTMLElement {
  const item = v.task;
  return h(
    "div",
    { class: "grade-task" },
    h(
      "div",
      { class: "coluna" },
      cartaoSpecLeitura(v),
      cartaoAgente({
        papel: "desenvolvedor",
        acao: "implementar",
        rotulo: item.implementacao ? t("Implementar de novo") : t("Implementar"),
        descricao: v.task.pequena
          ? t("Segue a spec, com a menor mudança possível, e roda o comando de teste. Nunca commita.")
          : t("Segue a spec e o plano, escreve os testes dos critérios e roda o comando de teste. Nunca commita."),
        principal: !item.implementacao,
      }),
      item.implementacao ? cartaoRelato(v) : null,
      cartaoVerificacao(v),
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
      h("span", { class: "rotulo" }, r.correcao ? t("Última correção") : t("Última implementação")),
      h("span", { class: "pequeno-texto" }, dataCurta(r.em)),
    ),
    h("p", null, r.resumo),
    r.arquivos_alterados.length ? h("p", { class: "pequeno-texto mono" }, r.arquivos_alterados.join(" · ")) : null,
    r.testes_rodados ? h("p", { class: "pequeno-texto" }, t("Testes: "), h("span", { class: "mono" }, r.testes_rodados)) : null,
    r.pendencias.length
      ? h(
          "div",
          { class: "cartao suave" },
          h("span", { class: "rotulo" }, t("Pendências para você")),
          h(
            "ul",
            null,
            r.pendencias.map((p) => h("li", null, p)),
          ),
        )
      : null,
  );
}

function cartaoVerificacao(v: VisaoTask): HTMLElement {
  const ver = v.task.verificacao;
  const ocupado = estado.executando !== null;
  const semComando = !v.comando_teste.trim();

  return h(
    "section",
    { class: "cartao" },
    h(
      "div",
      { class: "cartao-topo" },
      h("span", { class: "rotulo" }, t("Verificação")),
      ver ? h("span", { class: `selo ${ver.ok ? "ok" : "erro"}` }, ver.ok ? t("passou") : t("falhou (código {v})", { v: ver.codigo_saida ?? "?" })) : null,
    ),
    semComando && noWorkspace()
      ? h("p", { class: "suave-texto" }, t("Nenhum projeto do workspace tem comando de teste: configure nos Ajustes de cada um."))
      : semComando
      ? h(
          "p",
          { class: "suave-texto" },
          t("Sem comando de teste configurado. "),
          h("a", { href: "#", onclick: (e: Event) => (e.preventDefault(), irPara("equipe")) }, t("Configurar")),
        )
      : h("p", { class: "suave-texto" }, t("Roda "), h("code", null, v.comando_teste), t(" na pasta do projeto. Sem IA, sem custo.")),
    ver
      ? h(
          "details",
          { open: !ver.ok },
          h("summary", null, t("Saída · {v} · {v2}", { v: dataCurta(ver.em), v2: duracao(ver.duracao_ms) })),
          h("pre", { class: "saida", style: "margin-top:8px" }, ver.saida || t("(sem saída)")),
        )
      : null,
    h(
      "div",
      { class: "botoes" },
      h("button", { class: "botao secundario", disabled: ocupado || semComando, onclick: rodarVerificacao }, t("Rodar verificação")),
      ver && !ver.ok
        ? h("button", { class: "botao primario", disabled: ocupado, onclick: () => executarAcao("corrigir_verificacao") }, t("Corrigir com o Desenvolvedor"))
        : null,
    ),
  );
}

/** `git diff --stat` da task. */
export function cartaoMudancas(v: VisaoTask): HTMLElement {
  return h(
    "section",
    { class: "cartao suave" },
    h(
      "div",
      { class: "cartao-topo" },
      h("span", { class: "rotulo" }, t("Mudanças no código")),
      podeVerDiff() ? h("button", { class: "botao fantasma pequeno", onclick: abrirDiff }, t("Ver o diff")) : null,
    ),
    v.diff_estatistica.trim()
      ? h("pre", { class: "mono estatistica" }, v.diff_estatistica.trim())
      : h("p", { class: "vazio" }, t("Nenhuma mudança (ou a pasta não é um repositório Git).")),
    linhaVoltarAtras(v),
  );
}
