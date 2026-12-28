/**
 * O histórico completo de uma task: tudo o que aconteceu, numa linha do tempo só.
 *
 * Junta, em ordem de data:
 * - as mudanças de etapa e o que o app registrou (`task.historico`);
 * - cada execução de IA (ferramenta, modelo, custo, tokens, tempo, erro);
 * - as rodadas de revisão e de QA;
 * - as pendências (criadas e resolvidas) e as intervenções.
 *
 * Agrupa por dia, filtra por tipo e abre em tela cheia. Na Concluída ele começa
 * fechado, num cartão só: é onde estão também as execuções de IA, uma a uma.
 */

import { custoDaTask, duracao, h, tokens } from "../dom.js";
import type { Task } from "../tipos.js";
import { custoIncompleto } from "../nomes.js";
import { localDoIdioma, numero, t, traduzir } from "../i18n.js";

/** O nome de cada ação, para tabelas e histórico (o id vem do Rust, ex.: "corrigir_revisao"). */
const NOME_DA_ACAO: Record<string, string> = {
  perguntar: t("Perguntar"),
  especificar: t("Especificar"),
  planejar: t("Planejar"),
  atualizar: t("Atualizar pelo código"),
  implementar: t("Implementar"),
  corrigir_verificacao: t("Corrigir a verificação"),
  revisar: t("Revisar"),
  corrigir_revisao: t("Corrigir os achados"),
  qa: t("QA"),
  retestar_qa: t("Testar de novo"),
  corrigir_qa: t("Corrigir os critérios"),
  memoria: t("Memória"),
  scripts: t("Scripts da task"),
};

/** "corrigir_revisao" → "Corrigir os achados" (no idioma da tela). Ação nova sem nome: o id, com espaços. */
export function nomeDaAcao(acao: string): string {
  return NOME_DA_ACAO[acao] ?? acao.replace(/_/g, " ");
}

/** Os tipos de evento (também são os filtros). */
type Tipo = "etapa" | "ia" | "revisao_qa" | "pendencia";

interface Item {
  em: string;
  tipo: Tipo;
  titulo: string;
  detalhe?: string;
  /** Algo deu errado (execução que falhou). */
  erro?: boolean;
}

const FILTROS: [Tipo | "tudo", string][] = [
  ["tudo", t("Tudo")],
  ["etapa", t("Etapas")],
  ["ia", t("Execuções de IA")],
  ["revisao_qa", t("Revisão e QA")],
  ["pendencia", t("Pendências e intervenções")],
];

const NOME_FERRAMENTA: Record<string, string> = { claude_code: t("Claude Code"), copilot_cli: t("Copilot CLI"), copilot_vscode: t("Copilot VS Code") };

/** Tudo o que aconteceu na task, como itens com data. */
function eventosDaTask(item: Task): Item[] {
  const itens: Item[] = [];
  itens.push({ em: item.criada_em, tipo: "etapa", titulo: t("Task criada") });
  for (const e of item.historico) itens.push({ em: e.em, tipo: "etapa", titulo: traduzir(e.texto) });
  for (const e of item.execucoes) {
    itens.push({
      em: e.em,
      tipo: "ia",
      titulo: `${nomeDaAcao(e.acao)} · ${NOME_FERRAMENTA[e.ferramenta] ?? e.ferramenta}${e.modelo ? ` · ${e.modelo}` : ""}`,
      detalhe: [custoDaTask(e.custo_usd, custoIncompleto({ execucoes: [e] })), tokens(e.tokens_entrada + e.tokens_saida), duracao(e.duracao_ms), e.ok ? "" : t("falhou: {erro}", { erro: traduzir(e.erro) })].filter(Boolean).join(" · "),
      erro: !e.ok,
    });
  }
  for (const r of item.revisoes) {
    const bloqueiam = r.achados.filter((a) => a.severidade === "bloqueia").length;
    itens.push({
      em: r.em,
      tipo: "revisao_qa",
      titulo: t("Revisão, rodada {rodada}: nota {v}, {length} achado(s){v2}", { rodada: r.rodada, v: numero(r.nota, 1), length: r.achados.length, v2: bloqueiam ? t(" ({bloqueiam} bloqueia)", { bloqueiam }) : "" }),
      detalhe: r.resumo,
    });
  }
  for (const q of item.qa) {
    // A rodada que um reject abriu não é um teste: o reject já tem a linha dele.
    if (item.rejects.some((r) => r.rodada === q.rodada)) continue;
    const passaram = q.resultados.filter((r) => r.status === "passou").length;
    itens.push({ em: q.em, tipo: "revisao_qa", titulo: t("QA, rodada {rodada}: {passaram} de {length} critério(s) passaram", { rodada: q.rodada, passaram, length: q.resultados.length }) });
  }
  for (const p of item.pendencias) {
    itens.push({ em: p.criada_em, tipo: "pendencia", titulo: t("{id} criada{v}", { id: p.id, v: p.refere ? ` (${p.refere.replace(/^gate:/, "")})` : "" }), detalhe: p.texto });
    if (p.resolvida_em) itens.push({ em: p.resolvida_em, tipo: "pendencia", titulo: t("{id} resolvida", { id: p.id }), detalhe: p.resolucao });
  }
  for (const n of item.notas) {
    itens.push({ em: n.em, tipo: "pendencia", titulo: t("{id} · intervenção{v}", { id: n.id, v: n.ativa ? "" : " (tirada)" }), detalhe: n.texto });
  }
  return itens.sort((a, b) => a.em.localeCompare(b.em));
}

/** "2026-12-20T10:45:00-03:00" → "20/12/2026" (no formato do idioma). */
function dia(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso.slice(0, 10);
  return d.toLocaleDateString(localDoIdioma(), { day: "2-digit", month: "2-digit", year: "numeric" });
}

/** "2026-12-20T10:45:00-03:00" → "10:45" (no formato do idioma). */
function hora(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  return d.toLocaleTimeString(localDoIdioma(), { hour: "2-digit", minute: "2-digit" });
}

/** A lista agrupada por dia (desenhada de novo a cada filtro). */
function lista(itens: Item[], filtro: Tipo | "tudo", maisNovosPrimeiro: boolean): HTMLElement {
  const visiveis = itens.filter((i) => filtro === "tudo" || i.tipo === filtro);
  if (maisNovosPrimeiro) visiveis.reverse();
  if (!visiveis.length) return h("p", { class: "vazio" }, t("Nada deste tipo nesta task."));
  const blocos: HTMLElement[] = [];
  let diaAtual = "";
  let ul: HTMLElement | null = null;
  for (const i of visiveis) {
    const d = dia(i.em);
    if (d !== diaAtual || !ul) {
      diaAtual = d;
      ul = h("ul", { class: "historico-dia" });
      blocos.push(h("div", { class: "historico-bloco" }, h("span", { class: "rotulo" }, d), ul));
    }
    ul.append(
      h(
        "li",
        { class: `historico-item tipo-${i.tipo}${i.erro ? " erro" : ""}` },
        h("span", { class: "hora mono" }, hora(i.em)),
        h("span", { class: "marcador", "aria-hidden": "true" }),
        h("div", null, h("div", { class: "titulo-item" }, i.titulo), i.detalhe ? h("div", { class: "pequeno-texto" }, i.detalhe) : null),
      ),
    );
  }
  return h("div", { class: "historico-lista" }, blocos);
}

/** As tasks com o histórico aberto (a tela é redesenhada a cada mudança: isto lembra). */
const abertos = new Set<string>();

/** O histórico num cartão que começa fechado. A lista só é montada ao abrir. */
export function historicoRecolhido(item: Task): HTMLElement {
  const itens = eventosDaTask(item);
  const corpo = h("div");
  const cartao = h("details", { class: "cartao", open: abertos.has(item.id) }, h("summary", null, t("Histórico completo · {n} evento(s)", { n: itens.length })), corpo);
  const montar = () => {
    if (cartao.open && !corpo.childElementCount) corpo.append(historico(item, itens, false));
  };
  cartao.addEventListener("toggle", () => {
    if (cartao.open) abertos.add(item.id);
    else abertos.delete(item.id);
    montar();
  });
  montar();
  return cartao;
}

/** Os filtros, a ordem e a lista; fora da tela cheia, também o botão para ela. */
function historico(item: Task, itens: Item[], emTelaCheia: boolean): HTMLElement {
  let filtro: Tipo | "tudo" = "tudo";
  let maisNovosPrimeiro = true;
  const alvo = h("div");
  const chips = h("div", { class: "filtros" });

  const redesenhar = () => {
    chips.replaceChildren(
      ...FILTROS.map(([id, rotulo]) => {
        const n = id === "tudo" ? itens.length : itens.filter((i) => i.tipo === id).length;
        return h("button", { type: "button", class: `filtro${filtro === id ? " escolhido" : ""}`, onclick: () => ((filtro = id), redesenhar()) }, `${rotulo} (${n})`);
      }),
    );
    alvo.replaceChildren(lista(itens, filtro, maisNovosPrimeiro));
  };
  redesenhar();

  const ordem = h(
    "button",
    {
      type: "button",
      class: "botao fantasma pequeno",
      onclick: (e: Event) => {
        maisNovosPrimeiro = !maisNovosPrimeiro;
        (e.currentTarget as HTMLElement).textContent = maisNovosPrimeiro ? t("Mais novos primeiro") : t("Mais antigos primeiro");
        redesenhar();
      },
    },
    t("Mais novos primeiro"),
  );

  return h(
    "div",
    { class: "coluna" },
    h(
      "div",
      { class: "cartao-topo" },
      chips,
      h(
        "div",
        { class: "botoes" },
        ordem,
        emTelaCheia ? null : h("button", { type: "button", class: "botao secundario pequeno", onclick: () => abrirTelaCheia(item, itens) }, t("Tela cheia")),
      ),
    ),
    alvo,
  );
}

/** O mesmo histórico ocupando a janela inteira (Esc ou "Fechar" sai). */
function abrirTelaCheia(item: Task, itens: Item[]): void {
  const dialogo = h(
    "dialog",
    { class: "dialogo tela-cheia" },
    h("div", { class: "cartao-topo" }, h("h2", null, t("Histórico completo")), h("span", { class: "suave-texto" }, item.titulo), h("button", { type: "button", class: "botao secundario pequeno", onclick: () => dialogo.close() }, t("Fechar"))),
    historico(item, itens, true),
  ) as HTMLDialogElement;
  dialogo.addEventListener("close", () => dialogo.remove());
  document.body.append(dialogo);
  dialogo.showModal();
}
