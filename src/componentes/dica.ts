/**
 * A dica para a correção de um achado ou de um critério. Salva sozinha: ao sair do
 * campo ou pouco depois de parar de digitar. O que ainda não foi gravado fica aqui,
 * para não sumir se a tela da task se redesenhar no meio.
 */

import { h } from "../dom.js";

const ESPERA_MS = 700;
const digitadas = new Map<string, string>();
const esperas = new Map<string, number>();

interface Opcoes {
  /** O que já está gravado. */
  salva: string;
  placeholder: string;
  /** De que item é a dica (única entre todas as tasks). */
  chave: string;
  gravar: (texto: string) => Promise<boolean>;
}

export function campoDica({ salva, placeholder, chave, gravar }: Opcoes): HTMLInputElement {
  const gravarJa = async () => {
    window.clearTimeout(esperas.get(chave));
    const texto = digitadas.get(chave);
    if (texto === undefined) return;
    if ((await gravar(texto)) && digitadas.get(chave) === texto) digitadas.delete(chave);
  };
  const campo = h("input", {
    type: "text",
    class: "campo-dica",
    value: digitadas.get(chave) ?? salva,
    placeholder,
    oninput: () => {
      digitadas.set(chave, campo.value);
      window.clearTimeout(esperas.get(chave));
      esperas.set(chave, window.setTimeout(() => void gravarJa(), ESPERA_MS));
    },
    onchange: () => void gravarJa(),
  });
  return campo;
}
