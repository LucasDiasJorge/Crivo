/**
 * A dica para a correção de um achado ou de um critério. Salva sozinha: ao sair do
 * campo ou pouco depois de parar de digitar. O que ainda não foi gravado fica aqui,
 * para não sumir se a tela da task se redesenhar no meio.
 */

import { orientar } from "../acoes.js";
import { h } from "../dom.js";
import { pastaAtual, visaoAtual } from "../estado.js";

const ESPERA_MS = 700;
const digitadas = new Map<string, string>();
const esperas = new Map<string, number>();

export function campoDica(itemId: string, salva: string, placeholder: string): HTMLInputElement {
  // Presos agora: ao gravar, a task aberta já pode ser outra.
  const [pasta, taskId] = [pastaAtual(), visaoAtual().task.id];
  const chave = `${pasta}/${taskId}/${itemId}`;

  const gravar = async () => {
    window.clearTimeout(esperas.get(chave));
    const texto = digitadas.get(chave);
    if (texto === undefined) return;
    if ((await orientar(pasta, taskId, itemId, texto)) && digitadas.get(chave) === texto) digitadas.delete(chave);
  };
  const campo = h("input", {
    type: "text",
    class: "campo-dica",
    value: digitadas.get(chave) ?? salva,
    placeholder,
    oninput: () => {
      digitadas.set(chave, campo.value);
      window.clearTimeout(esperas.get(chave));
      esperas.set(chave, window.setTimeout(() => void gravar(), ESPERA_MS));
    },
    onchange: () => void gravar(),
  });
  return campo;
}
