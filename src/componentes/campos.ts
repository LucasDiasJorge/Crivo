/** Os campos dos formulários: cada um entrega o valor novo a quem o criou, sem lidar com o evento. */

import { type Filho, h, type Props } from "../dom.js";

/** O rótulo em cima, o campo e, se houver, a dica embaixo. */
export const campo = (rotulo: string, entrada: HTMLElement, dica?: Filho) => h("label", { class: "campo" }, h("span", null, rotulo), entrada, dica ? h("span", { class: "pequeno-texto" }, dica) : null);

export function texto(valor: string, aoMudar: (valor: string) => unknown, props: Props = {}): HTMLInputElement {
  const el = h("input", { type: "text", value: valor, ...props, oninput: () => aoMudar(el.value) });
  return el;
}

export const numero = (valor: number, aoMudar: (valor: number) => unknown, props: Props = {}) => texto(String(valor), (v) => aoMudar(Number(v)), { type: "number", ...props });

export function textoLongo(valor: string, aoMudar: (valor: string) => unknown, props: Props = {}): HTMLTextAreaElement {
  const el = h("textarea", { value: valor, ...props, oninput: () => aoMudar(el.value) });
  return el;
}

export function seletor<T extends string>(opcoes: readonly (readonly [T, string])[], escolhida: T, aoMudar: (valor: T) => unknown, props: Props = {}): HTMLSelectElement {
  const el = h(
    "select",
    { ...props, onchange: () => aoMudar(el.value as T) },
    opcoes.map(([valor, rotulo]) => h("option", { value: valor, selected: valor === escolhida }, rotulo)),
  );
  return el;
}

/** Uma caixa de marcar com o texto ao lado. */
export function caixa(rotulo: Filho, marcada: boolean, aoMudar: (marcada: boolean) => unknown, props: Props = {}): HTMLLabelElement {
  const el = h("input", { type: "checkbox", checked: marcada, onchange: () => aoMudar(el.checked) });
  return h("label", { class: "opcao", ...props }, el, h("span", null, rotulo));
}
