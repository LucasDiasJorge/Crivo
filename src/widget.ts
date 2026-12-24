/**
 * A página de um widget do desktop (ui/widget.html).
 *
 * O tipo vem do Rust (`window.__WIDGET__`, widgets.rs). O widget mostra o
 * projeto aberto na janela principal (o "contexto") e se atualiza sozinho:
 * a cada evento (contexto, progresso, task que mudou, aparência) e a cada 30 s,
 * para o que muda por fora do Crivo (o código que você edita). Escondido, não
 * pergunta nada; ao aparecer, se atualiza. Os dados vêm de um comando só: `painel_do_projeto`.
 */

import { aoEventoCom, api } from "./api.js";
import { avisarErro } from "./componentes/avisos.js";
import { icone } from "./componentes/icones.js";
import { custo, dataCurta, h, porId, trocar } from "./dom.js";
import type { ContextoAtual, LinhaHistorico, ResumoPainel, TaskNoPainel, TipoWidget } from "./tipos.js";
import { ETAPAS } from "./tipos.js";
import { t, traduzir } from "./i18n.js";

const tipo = (window.__WIDGET__ ?? "progresso") as TipoWidget;
const TITULOS: Record<TipoWidget, string> = { progresso: t("Progresso"), etapas: t("Avançar etapa"), historico: t("Histórico geral") };

let contexto: ContextoAtual = { pasta: null, task_id: null };
let resumo: ResumoPainel | null = null;
let erro = "";
/** No widget de etapas: a task escolhida na lista (null = a aberta no Crivo). */
let escolhida: string | null = null;
/** No widget de etapas: o motivo para avançar sem passar no gate. */
let pedindoMotivo = false;
let naFrente = true;
let carregando = false;
let deNovo = false;
/** O que está na tela, para só redesenhar quando muda. */
let desenhado = "";
const INTERVALO_MS = 30_000;

async function carregar(): Promise<void> {
  if (carregando) {
    deNovo = true; // mudou algo durante a leitura: lê mais uma vez no fim
    return;
  }
  carregando = true;
  deNovo = false;
  try {
    contexto = await api.contextoAtual();
    resumo = contexto.pasta ? await api.painelDoProjeto(contexto.pasta) : null;
    erro = "";
  } catch (e) {
    erro = e instanceof Error ? e.message : String(e);
  } finally {
    carregando = false;
    // Nada mudou: não redesenha (nem apaga o que você está escrevendo).
    const lido = JSON.stringify([contexto, resumo, erro]);
    if (lido !== desenhado) {
      desenhado = lido;
      desenhar();
    }
  }
  if (deNovo) await carregar();
}

function desenhar(): void {
  trocar(porId("widget-topo"), topo());
  trocar(porId("widget"), erro ? h("p", { class: "vazio" }, erro) : !resumo ? h("p", { class: "vazio" }, t("Abra um projeto no Crivo.")) : conteudo(resumo));
}

function topo(): HTMLElement[] {
  const fixar = async () => {
    try {
      naFrente = !naFrente;
      await api.widgetFixar(tipo, naFrente);
      desenhar();
    } catch (e) {
      avisarErro(e);
    }
  };
  return [
    h("div", { class: "widget-titulo" }, h("span", { class: "ponto" }), h("strong", null, TITULOS[tipo]), resumo ? h("span", { class: "pequeno-texto" }, resumo.projeto) : null),
    h(
      "div",
      { class: "widget-botoes" },
      h("button", { title: naFrente ? t("Soltar (deixar de ficar na frente)") : t("Fixar na frente das outras janelas"), class: naFrente ? "ligado" : "", onclick: fixar }, icone("fixar", 14)),
      h("button", { title: t("Atualizar"), onclick: () => void carregar() }, icone("atualizar", 14)),
      h("button", { title: t("Fechar"), class: "fechar", onclick: () => void api.widgetAlternar(tipo).catch(avisarErro) }, icone("fechar", 14)),
    ),
  ];
}

function conteudo(r: ResumoPainel): HTMLElement {
  switch (tipo) {
    case "progresso":
      return widgetProgresso(r);
    case "etapas":
      return widgetEtapas(r);
    case "historico":
      return widgetHistorico(r);
  }
}

/** As seis bolinhas da task (feitas, atual, futuras). */
function miniEtapas(indice: number): HTMLElement {
  return h(
    "span",
    { class: "mini-etapas", title: ETAPAS[indice]?.nome ?? "" },
    ETAPAS.map((_, i) => h("span", { class: i < indice ? "feita" : i === indice ? "atual" : "" })),
  );
}

function linhaGate(item: TaskNoPainel): HTMLElement {
  return h(
    "span",
    { class: `pequeno-texto ${item.gate_passou ? "ok-texto" : ""}` },
    item.gate_passou ? t("gate liberado") : t("{pendentes} pendência{v} no gate", { pendentes: item.pendentes, v: item.pendentes === 1 ? "" : "s" }),
  );
}

const abrirNoCrivo = (item: TaskNoPainel) => () => void api.widgetAbrirTask(resumo?.pasta ?? "", item.id).catch(avisarErro);

function widgetProgresso(r: ResumoPainel): HTMLElement {
  return h(
    "div",
    { class: "widget-lista" },
    r.executando
      ? h("div", { class: "widget-rodando" }, h("span", { class: "giro" }), h("div", null, h("strong", null, traduzir(r.executando)), h("div", { class: "pequeno-texto", id: "ultima-linha" }, traduzir(r.ultima_linha))))
      : null,
    r.tasks.length
      ? r.tasks.map((item) =>
          h(
            "button",
            { class: `widget-task ${item.id === contexto.task_id ? "aberta" : ""}`, title: t("Abrir no Crivo"), onclick: abrirNoCrivo(item) },
            h("span", { class: "nome" }, item.titulo),
            miniEtapas(item.indice),
            h("span", { class: "pequeno-texto" }, `${traduzir(item.nome_etapa)} · `, linhaGate(item)),
          ),
        )
      : h("p", { class: "vazio" }, t("Nenhuma task em andamento.")),
    h("p", { class: "pequeno-texto widget-pe" }, t("{concluidas} concluída(s) · {length} em andamento", { concluidas: r.concluidas, length: r.tasks.length })),
  );
}

function widgetEtapas(r: ResumoPainel): HTMLElement {
  const id = escolhida ?? (r.tasks.some((item) => item.id === contexto.task_id) ? contexto.task_id : r.tasks[0]?.id ?? null);
  const item = r.tasks.find((x) => x.id === id);
  if (!item) return h("p", { class: "vazio" }, t("Nenhuma task em andamento."));

  const avancar = async (justificativa: string) => {
    try {
      await api.widgetAvancar(r.pasta, item.id, justificativa);
      pedindoMotivo = false;
      await carregar();
    } catch (e) {
      avisarErro(e);
    }
  };
  const motivo = h("textarea", { rows: 2, placeholder: t("Por que avançar mesmo assim? (vai para o histórico)") }) as HTMLTextAreaElement;

  return h(
    "div",
    { class: "widget-lista" },
    h(
      "select",
      { class: "widget-select", onchange: (e: Event) => ((escolhida = (e.target as HTMLSelectElement).value), (pedindoMotivo = false), desenhar()) },
      r.tasks.map((x) => h("option", { value: x.id, selected: x.id === item.id }, `${x.titulo}${x.id === contexto.task_id ? " (aberta)" : ""}`)),
    ),
    h("div", { class: "widget-etapa-atual" }, miniEtapas(item.indice), h("strong", null, traduzir(item.nome_etapa)), item.proxima ? h("span", { class: "pequeno-texto" }, `→ ${traduzir(item.proxima)}`) : null),
    linhaGate(item),
    pedindoMotivo ? motivo : null,
    h(
      "div",
      { class: "botoes" },
      item.proxima
        ? pedindoMotivo
          ? h("button", { class: "botao secundario pequeno", onclick: () => (motivo.value.trim() ? void avancar(motivo.value.trim()) : motivo.focus()) }, t("Avançar mesmo assim"))
          : h(
              "button",
              { class: `botao ${item.gate_passou ? "primario" : "secundario"} pequeno`, onclick: () => (item.gate_passou ? void avancar("") : ((pedindoMotivo = true), desenhar())) },
              item.gate_passou ? t("Avançar para {proxima} →", { proxima: traduzir(item.proxima ?? "") }) : t("Avançar para {proxima}…", { proxima: traduzir(item.proxima ?? "") }),
            )
        : null,
      h("button", { class: "botao fantasma pequeno", onclick: abrirNoCrivo(item) }, t("Abrir no Crivo")),
    ),
    h("p", { class: "pequeno-texto widget-pe" }, custo(item.custo_usd)),
  );
}

function widgetHistorico(r: ResumoPainel): HTMLElement {
  if (!r.historico.length) return h("p", { class: "vazio" }, t("Nada aconteceu ainda."));
  const linha = (l: LinhaHistorico) =>
    h(
      "li",
      { class: `historico-item tipo-${l.tipo === "erro" ? "ia" : l.tipo === "qa" || l.tipo === "revisao" ? "revisao_qa" : l.tipo}${l.tipo === "erro" ? " erro" : ""}` },
      h("span", { class: "hora mono" }, dataCurta(l.em)),
      h("span", { class: "marcador", "aria-hidden": "true" }),
      h("div", null, h("div", { class: "titulo-item" }, traduzir(l.texto)), h("div", { class: "pequeno-texto" }, l.task)),
    );
  return h("ul", { class: "historico-dia widget-historico" }, r.historico.map(linha));
}

/** Na mesma batida do relógio em todos os widgets: um lê, os outros aproveitam (painel.rs). */
function agendar(): void {
  window.setTimeout(() => {
    if (!document.hidden) void carregar();
    agendar();
  }, INTERVALO_MS - (Date.now() % INTERVALO_MS));
}

// --- Início ------------------------------------------------------------------

async function iniciar(): Promise<void> {
  try {
    naFrente = (await api.widgetsSituacao()).find((w) => w.tipo === tipo)?.sempre_na_frente ?? true;
  } catch {
    // Fora do app: fica o padrão.
  }
  await carregar();
  await aoEventoCom("contexto", () => void carregar());
  await aoEventoCom("outro-pc", () => location.reload());
  await aoEventoCom("remoto", () => void carregar());
  await aoEventoCom<Aparencia>("aparencia", (a) => {
    lembrarAparenciaNaSessao(a); // o recarregamento abaixo já nasce com ela
    // Outro idioma: recarrega (o dicionário é carregado na abertura da página).
    if ((a.idioma ?? "pt") !== (window.__IDIOMA__ ?? "pt")) location.reload();
    else aplicarAparenciaNaPagina(a);
  });
  // Cada linha de progresso só troca a última linha (sem ler tudo de novo).
  await aoEventoCom<{ linha: string }>("progresso", (p) => {
    if (tipo !== "progresso") return; // os outros não mostram o que está rodando
    const alvo = document.getElementById("ultima-linha");
    if (alvo) alvo.textContent = traduzir(p.linha);
    else void carregar();
  });
  document.addEventListener("visibilitychange", () => void (document.hidden || carregar()));
  agendar();
}

void iniciar();
