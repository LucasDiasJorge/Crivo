/** O que você ajusta no painel do diff, e a janela lembra: a largura e o jeito de mostrar. */

import { h, porId, trocar } from "../../dom.js";
import { t } from "../../i18n.js";
import { lembrado, lembrar } from "../../lembranca.js";

const CHAVE = "crivo-diff";
const LARGURA_MINIMA = 360;

export const preferencias = { largura: 0, ladoALado: true, ...guardadas() };

function guardadas(): object {
  try {
    return JSON.parse(lembrado(CHAVE) ?? "{}") as object;
  } catch {
    return {}; // Alguém mexeu no que estava guardado: começa do padrão.
  }
}

function guardar(mudanca: Partial<typeof preferencias>): void {
  lembrar(CHAVE, JSON.stringify(Object.assign(preferencias, mudanca)));
}

export const modos = h("div", { class: "segmentado", role: "group", "aria-label": t("Jeito de mostrar o diff") });
export const puxador = h("div", { class: "diff-puxador", role: "separator", "aria-orientation": "vertical", tabindex: "0", title: t("Arraste para mudar a largura"), "aria-label": t("Largura do diff") });

/** Os dois jeitos de ler o diff. */
export function desenharModos(aoMudar: (ladoALado: boolean) => void): void {
  const botao = (ladoALado: boolean, rotulo: string) =>
    h(
      "button",
      {
        type: "button",
        class: preferencias.ladoALado === ladoALado ? "escolhido" : "",
        "aria-pressed": String(preferencias.ladoALado === ladoALado),
        onclick: () => {
          guardar({ ladoALado });
          desenharModos(aoMudar);
          aoMudar(ladoALado);
        },
      },
      rotulo,
    );
  trocar(modos, botao(true, t("Lado a lado")), botao(false, t("Em linha")));
}

/** Quem não deixa o painel engolir o conteúdo é o diff.css (ele sabe a largura da lateral). */
export function mudarLargura(largura: number): void {
  preferencias.largura = Math.max(LARGURA_MINIMA, Math.min(largura, window.innerWidth));
  document.documentElement.style.setProperty("--largura-diff-pedida", `${preferencias.largura}px`);
}

export function ligarPuxador(): void {
  puxador.addEventListener("pointerdown", (e) => {
    e.preventDefault();
    puxador.setPointerCapture(e.pointerId);
    const mover = (m: PointerEvent) => mudarLargura(window.innerWidth - m.clientX);
    puxador.addEventListener("pointermove", mover);
    puxador.addEventListener(
      "lostpointercapture",
      () => {
        puxador.removeEventListener("pointermove", mover);
        guardar({});
      },
      { once: true },
    );
  });
  puxador.addEventListener("keydown", (e) => {
    if (e.altKey || (e.key !== "ArrowLeft" && e.key !== "ArrowRight")) return;
    e.preventDefault();
    mudarLargura(porId("diff").offsetWidth + (e.key === "ArrowLeft" ? 40 : -40));
    guardar({});
  });
}
