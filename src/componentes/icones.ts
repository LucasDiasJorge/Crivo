/**
 * Ícones de traço (SVG 24×24, cor do texto). Poucos e desenhados à mão: só
 * os que a interface usa. Para um novo, acrescente o desenho em `DESENHOS`.
 *
 * SVG precisa de `createElementNS` (o `h()` de dom.ts cria elementos HTML).
 */

const NS = "http://www.w3.org/2000/svg";

/** Cada ícone: caminhos `d` de <path>, desenhados com traço. */
const DESENHOS = {
  biblioteca: ["M5 4.5A1.5 1.5 0 0 1 6.5 3H19v15H6.5A1.5 1.5 0 0 0 5 19.5z", "M5 19.5A1.5 1.5 0 0 0 6.5 21H19"],
  celular: ["M8 3h8a1.5 1.5 0 0 1 1.5 1.5v15A1.5 1.5 0 0 1 16 21H8a1.5 1.5 0 0 1-1.5-1.5v-15A1.5 1.5 0 0 1 8 3z", "M11 18h2"],
  aparencia: ["M12 4a8 8 0 1 0 0 16a8 8 0 1 0 0-16z", "M12 4v16", "M12 8h4.5", "M12 12h8", "M12 16h4.5"],
  trocar: ["M7 10l5-5 5 5", "M7 14l5 5 5-5"],
  mais: ["M12 5v14", "M5 12h14"],
  seta: ["M9 6l6 6-6 6"],
} as const;

export type NomeIcone = keyof typeof DESENHOS;

export function icone(nome: NomeIcone, tamanho = 18): SVGSVGElement {
  const svg = document.createElementNS(NS, "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("width", String(tamanho));
  svg.setAttribute("height", String(tamanho));
  svg.setAttribute("fill", "none");
  svg.setAttribute("stroke", "currentColor");
  svg.setAttribute("stroke-width", "1.6");
  svg.setAttribute("stroke-linecap", "round");
  svg.setAttribute("stroke-linejoin", "round");
  svg.setAttribute("aria-hidden", "true");
  for (const d of DESENHOS[nome]) {
    const p = document.createElementNS(NS, "path");
    p.setAttribute("d", d);
    svg.appendChild(p);
  }
  return svg;
}
