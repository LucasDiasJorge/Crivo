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
  fixar: ["M9 3.5h6l-1 5.5 3 3H7l3-3z", "M12 12v8.5"],
  atualizar: ["M19.5 12a7.5 7.5 0 1 1-2.2-5.3", "M19.5 4v5h-5"],
  fechar: ["M6.5 6.5l11 11", "M17.5 6.5l-11 11"],
  widget: ["M4 5h16v14H4z", "M12.5 12h4.5v4h-4.5z"],
  aparencia: ["M12 4a8 8 0 1 0 0 16a8 8 0 1 0 0-16z", "M12 4v16", "M12 8h4.5", "M12 12h8", "M12 16h4.5"],
  guia: ["M12 4a8 8 0 1 0 0 16a8 8 0 1 0 0-16z", "M9.8 9.8a2.2 2.2 0 1 1 3.3 1.9c-.7.4-1.1.9-1.1 1.6", "M12 16.2v.1"],
  inicio: ["M4.5 11L12 4.5l7.5 6.5", "M6.5 9.5v10h11v-10"],
  pasta: ["M4 6.5A1.5 1.5 0 0 1 5.5 5h4l2 2.5h7A1.5 1.5 0 0 1 20 9v8.5a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 4 17.5z"],
  visao: ["M5 4.5h14v15H5z", "M8.5 9h7", "M8.5 12.5h7", "M8.5 16h4"],
  ajustes: ["M4 8h9", "M17 8h3", "M15 6a2 2 0 1 0 0 4a2 2 0 1 0 0-4z", "M4 16h3", "M11 16h9", "M9 14a2 2 0 1 0 0 4a2 2 0 1 0 0-4z"],
  camadas: ["M12 4l8 4-8 4-8-4z", "M4 12l8 4 8-4", "M4 16l8 4 8-4"],
  trocar: ["M7 10l5-5 5 5", "M7 14l5 5 5-5"],
  lixeira: ["M5 7h14", "M9.5 7V4.5h5V7", "M6.5 7l.8 12.5h9.4L17.5 7", "M10.2 10.5v5.5", "M13.8 10.5v5.5"],
  mais: ["M12 5v14", "M5 12h14"],
  busca: ["M10.5 4.5a6 6 0 1 0 0 12a6 6 0 1 0 0-12z", "M15 15l4.5 4.5"],
  task: ["M5 5h14v14H5z", "M8.8 12.2l2.2 2.2 4.4-4.6"],
  diff: ["M5.5 3.5h13v17h-13z", "M12 7v5", "M9.5 9.5h5", "M9.5 16h5"],
  lateral: ["M5.5 5h13A1.5 1.5 0 0 1 20 6.5v11a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 4 17.5v-11A1.5 1.5 0 0 1 5.5 5z", "M9.5 5v14"],
  seta: ["M9 6l6 6-6 6"],
  opcoes: ["M5.5 11.2a.8.8 0 1 0 0 1.6a.8.8 0 1 0 0-1.6z", "M12 11.2a.8.8 0 1 0 0 1.6a.8.8 0 1 0 0-1.6z", "M18.5 11.2a.8.8 0 1 0 0 1.6a.8.8 0 1 0 0-1.6z"],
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
