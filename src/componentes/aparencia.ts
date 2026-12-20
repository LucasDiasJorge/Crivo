/**
 * O diálogo de Aparência: escolher o tema, o modo (claro/escuro) e, no Vidro,
 * o efeito da janela. Cada clique já aplica (prévia ao vivo) e salva.
 *
 * As cores mudam na hora pelo CSS (`aplicarAparenciaNaPagina`, de
 * tema-inicial.ts); o efeito da janela e a barra de título mudam pelo Rust
 * (`api.definirAparencia` → `aparencia::aplicar`).
 */

import { api } from "../api.js";
import { h, porId, trocar } from "../dom.js";
import { avisarErro } from "./avisos.js";

/** A escolha atual. Começa pelo que o Rust injetou na página. */
let atual: Aparencia = window.__APARENCIA__ ?? APARENCIA_PADRAO;

const TEMAS: ReadonlyArray<{ id: TemaApp; nome: string; descricao: string; cores: [string, string, string, string] }> = [
  // cores da miniatura: [fundo, lateral, cartão, destaque]
  { id: "quente", nome: "Quente", descricao: "Marfim e argila, títulos com serifa.", cores: ["#faf9f5", "#f3f1ea", "#ffffff", "#d97757"] },
  { id: "preto_branco", nome: "Preto e branco", descricao: "Sem cor nenhuma. Estados por forma.", cores: ["#ffffff", "#f5f5f5", "#ffffff", "#000000"] },
  { id: "vidro", nome: "Vidro", descricao: "Janela translúcida do Windows 11.", cores: ["#dfe7ef", "#d3dde8", "rgba(255,255,255,0.75)", "#005fb8"] },
];

const MODOS: ReadonlyArray<[ModoApp, string]> = [
  ["sistema", "Sistema"],
  ["claro", "Claro"],
  ["escuro", "Escuro"],
];

const EFEITOS: ReadonlyArray<[EfeitoApp, string, string]> = [
  ["mica", "Mica", "o papel de parede, desfocado"],
  ["acrilico", "Acrílico", "mais transparente: mostra o que está atrás"],
];

/**
 * Chamado uma vez no início (main.ts): confere a escolha salva e acompanha a
 * troca de claro/escuro do sistema, para o modo "Sistema" mudar junto.
 */
export async function iniciarAparencia(): Promise<void> {
  window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
    if (atual.modo === "sistema") aplicarAparenciaNaPagina(atual);
  });
  // No app, o Rust já injetou a escolha; isto só cobre o caso de ela ter mudado.
  try {
    atual = await api.lerAparencia();
    aplicarAparenciaNaPagina(atual);
  } catch {
    // Fora do app (navegador comum) não há Rust: fica o padrão.
  }
}

/** Troca uma parte da escolha, aplica e salva. */
async function mudar(parte: Partial<Aparencia>, redesenhar: () => void): Promise<void> {
  atual = { ...atual, ...parte };
  aplicarAparenciaNaPagina(atual); // as cores, na hora
  redesenhar();
  try {
    await api.definirAparencia(atual); // grava e aplica o efeito da janela
  } catch (erro) {
    avisarErro(erro);
  }
}

/** Abre o diálogo. */
export function abrirAparencia(): void {
  const dialogo = porId<HTMLDialogElement>("dialogo");

  const desenhar = (): void => {
    const temas = TEMAS.map((t) =>
      h(
        "button",
        {
          type: "button",
          class: `tema-opcao ${atual.tema === t.id ? "escolhido" : ""}`,
          "aria-pressed": atual.tema === t.id ? "true" : "false",
          onclick: () => mudar({ tema: t.id }, desenhar),
        },
        miniatura(t.cores),
        h("strong", null, t.nome),
        h("span", { class: "pequeno-texto" }, t.descricao),
      ),
    );

    const modos = h(
      "div",
      { class: "segmentado", role: "group", "aria-label": "Modo" },
      MODOS.map(([id, rotulo]) =>
        h(
          "button",
          { type: "button", class: atual.modo === id ? "escolhido" : "", onclick: () => mudar({ modo: id }, desenhar) },
          rotulo,
        ),
      ),
    );

    const efeitos =
      atual.tema === "vidro"
        ? h(
            "div",
            { class: "campo" },
            h("span", null, "Efeito da janela (Windows 11)"),
            h(
              "div",
              { class: "segmentado", role: "group", "aria-label": "Efeito" },
              EFEITOS.map(([id, rotulo, dica]) =>
                h(
                  "button",
                  { type: "button", title: dica, class: atual.efeito === id ? "escolhido" : "", onclick: () => mudar({ efeito: id }, desenhar) },
                  rotulo,
                ),
              ),
            ),
            h("span", { class: "pequeno-texto" }, EFEITOS.find(([id]) => id === atual.efeito)?.[2] ?? ""),
          )
        : null;

    trocar(
      dialogo,
      h(
        "form",
        { method: "dialog" },
        h("h2", null, "Aparência"),
        h("div", { class: "temas" }, temas),
        h("div", { class: "campo" }, h("span", null, "Modo"), modos),
        efeitos,
        h("div", { class: "botoes", style: "justify-content:flex-end" }, h("button", { type: "submit", class: "botao primario" }, "Pronto")),
      ),
    );
  };

  desenhar();
  dialogo.showModal();
}

/** Uma janelinha desenhada com as cores do tema: lateral, cartão e destaque. */
function miniatura([fundo, lateral, cartao, destaque]: [string, string, string, string]): HTMLElement {
  return h(
    "span",
    { class: "miniatura", style: `background:${fundo}`, "aria-hidden": "true" },
    h("span", { class: "mini-lateral", style: `background:${lateral}` }),
    h(
      "span",
      { class: "mini-conteudo" },
      h("span", { class: "mini-cartao", style: `background:${cartao}` }, h("span", { class: "mini-botao", style: `background:${destaque}` })),
    ),
  );
}
