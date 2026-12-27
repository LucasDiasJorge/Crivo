/**
 * A verificação: o app roda os testes do projeto, sem IA. Quem usa o cartão diz o que
 * cada botão faz, para ele servir ao PC e ao celular.
 */

import { dataCurta, duracao, type Filho, h } from "../dom.js";
import type { VisaoTask } from "../tipos.js";
import { t, traduzir } from "../i18n.js";
import type { Aviso } from "./avisos.js";

interface Opcoes {
  rodar: () => void;
  corrigir: () => void;
  /** O que dizer quando nenhum projeto da task tem comando de teste. */
  semComando: Filho;
  ocupado: boolean;
}

export function cartaoVerificacao(v: VisaoTask, o: Opcoes): HTMLElement {
  const ver = v.task.verificacao;
  const falhou = ver?.ok === false;
  const { checagens } = v;
  const semComando = !v.comando_teste.trim() && !checagens.length;
  // O código mudou depois: nem o verde nem o vermelho falam dele.
  const velha = v.gate.verificacao_velha;
  // O próximo passo, se ela trava (adiada com "Não travar…", não trava). Em Implementar,
  // sem nada rodado ainda, é o Desenvolvedor.
  const trava = v.gate.falta_verificar;
  const rodarJa = trava && (ver ? velha : v.task.etapa !== "implementar");

  return h(
    "section",
    { class: "cartao", id: "cartao-verificacao" },
    h(
      "div",
      { class: "cartao-topo" },
      h("span", { class: "rotulo" }, t("Verificação")),
      ver
        ? h("span", { class: `selo ${velha ? "aviso" : falhou ? "erro" : "ok"}` }, velha ? t("desatualizada") : falhou ? t("falhou (código {v})", { v: ver.codigo_saida ?? "?" }) : t("passou"))
        : null,
    ),
    h(
      "p",
      { class: "suave-texto" },
      semComando
        ? o.semComando
        : [
            t("Roda "),
            v.comando_teste.trim() ? h("code", null, v.comando_teste) : null,
            v.comando_teste.trim() && checagens.length ? " + " : null,
            checagens.join(" + "),
            t(" depois de cada trabalho do Desenvolvedor, sem IA e sem custo. Se o código mudar, o gate pede de novo."),
          ],
    ),
    ver?.partes.length
      ? h(
          "ul",
          { class: "partes-verificacao" },
          ver.partes.map((p) =>
            h("li", { title: p.comando }, h("span", { class: `selo ${p.ok ? "ok" : "erro"}` }, p.ok ? t("passou") : t("falhou")), h("span", null, traduzir(p.nome)), h("span", { class: "pequeno-texto" }, duracao(p.duracao_ms))),
          ),
        )
      : null,
    ver
      ? h(
          "details",
          { open: falhou },
          h("summary", null, t("Saída · {v} · {v2}", { v: dataCurta(ver.em), v2: duracao(ver.duracao_ms) })),
          h("pre", { class: "saida", style: "margin-top:8px" }, ver.saida || t("(sem saída)")),
        )
      : null,
    h(
      "div",
      { class: "botoes" },
      h("button", { class: `botao ${rodarJa ? "primario" : "secundario"}`, disabled: o.ocupado || semComando, onclick: o.rodar }, t("Rodar verificação")),
      falhou ? h("button", { class: `botao ${trava && !velha ? "primario" : "secundario"}`, disabled: o.ocupado, onclick: o.corrigir }, t("Corrigir com o Desenvolvedor")) : null,
    ),
  );
}

/** Como foram os testes que rodaram entre uma visão e outra da task (`null`: não rodaram). */
export function avisoDosTestes(antes: VisaoTask, depois: VisaoTask): Aviso | null {
  const ver = depois.task.verificacao;
  if (!ver || ver.em === antes.task.verificacao?.em) return null;
  return ver.ok ? { texto: t("Os testes do projeto passaram."), erro: false } : { texto: t("Os testes do projeto falharam."), erro: true };
}
