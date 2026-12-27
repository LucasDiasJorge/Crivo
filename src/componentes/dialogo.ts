/**
 * Diálogos modais com o elemento nativo <dialog> (sem biblioteca).
 *
 * Cada função devolve uma Promise que resolve quando o dev responde. Assim o
 * código que pergunta fica linear:
 *
 *   const titulo = await perguntar({ titulo: "Nova task", campo: "Título" });
 *   if (titulo === null) return; // cancelou
 */

import { h, porId, trocar } from "../dom.js";
import { t } from "../i18n.js";

interface OpcoesPergunta {
  titulo: string;
  texto?: string;
  /** Rótulo do campo de texto. Sem ele, o diálogo é só de confirmação. */
  campo?: string;
  valorInicial?: string;
  multilinha?: boolean;
  confirmar?: string;
  /** Campo pode ficar vazio? */
  opcional?: boolean;
}

/** Para `perguntarMais`: uma escolha entre opções e caixas de marcar. */
interface OpcoesMais extends OpcoesPergunta {
  escolha?: { rotulo: string; opcoes: { valor: string; texto: string }[]; inicial?: string };
  /** Uma escolha entre muitas opções: um <select>, com a primeira já escolhida. */
  lista?: { rotulo: string; opcoes: { valor: string; texto: string }[] };
  marcar?: { texto: string; inicial?: boolean }[];
  /** Um título acima das caixas de marcar. */
  rotuloMarcar?: string;
  /** Outros textos, embaixo do primeiro. */
  outros?: { campo: string; valorInicial?: string; opcional?: boolean }[];
}

export interface RespostaMais {
  texto: string;
  escolha: string;
  lista: string;
  marcados: boolean[];
  outros: string[];
}

/** Pergunta um texto. Resolve com o texto, ou `null` se cancelar. */
export async function perguntar(opcoes: OpcoesPergunta): Promise<string | null> {
  return (await perguntarMais(opcoes))?.texto ?? null;
}

/** Como `perguntar`, mas também com uma escolha (ex.: tipo) e caixas de marcar. */
export function perguntarMais(opcoes: OpcoesMais): Promise<RespostaMais | null> {
  const dialogo = porId<HTMLDialogElement>("dialogo");

  return new Promise((resolver) => {
    const entrada = opcoes.campo
      ? opcoes.multilinha
        ? h("textarea", { rows: opcoes.outros ? 4 : 8, class: "mono", value: opcoes.valorInicial ?? "" })
        : h("input", { type: "text", value: opcoes.valorInicial ?? "" })
      : null;

    let escolhida = opcoes.escolha?.inicial ?? opcoes.escolha?.opcoes[0]?.valor ?? "";
    const escolha = opcoes.escolha
      ? h(
          "div",
          { class: "campo" },
          h("span", null, opcoes.escolha.rotulo),
          h(
            "div",
            { class: "segmentado" },
            opcoes.escolha.opcoes.map((o) =>
              h(
                "button",
                {
                  type: "button",
                  class: o.valor === escolhida ? "escolhido" : "",
                  onclick: (e: Event) => {
                    escolhida = o.valor;
                    const alvo = e.currentTarget as HTMLElement;
                    alvo.parentElement?.querySelectorAll("button").forEach((b) => b.classList.toggle("escolhido", b === alvo));
                  },
                },
                o.texto,
              ),
            ),
          ),
        )
      : null;
    const outros = (opcoes.outros ?? []).map((o) => ({ ...o, entrada: h("textarea", { rows: 3, value: o.valorInicial ?? "" }) }));
    const lista = opcoes.lista
      ? h(
          "select",
          null,
          opcoes.lista.opcoes.map((o) => h("option", { value: o.valor }, o.texto)),
        )
      : null;
    const caixas = (opcoes.marcar ?? []).map((m) => h("input", { type: "checkbox", checked: m.inicial ?? false }));

    const cancelar = h("button", { type: "button", class: "botao secundario" }, t("Cancelar"));
    const ok = h("button", { type: "submit", class: "botao primario" }, opcoes.confirmar ?? t("Confirmar"));

    const formulario = h(
      "form",
      { method: "dialog" },
      h("h2", null, opcoes.titulo),
      opcoes.texto ? h("p", { class: "suave-texto" }, opcoes.texto) : null,
      entrada ? h("label", { class: "campo" }, h("span", null, opcoes.campo), entrada) : null,
      outros.map((o) => h("label", { class: "campo" }, h("span", null, o.campo), o.entrada)),
      lista ? h("label", { class: "campo" }, h("span", null, opcoes.lista?.rotulo), lista) : null,
      escolha,
      opcoes.rotuloMarcar && caixas.length ? h("span", { class: "rotulo" }, opcoes.rotuloMarcar) : null,
      (opcoes.marcar ?? []).map((m, i) => h("label", { class: "opcao" }, caixas[i], h("span", null, m.texto))),
      h("div", { class: "botoes", style: "justify-content:flex-end" }, cancelar, ok),
    );

    let respondeu = false;
    const responder = (valor: string | null) => {
      if (respondeu) return;
      respondeu = true;
      dialogo.close();
      resolver(valor === null ? null : { texto: valor, escolha: escolhida, lista: lista?.value ?? "", marcados: caixas.map((c) => c.checked), outros: outros.map((o) => o.entrada.value.trim()) });
    };

    formulario.addEventListener("submit", (evento) => {
      evento.preventDefault();
      const valor = entrada ? entrada.value.trim() : "ok";
      if (entrada && !valor && !opcoes.opcional) {
        entrada.focus();
        return;
      }
      const falta = outros.find((o) => !o.opcional && !o.entrada.value.trim());
      if (falta) {
        falta.entrada.focus();
        return;
      }
      responder(valor);
    });
    cancelar.addEventListener("click", () => responder(null));
    // Esc fecha o <dialog> nativo: conta como cancelar.
    dialogo.addEventListener("close", () => responder(null), { once: true });

    trocar(dialogo, formulario);
    dialogo.showModal();
    (entrada ?? ok).focus();
  });
}

/** Pede um "sim". Resolve `true` se confirmar. */
export async function confirmar(titulo: string, texto: string, rotulo = t("Confirmar")): Promise<boolean> {
  return (await perguntar({ titulo, texto, confirmar: rotulo })) !== null;
}
