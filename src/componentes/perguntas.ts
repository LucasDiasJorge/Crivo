/**
 * O cartão "Perguntas sobre o escopo", logo abaixo das etapas da task: o que os
 * agentes perguntaram (Q1, Q2…) em vez de supor. Enquanto houver pergunta sem
 * resposta, o gate da etapa espera.
 *
 * Cada pergunta traz respostas prontas (a recomendada primeiro), um campo para
 * escrever a sua e "O agente decide". As respostas vão para a spec e para o
 * prompt de todos. As já respondidas ficam recolhidas, com "Mudar".
 *
 * Serve ao PC (acoes.ts) e ao celular: quem chama diz o que "salvar" faz.
 */

import { h } from "../dom.js";
import type { Etapa, Pergunta, RespostaPergunta, VisaoTask } from "../tipos.js";
import { t } from "../i18n.js";

export interface AcoesPerguntas {
  /** Salva as respostas; com `continuar`, roda de novo o agente da etapa. */
  responder: (respostas: RespostaPergunta[], continuar: boolean) => void;
  /** O nome de um agente (para dizer quem perguntou). */
  nomeDoAgente: (papel: Pergunta["papel"]) => string;
}

/** O que o botão principal faz depois de salvar, em cada etapa. */
const CONTINUAR: Partial<Record<Etapa, string>> = {
  especificar: t("Responder e escrever a spec"),
  planejar: t("Responder e refazer o plano"),
  implementar: t("Responder e ajustar o código"),
  revisar: t("Responder e revisar de novo"),
  qa: t("Responder e testar de novo"),
};

interface Rascunho {
  texto: string;
  delegar: boolean;
}

/**
 * O que você está escrevendo, por pergunta: a tela é redesenhada a cada mudança
 * do estado e o texto não pode se perder.
 */
const rascunhos = new Map<string, Rascunho>();
/** Respostas reabertas com "Mudar": guarda qual resposta era (salvar outra fecha). */
const reabertas = new Map<string, string>();

export function cartaoPerguntas(v: VisaoTask, a: AcoesPerguntas, ocupado: boolean): HTMLElement | null {
  // `?? []`: o celular pode estar ligado a um PC de versão anterior.
  const todas = v.task.perguntas ?? [];
  const entendimento = v.task.entendimento ?? "";
  if (!todas.length && !entendimento) return null;

  const chave = (p: Pergunta) => `${v.task.id}:${p.id}`;
  const cartao = h("section", { class: "cartao perguntas" });

  const desenhar = () => {
    const editando = (p: Pergunta) => p.situacao === "aberta" || reabertas.get(chave(p)) === p.respondida_em;
    const abertas = todas.filter(editando);
    const respondidas = todas.filter((p) => !editando(p));
    const esperando = todas.filter((p) => p.situacao === "aberta").length;
    cartao.classList.toggle("destaque", esperando > 0);

    const rascunho = (p: Pergunta): Rascunho => {
      const r = rascunhos.get(chave(p)) ?? { texto: "", delegar: false };
      rascunhos.set(chave(p), r);
      return r;
    };
    const pronta = (p: Pergunta) => rascunho(p).delegar || rascunho(p).texto.trim() !== "";

    // --- Botões: ligam e desligam enquanto você responde, sem redesenhar -------
    const falta = h("span", { class: "pequeno-texto", role: "status" });
    const enviar = (continuar: boolean) => () =>
      a.responder(
        abertas.filter(pronta).map((p) => ({ id: p.id, resposta: rascunho(p).delegar ? "" : rascunho(p).texto.trim(), delegar: rascunho(p).delegar })),
        continuar,
      );
    const rotulo = CONTINUAR[v.task.etapa];
    const principal = rotulo ? h("button", { class: "botao primario", onclick: enviar(true) }, rotulo) : null;
    const salvar = h("button", { class: `botao ${principal ? "secundario" : "primario"}`, onclick: enviar(false) }, t("Só salvar"));
    const delegarResto = h(
      "button",
      {
        class: "botao fantasma",
        onclick: () => {
          for (const p of abertas) if (!pronta(p)) rascunho(p).delegar = true;
          desenhar();
        },
      },
      t("O agente decide o resto"),
    );
    const atualizar = () => {
      const restam = abertas.filter((p) => !pronta(p)).length;
      if (principal) principal.disabled = ocupado || restam > 0;
      salvar.disabled = restam === abertas.length;
      delegarResto.hidden = restam === 0;
      falta.textContent = restam ? t("Falta responder {restam}.", { restam }) : "";
    };

    cartao.replaceChildren(
      h(
        "div",
        { class: "cartao-topo" },
        h("span", { class: "rotulo" }, t("Perguntas sobre o escopo")),
        esperando ? h("span", { class: "selo destaque" }, t("{esperando} esperando você", { esperando })) : todas.length ? h("span", { class: "selo ok" }, t("respondidas")) : h("span", { class: "selo ok" }, t("sem dúvidas")),
      ),
      ...(entendimento ? [h("p", { class: "entendimento" }, h("strong", null, t("O que o Entrevistador entendeu: ")), entendimento)] : []),
      ...(abertas.length
        ? [
            h("ol", { class: "lista-perguntas" }, abertas.map((p) => pergunta(p, a.nomeDoAgente(p.papel), rascunho(p), atualizar))),
            h("div", { class: "botoes" }, principal, salvar, delegarResto, falta),
          ]
        : []),
      ...(respondidas.length
        ? [
            h(
              "details",
              null,
              h("summary", null, t("Respondidas ({length})", { length: respondidas.length })),
              h(
                "ul",
                { class: "lista-respondidas" },
                respondidas.map((p) =>
                  h(
                    "li",
                    null,
                    h("div", null, h("span", { class: "suave-texto" }, `${p.id} · ${p.texto}`), h("strong", null, p.situacao === "delegada" ? t("O agente decide") : p.resposta)),
                    v.task.etapa === "concluida"
                      ? null
                      : h(
                          "button",
                          {
                            class: "botao fantasma pequeno",
                            onclick: () => {
                              reabertas.set(chave(p), p.respondida_em ?? "");
                              rascunhos.set(chave(p), { texto: p.resposta, delegar: p.situacao === "delegada" });
                              desenhar();
                            },
                          },
                          t("Mudar"),
                        ),
                  ),
                ),
              ),
            ),
          ]
        : []),
    );
    atualizar();
  };

  desenhar();
  return cartao;
}

/** Uma pergunta: o texto, por que importa, as respostas prontas e o campo livre. */
function pergunta(p: Pergunta, quem: string, r: Rascunho, aoMudar: () => void): HTMLElement {
  const campo = h("textarea", {
    rows: 1,
    placeholder: p.opcoes.length ? t("Ou escreva a sua resposta") : t("Sua resposta"),
    "aria-label": t("Resposta de {id}", { id: p.id }),
    value: r.texto,
    oninput: (e: Event) => {
      r.texto = (e.target as HTMLTextAreaElement).value;
      r.delegar = false;
      marcar();
    },
  });
  // Clicar numa resposta pronta escreve ela no campo: dá para completar.
  const opcoes = p.opcoes.map((o) =>
    h(
      "button",
      {
        type: "button",
        class: "filtro",
        onclick: () => {
          r.texto = r.texto === o ? "" : o;
          r.delegar = false;
          campo.value = r.texto;
          marcar();
        },
      },
      o,
    ),
  );
  const delegar = h(
    "button",
    {
      type: "button",
      class: "filtro delegar",
      title: t("O agente escolhe o mais simples e diz o que escolheu"),
      onclick: () => {
        r.delegar = !r.delegar;
        if (r.delegar) r.texto = campo.value = "";
        marcar();
      },
    },
    t("O agente decide"),
  );
  const marcar = () => {
    opcoes.forEach((b, i) => {
      b.classList.toggle("escolhido", r.texto === p.opcoes[i]);
      b.setAttribute("aria-pressed", String(r.texto === p.opcoes[i]));
    });
    delegar.classList.toggle("escolhido", r.delegar);
    delegar.setAttribute("aria-pressed", String(r.delegar));
    aoMudar();
  };
  const linha = h(
    "li",
    null,
    h("div", { class: "pequeno-texto" }, `${p.id} · ${quem}`),
    h("strong", null, p.texto),
    p.motivo ? h("div", { class: "pequeno-texto" }, t("Por que importa: {motivo}", { motivo: p.motivo })) : null,
    h("div", { class: "opcoes-pergunta" }, opcoes, delegar),
    campo,
  );
  marcar();
  return linha;
}
