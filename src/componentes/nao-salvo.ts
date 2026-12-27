/**
 * O que você digitou e ainda não salvou não pode sumir quando a tela se redesenha
 * (o celular mexeu em algo, uma resposta chegou) nem quando você sai dela e volta.
 *
 * Cada tela com "Salvar" cria um `formulario` por parte que se salva junto. A
 * primeira mudança guarda essa parte aqui; daí em diante:
 * - a tela aberta não se redesenha sozinha (main.ts › `manterTela`): o cursor fica
 *   onde está;
 * - ao voltar para a tela, ela usa a parte guardada (`guardado`) no lugar de uma nova.
 * Salvar ou descartar solta. Fica só na memória: há segredos no meio (as variáveis,
 * o token do Jira), e eles nunca vão para o disco por aqui.
 */

import { type Filho, h, trocar } from "../dom.js";
import { definir } from "../estado.js";
import { t } from "../i18n.js";
import { confirmar } from "./dialogo.js";

interface Guardado {
  partes: unknown;
  /** Conta as mudanças: salvar só solta se nada mudou enquanto gravava. */
  versao: number;
}

const guardados = new Map<string, Guardado>();
let forcado = false;

/** A parte da tela que você mudou e não salvou, se houver. */
export function guardado<T>(chave: string): T | undefined {
  return guardados.get(chave)?.partes as T | undefined;
}

/** Há algo não salvo em `conteudo`? Então a mesma tela não se redesenha. */
export function manterTela(conteudo: Element): boolean {
  return !forcado && conteudo.querySelector("[data-nao-salvo]") !== null;
}

/** Redesenha mesmo com algo não salvo (que continua guardado): depois de uma ação sua. */
export function redesenhar(): void {
  forcado = true;
  try {
    definir({});
  } finally {
    forcado = false;
  }
}

export interface Formulario {
  /** "não salvo" e o botão Descartar; vazio (ou `texto`) quando não há o que salvar. */
  situacao: HTMLElement;
  /** Diz qual é o elemento da tela e o que guardar dela. Chame uma vez, com a parte pronta. */
  prender(elemento: HTMLElement, partes: unknown): void;
  mudou(): void;
  sujo(): boolean;
  /** Grava e solta. Se falhar, ou se você mudar algo enquanto grava, continua guardado. */
  gravar(acao: () => Promise<unknown>): Promise<void>;
  soltar(): void;
}

export function formulario(chave: string, texto = ""): Formulario {
  const situacao = h("span", { class: "nao-salvo pequeno-texto" }, texto);
  let elemento: HTMLElement | null = null;
  let partes: unknown;

  const mostrar = () => {
    if (elemento) elemento.toggleAttribute("data-nao-salvo", guardados.has(chave));
    if (!guardados.has(chave)) return trocar(situacao);
    trocar(situacao, t("não salvo"), h("button", { type: "button", class: "botao fantasma pequeno", onclick: () => void descartar() }, t("Descartar")));
  };
  const soltar = () => {
    guardados.delete(chave);
    mostrar();
  };
  const descartar = async () => {
    if (!(await confirmar(t("Descartar o que você escreveu?"), t("O que você mudou aqui ainda não foi salvo."), t("Descartar")))) return;
    soltar();
    redesenhar();
  };

  return {
    situacao,
    prender(el, p) {
      elemento = el;
      partes = p;
      if (guardados.has(chave)) mostrar();
    },
    mudou() {
      const antes = guardados.get(chave);
      guardados.set(chave, { partes, versao: (antes?.versao ?? 0) + 1 });
      if (!antes) mostrar();
    },
    sujo: () => guardados.has(chave),
    async gravar(acao) {
      const versao = guardados.get(chave)?.versao;
      await acao();
      if (guardados.get(chave)?.versao === versao) soltar();
    },
    soltar,
  };
}

/** Um cartão que se salva junto. Com algo por salvar, volta o mesmo, de onde você parou. */
export function cartaoComSalvar(chave: string, montar: (form: Formulario) => Filho[]): HTMLElement {
  const emEdicao = guardado<HTMLElement>(chave);
  if (emEdicao) return emEdicao;
  const form = formulario(chave);
  const cartao = h("section", { class: "cartao", oninput: form.mudou }, montar(form));
  form.prender(cartao, cartao);
  return cartao;
}

/**
 * Põe em `atual` só o que você mudou de `antes` para `depois`. Uma tela aberta há
 * um tempo tem a config inteira de quando abriu: gravá-la como está desfaria o que
 * mudou em outro lugar enquanto isso.
 */
export function aplicarMudancas<T>(antes: T, depois: T, atual: T): T {
  if (JSON.stringify(antes) === JSON.stringify(depois)) return atual;
  if (!eObjeto(antes) || !eObjeto(depois) || !eObjeto(atual)) return depois;
  const junto: Record<string, unknown> = { ...atual };
  for (const chave of Object.keys(depois)) junto[chave] = aplicarMudancas(antes[chave], depois[chave], atual[chave]);
  return junto as T;
}

const eObjeto = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null && !Array.isArray(v);
