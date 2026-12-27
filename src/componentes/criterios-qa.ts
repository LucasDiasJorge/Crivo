/**
 * A tabela do QA: cada critério de aceite em uma linha, com o resultado, a evidência e
 * como rodar aquele teste. Ela existe antes de o QA rodar: as linhas saem da spec.
 *
 * As três marcas (✓ passou · ! com ressalva · ✕ não passou) mostram o que o QA achou e
 * aceitam a sua, por cima dele ou sem ele. Toda marca pede a prova, e "Desfazer" devolve
 * o que a linha dizia antes (fluxo/criterios.rs).
 *
 * Serve ao PC (etapas/qa.ts) e ao celular: quem chama diz o que cada ação faz. Estreita,
 * cada linha vira um bloco (a parte do CSS é `.tabela-qa`, em componentes.css).
 */

import { h } from "../dom.js";
import { t, traduzir } from "../i18n.js";
import type { AjusteCriterio, Marca, ProvaDaMarca, ResultadoCriterio, RodadaQa, VisaoTask } from "../tipos.js";
import { perguntarMais } from "./dialogo.js";
import { rejectsDoCriterio } from "./reject.js";

export interface AcoesCriterios {
  marcar: (criterioId: string, marca: Marca, prova: ProvaDaMarca) => unknown;
  ajustar: (criterioId: string, ajuste: AjusteCriterio) => unknown;
  /** Roda só o script deste critério. */
  rodar: (criterioId: string) => unknown;
  dica: (criterioId: string, salva: string) => HTMLElement;
  /** Só no PC, onde estão o terminal e os arquivos. */
  copiar?: (comando: string) => unknown;
  abrirScript?: (arquivo: string) => unknown;
}

type Situacao = "passou" | "ressalva" | "nao_passou" | "nao_testado" | "adiado";

const SITUACOES: Record<Situacao, { texto: string; classe: string; contagem: (n: number) => string }> = {
  passou: { texto: t("passou"), classe: "ok", contagem: (n) => (n === 1 ? t("1 passou") : t("{n} passaram", { n })) },
  ressalva: { texto: t("com ressalva"), classe: "aviso", contagem: (n) => t("{n} com ressalva", { n }) },
  nao_passou: { texto: t("não passou"), classe: "erro", contagem: (n) => (n === 1 ? t("1 não passou") : t("{n} não passaram", { n })) },
  nao_testado: { texto: t("não testado"), classe: "", contagem: (n) => (n === 1 ? t("1 não testado") : t("{n} não testados", { n })) },
  adiado: { texto: t("adiado (pendência)"), classe: "", contagem: (n) => (n === 1 ? t("1 adiado") : t("{n} adiados", { n })) },
};

const MARCAS: { marca: Exclude<Marca, "nenhuma">; situacao: Situacao; sinal: string; dica: string }[] = [
  { marca: "passou", situacao: "passou", sinal: "✓", dica: t("Passou") },
  { marca: "ressalva", situacao: "ressalva", sinal: "!", dica: t("Passou com ressalva") },
  { marca: "nao_passou", situacao: "nao_passou", sinal: "✕", dica: t("Não passou") },
];

/** O `como` de uma linha que você marcou como não passou (igual ao Rust). */
const CONFERIDO_A_MAO = "Conferido à mão";

/** Vale como aprovado? Igual ao Rust. */
export const passou = (r: ResultadoCriterio): boolean => (r.status === "passou" && r.ajuste === "nenhum") || r.ajuste === "conferido_a_mao";

/** Ainda precisa de correção? (Reprovado e sem ajuste seu.) Igual ao Rust. */
const precisaCorrecao = (r: ResultadoCriterio): boolean => r.status !== "passou" && r.ajuste === "nenhum";

function situacaoDe(r: ResultadoCriterio): Situacao {
  if (r.ajuste === "adiado") return "adiado";
  if (passou(r)) return r.ressalva ? "ressalva" : "passou";
  return r.status === "falhou" ? "nao_passou" : "nao_testado";
}

/** As linhas: na última rodada, todo critério da spec, testado ou não. */
export function linhasDoQa(v: VisaoTask, rodada: RodadaQa | undefined): ResultadoCriterio[] {
  const resultados = rodada?.resultados ?? [];
  if (rodada && rodada.rodada !== v.task.qa.length) return resultados;
  const vazia = (id: string, criterio: string): ResultadoCriterio => ({ id, criterio, status: "nao_testado", como: "", evidencia: "", observacao: "", script: "", orientacao: "", ajuste: "nenhum", nota_ajuste: "", como_rodar: "", ressalva: "" });
  const daSpec = v.criterios.map((c) => resultados.find((r) => r.id === c.id) ?? vazia(c.id, c.texto));
  return [...daSpec, ...resultados.filter((r) => !v.criterios.some((c) => c.id === r.id))];
}

/** O que segura o QA: os que pedem correção e os que ainda não entraram na rodada (você marcou só alguns). */
export function oQueFalta(v: VisaoTask, rodada: RodadaQa | undefined): { falhas: number; faltam: number } {
  if (!rodada) return { falhas: 0, faltam: 0 };
  return { falhas: rodada.resultados.filter(precisaCorrecao).length, faltam: v.criterios.filter((c) => !rodada.resultados.some((r) => r.id === c.id)).length };
}

/** O texto do botão que testa de novo só isso. */
export function rotuloRetestar({ falhas, faltam }: { falhas: number; faltam: number }): string {
  if (!falhas) return t("Testar o que falta ({faltam})", { faltam });
  return falhas + faltam === 1 ? t("Testar de novo só esse") : t("Testar de novo só esses {falhas}", { falhas: falhas + faltam });
}

/** "3 passaram · 1 com ressalva · 1 não testado", em selos. */
export function placar(linhas: ResultadoCriterio[]): HTMLElement {
  const quantos = (s: Situacao) => linhas.filter((r) => situacaoDe(r) === s).length;
  return h(
    "span",
    { class: "qa-placar" },
    (Object.keys(SITUACOES) as Situacao[]).filter(quantos).map((s) => h("span", { class: `selo ${SITUACOES[s].classe}` }, SITUACOES[s].contagem(quantos(s)))),
  );
}

/** `acoes: null` só mostra (rodada antiga, etapa que já passou, Concluída). */
export function tabelaCriterios(v: VisaoTask, rodada: RodadaQa | undefined, acoes: AcoesCriterios | null, ocupado: boolean): HTMLElement {
  const linhas = linhasDoQa(v, rodada);
  if (!linhas.length) return h("p", { class: "vazio" }, t("A spec não tem critérios de aceite."));
  const colunas = [t("Critério"), t("Resultado"), t("Evidência"), t("Como rodar")];
  const celula = (coluna: number, ...filhos: Parameters<typeof h>[2][]) => h("td", { "data-coluna": colunas[coluna] }, filhos);
  return h(
    "div",
    { class: "tabela-envoltorio qa-envoltorio" },
    h(
      "table",
      { class: "tabela tabela-qa" },
      h("thead", null, h("tr", null, colunas.map((c) => h("th", { scope: "col" }, c)))),
      h(
        "tbody",
        null,
        linhas.map((r) => {
          const testada = Boolean(rodada?.resultados.includes(r));
          const corrigir = acoes && testada && precisaCorrecao(r);
          return [
            h(
              "tr",
              { class: corrigir ? "com-ajuste" : "" },
              celula(0, h("strong", null, r.id), h("div", null, r.criterio), rodada ? rejectsDoCriterio(v.task, rodada, r) : null),
              celula(1, resultado(v, r, acoes, ocupado)),
              celula(2, evidencia(r)),
              celula(3, comoRodar(v, r, acoes, ocupado)),
            ),
            corrigir ? h("tr", { class: "ajuste" }, h("td", { colspan: "4" }, ajustes(r, acoes, ocupado))) : null,
          ];
        }),
      ),
    ),
  );
}

function resultado(v: VisaoTask, r: ResultadoCriterio, acoes: AcoesCriterios | null, ocupado: boolean): HTMLElement {
  const situacao = situacaoDe(r);
  const { texto, classe } = SITUACOES[situacao];
  const deQuem = r.ajuste === "conferido_a_mao" ? t("conferido à mão") : r.antes_da_marca ? t("marcado por você") : "";
  const quem = deQuem ? h("div", { class: "pequeno-texto" }, deQuem) : null;
  const desfazer = acoes && desfazerDe(r, acoes);
  const voltar = desfazer ? h("button", { class: "botao fantasma pequeno", disabled: ocupado, onclick: desfazer }, t("Desfazer")) : null;
  if (!acoes) return h("div", { class: "qa-resultado" }, h("span", { class: `selo ${classe}` }, texto), quem, voltar);

  const marcar = async (marca: Exclude<Marca, "nenhuma">) => {
    const p = await pedirProva(r, marca, v.gate.qa_velho);
    if (p) acoes.marcar(r.id, marca, p);
  };
  return h(
    "div",
    { class: "qa-resultado" },
    h(
      "div",
      { class: "qa-marcas", role: "group", "aria-label": t("Resultado de {id}", { id: r.id }) },
      MARCAS.map((m) =>
        h(
          "button",
          {
            type: "button",
            class: `${SITUACOES[m.situacao].classe} ${m.situacao === situacao ? "marcada" : ""}`,
            title: m.dica,
            "aria-label": `${r.id}: ${m.dica}`,
            "aria-pressed": String(m.situacao === situacao),
            // Já provado e sem nada seu por cima: não há o que marcar.
            disabled: ocupado || (m.marca === "passou" && situacao === "passou" && r.ajuste === "nenhum" && !v.gate.qa_velho),
            onclick: () => void marcar(m.marca),
          },
          m.sinal,
        ),
      ),
    ),
    h("div", { class: `qa-situacao ${classe}` }, texto),
    quem,
    voltar,
  );
}

/** O que "Desfazer" faz nesta linha. Um adiamento sai sozinho: a marca de baixo continua. */
function desfazerDe(r: ResultadoCriterio, acoes: AcoesCriterios): (() => unknown) | null {
  if (r.antes_da_marca && r.ajuste !== "adiado") return () => acoes.marcar(r.id, "nenhuma", SEM_PROVA);
  return r.ajuste === "nenhum" ? null : () => acoes.ajustar(r.id, "nenhum");
}

const SEM_PROVA: ProvaDaMarca = { evidencia: "", ressalva: "", como_rodar: null };

/** A prova que a marca pede. `null` = você cancelou. O que o QA já provou só se repete se o código mudou. */
async function pedirProva(r: ResultadoCriterio, marca: Exclude<Marca, "nenhuma">, velho: boolean): Promise<ProvaDaMarca | null> {
  const provado = (r.antes_da_marca ?? r).status === "passou" && !velho;
  if (marca === "passou" && provado) return SEM_PROVA;
  const base = { texto: r.criterio, confirmar: t("Marcar"), multilinha: true };
  const comoConferi = { campo: t("Como você conferiu"), valorInicial: r.ajuste === "conferido_a_mao" ? r.nota_ajuste : "" };
  const passos = { campo: t("Como rodar de novo, um passo por linha (opcional)"), valorInicial: r.como_rodar, opcional: true };
  if (marca === "ressalva") {
    const p = await perguntarMais({ ...base, titulo: t("{id} passou com ressalva", { id: r.id }), campo: t("Qual é a ressalva"), valorInicial: r.ressalva, outros: provado ? [] : [comoConferi, passos] });
    return p && { ressalva: p.texto, evidencia: p.outros[0] ?? "", como_rodar: p.outros[1] ?? null };
  }
  const p = await perguntarMais(
    marca === "passou"
      ? { ...base, ...comoConferi, titulo: t("{id} passou", { id: r.id }), outros: [passos] }
      : { ...base, titulo: t("{id} não passou", { id: r.id }), campo: t("O que aconteceu, e o que era esperado"), valorInicial: r.como === CONFERIDO_A_MAO ? r.evidencia : "", outros: [passos] },
  );
  return p && { ressalva: "", evidencia: p.texto, como_rodar: p.outros[0] };
}

const nada = () => h("span", { class: "vazio" }, "—");

function evidencia(r: ResultadoCriterio): HTMLElement {
  const partes = [
    r.ressalva ? h("div", { class: "qa-ressalva" }, h("strong", null, t("Ressalva:")), ` ${r.ressalva}`) : null,
    r.nota_ajuste ? h("div", null, t("Você: {nota_ajuste}", { nota_ajuste: r.nota_ajuste })) : null,
    r.evidencia ? h("div", { class: "mono evidencia" }, r.evidencia) : null,
    r.observacao ? h("div", { class: "pequeno-texto" }, traduzir(r.observacao)) : null,
  ].filter((p) => p !== null);
  return partes.length ? h("div", { class: "qa-celula" }, partes) : nada();
}

/** O que o teste faz e como repetir: o comando do script ou os passos para uma pessoa. */
function comoRodar(v: VisaoTask, r: ResultadoCriterio, acoes: AcoesCriterios | null, ocupado: boolean): HTMLElement {
  const comando = v.task.qa.at(-1)?.resultados.includes(r) ? v.comandos_qa[r.id] : undefined;
  const passos = r.como_rodar.split("\n").map((p) => p.replace(/^\s*(\d+[.)]|[-*])\s+/, "").trim()).filter(Boolean);
  const partes = [
    r.como && r.como !== CONFERIDO_A_MAO ? h("div", { class: "pequeno-texto" }, traduzir(r.como)) : null,
    passos.length > 1 ? h("ol", null, passos.map((p) => h("li", null, p))) : passos.length ? h("div", null, passos[0]) : null,
    r.script ? h("code", { class: "mono qa-comando", title: comando ? t("Na pasta {pasta}", { pasta: v.pasta_dos_testes }) : null }, comando ?? r.script) : null,
    comando && acoes
      ? h(
          "div",
          { class: "botoes" },
          h("button", { class: "botao secundario pequeno", disabled: ocupado, title: t("Roda este script duas vezes, sem IA e sem custo"), onclick: () => acoes.rodar(r.id) }, t("Rodar")),
          acoes.copiar ? h("button", { class: "botao fantasma pequeno", onclick: () => acoes.copiar?.(comando) }, t("Copiar")) : null,
          acoes.abrirScript ? h("button", { class: "botao fantasma pequeno", onclick: () => acoes.abrirScript?.(r.script) }, t("Abrir o script")) : null,
        )
      : null,
  ].filter((p) => p !== null);
  return partes.length ? h("div", { class: "qa-celula" }, partes) : nada();
}

/** Embaixo do que não passou: a sua dica para a correção, ou deixar para depois. */
function ajustes(r: ResultadoCriterio, acoes: AcoesCriterios, ocupado: boolean): HTMLElement {
  return h(
    "div",
    { class: "qa-ajuste" },
    acoes.dica(r.id, r.orientacao),
    h("button", { class: "botao fantasma pequeno", disabled: ocupado, title: t("Vira uma pendência: não trava o gate e segue na descrição do PR."), onclick: () => acoes.ajustar(r.id, "adiado") }, t("Adiar…")),
  );
}
