// Um navegador de mentira para testar a tela sem abrir o app: importe antes de qualquer
// módulo de ui/js/ (o `npm run check` compila antes de testar).
import { Window } from "happy-dom";

const janela = new Window({ url: "http://localhost/" });
const daJanela = (nome) => janela[nome].bind(janela);
Object.assign(globalThis, { window: janela, document: janela.document, localStorage: janela.localStorage, getSelection: daJanela("getSelection"), getComputedStyle: daJanela("getComputedStyle") });
for (const nome of ["Node", "Element", "HTMLElement", "HTMLInputElement", "HTMLDialogElement", "NodeFilter", "Text", "DocumentFragment", "Range", "Event", "InputEvent", "MouseEvent"]) globalThis[nome] = janela[nome];

// Um aviso some sozinho em segundos: os testes não esperam por ele para acabar.
const { setTimeout: daquiA } = globalThis;
globalThis.setTimeout = (fazer, ms, ...resto) => {
  const hora = daquiA(fazer, ms, ...resto);
  return ms > 1000 ? hora.unref() : hora;
};

/** Página limpa, com os lugares que o index.html dá aos avisos e aos diálogos. */
export function paginaLimpa() {
  document.body.innerHTML = '<div id="avisos"></div><dialog id="dialogo"></dialog>';
}

export const avisos = () => [...document.querySelectorAll(".aviso-toast")].map((a) => a.textContent);

/** Deixa as promessas em andamento chegarem à tela. */
export const respirar = () => new Promise((ok) => setTimeout(ok));

/** O botão do diálogo aberto com esse texto. */
export function clicar(texto) {
  const botao = [...document.querySelectorAll("#dialogo button")].find((b) => b.textContent === texto);
  if (!botao) throw new Error(`Sem o botão "${texto}" no diálogo`);
  botao.click();
  return respirar();
}

export function escrever(seletor, texto) {
  const campo = document.querySelector(`#dialogo ${seletor}`);
  campo.value = texto;
  campo.dispatchEvent(new Event("input", { bubbles: true }));
}
