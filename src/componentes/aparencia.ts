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
import { t } from "../i18n.js";

/** A escolha atual. Começa pelo que o Rust injetou na página. */
let atual: Aparencia = window.__APARENCIA__ ?? APARENCIA_PADRAO;

const TEMAS: ReadonlyArray<{ id: TemaApp; nome: string; descricao: string; cores: [string, string, string, string]; sinais?: string[] }> = [
  // cores da miniatura: [fundo, lateral, cartão, destaque]
  { id: "quente", nome: t("Quente"), descricao: t("Marfim e argila, títulos com serifa."), cores: ["#faf9f5", "#f3f1ea", "#ffffff", "#d97757"] },
  { id: "preto_branco", nome: t("Preto e branco"), descricao: t("Sem cor nenhuma. Estados por forma."), cores: ["#ffffff", "#f5f5f5", "#ffffff", "#000000"] },
  { id: "minimo_plus", nome: t("Mínimo Plus"), descricao: t("Preto e branco, com verde, amarelo e vermelho só nos estados."), cores: ["#ffffff", "#f5f5f5", "#ffffff", "#000000"], sinais: ["#15803d", "#eab308", "#dc2626"] },
  { id: "vidro", nome: t("Vidro"), descricao: t("Janela translúcida do Windows 11."), cores: ["#dfe7ef", "#d3dde8", "rgba(255,255,255,0.75)", "#005fb8"] },
  { id: "grafite", nome: t("Grafite"), descricao: t("Cinzas frios e índigo. Títulos sem serifa."), cores: ["#f6f7f9", "#eef0f3", "#ffffff", "#4f5bd5"] },
  { id: "floresta", nome: t("Floresta"), descricao: t("Sálvia e verde, calmo."), cores: ["#f5f7f2", "#edf1e8", "#ffffff", "#3f7d57"] },
  { id: "aurora", nome: t("Aurora"), descricao: t("Violeta no claro, turquesa no escuro."), cores: ["#f4f6fb", "#eceff8", "#ffffff", "#6a4fd8"] },
];

const MODOS: ReadonlyArray<[ModoApp, string]> = [
  ["sistema", t("Sistema")],
  ["claro", t("Claro")],
  ["escuro", t("Escuro")],
];

/** Os idiomas, cada um escrito nele mesmo (assim qualquer um acha o seu). */
export const IDIOMAS: ReadonlyArray<[IdiomaApp, string]> = [
  ["pt", "Português"],
  ["en", "English"],
  ["es", "Español"],
  ["de", "Deutsch"],
];

const EFEITOS: ReadonlyArray<[EfeitoApp, string, string]> = [
  ["mica", t("Mica"), t("o papel de parede, desfocado")],
  ["acrilico", t("Acrílico"), t("mais transparente: mostra o que está atrás")],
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
  const trocouIdioma = parte.idioma !== undefined && parte.idioma !== (atual.idioma ?? "pt");
  atual = { ...atual, ...parte };
  aplicarAparenciaNaPagina(atual); // as cores, na hora
  redesenhar();
  try {
    await api.definirAparencia(atual); // grava e aplica o efeito da janela
    lembrarAparenciaNaSessao(atual); // vale também se a página recarregar
    // O idioma muda a tela inteira: recarrega (os widgets também, pelo evento "aparencia").
    if (trocouIdioma) location.reload();
  } catch (erro) {
    avisarErro(erro);
  }
}

/** O idioma em uso. */
export const idiomaEscolhido = (): IdiomaApp => atual.idioma ?? "pt";

/** Troca o idioma e recarrega a página (o guia usa, no primeiro passo). */
export const mudarIdioma = (idioma: IdiomaApp): Promise<void> => mudar({ idioma }, () => {});

/** Abre o diálogo. */
export function abrirAparencia(): void {
  const dialogo = porId<HTMLDialogElement>("dialogo");

  const desenhar = (): void => {
    const temas = TEMAS.map((item) =>
      h(
        "button",
        {
          type: "button",
          class: `tema-opcao ${atual.tema === item.id ? "escolhido" : ""}`,
          "aria-pressed": atual.tema === item.id ? "true" : "false",
          onclick: () => mudar({ tema: item.id }, desenhar),
        },
        miniatura(item.cores, item.sinais),
        h("strong", null, item.nome),
        h("span", { class: "pequeno-texto" }, item.descricao),
      ),
    );

    const modos = h(
      "div",
      { class: "segmentado", role: "group", "aria-label": t("Modo") },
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
            h("span", null, t("Efeito da janela (Windows 11)")),
            h(
              "div",
              { class: "segmentado", role: "group", "aria-label": t("Efeito") },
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
        h("h2", null, t("Aparência")),
        h("div", { class: "temas" }, temas),
        h("div", { class: "campo" }, h("span", null, t("Modo")), modos),
        h(
          "div",
          { class: "campo" },
          h("span", null, t("Idioma")),
          h(
            "div",
            { class: "segmentado", role: "group", "aria-label": t("Idioma") },
            IDIOMAS.map(([id, nome]) =>
              h("button", { type: "button", class: (atual.idioma ?? "pt") === id ? "escolhido" : "", onclick: () => mudar({ idioma: id }, desenhar) }, nome),
            ),
          ),
          h("span", { class: "pequeno-texto" }, t("Também é o idioma das respostas dos agentes.")),
        ),
        efeitos,
        h("div", { class: "botoes", style: "justify-content:flex-end" }, h("button", { type: "submit", class: "botao primario" }, t("Pronto"))),
      ),
    );
  };

  desenhar();
  dialogo.showModal();
}

/** Uma janelinha desenhada com as cores do tema: lateral, cartão, destaque e, se ele tiver, as dos estados. */
function miniatura([fundo, lateral, cartao, destaque]: [string, string, string, string], sinais: string[] = []): HTMLElement {
  return h(
    "span",
    { class: "miniatura", style: `background:${fundo}`, "aria-hidden": "true" },
    h("span", { class: "mini-lateral", style: `background:${lateral}` }),
    h(
      "span",
      { class: "mini-conteudo" },
      h("span", { class: "mini-cartao", style: `background:${cartao}` }, h("span", { class: "mini-botao", style: `background:${destaque}` }), sinais.map((cor) => h("span", { class: "mini-sinal", style: `background:${cor}` }))),
    ),
  );
}
