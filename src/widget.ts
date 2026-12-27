/**
 * A página do widget do desktop (ui/widget.html): a task aberta no Crivo, a etapa
 * e o gate dela, com o botão de avançar. Enquanto um agente trabalha, o que ele está
 * pensando, ao vivo.
 *
 * Segue a janela principal (o "contexto") e se atualiza sozinho: a cada evento
 * (contexto, progresso, task que mudou, aparência) e a cada 30 s, para o que muda
 * por fora do Crivo (o código que você edita). Escondido, não pergunta nada; ao
 * aparecer, se atualiza. Os dados vêm de um comando só: `painel_do_projeto`.
 */

import { aoEventoCom, api } from "./api.js";
import { avisarErro } from "./componentes/avisos.js";
import { icone } from "./componentes/icones.js";
import { pensamentoDa } from "./componentes/pensamento.js";
import { custoDaTask, dicaDoCusto, h, porId, trocar } from "./dom.js";
import { inline } from "./markdown.js";
import type { ContextoAtual, ResumoPainel, TaskNoPainel } from "./tipos.js";
import { etapasDa } from "./tipos.js";
import { t, traduzir } from "./i18n.js";

let contexto: ContextoAtual = { pasta: null, task_id: null };
let resumo: ResumoPainel | null = null;
let erro = "";
/** A task escolhida aqui (null = a aberta no Crivo). Abrir outra lá volta a segui-la. */
let escolhida: string | null = null;
/** Pedindo o motivo para avançar sem passar no gate. */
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
    const novo = await api.contextoAtual();
    if (novo.pasta !== contexto.pasta || (novo.task_id && novo.task_id !== contexto.task_id)) [escolhida, pedindoMotivo] = [null, false];
    contexto = novo;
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
      await api.widgetFixar(!naFrente);
      naFrente = !naFrente;
      desenhar();
    } catch (e) {
      avisarErro(e);
    }
  };
  return [
    h("div", { class: "widget-titulo" }, h("span", { class: "ponto" }), h("strong", null, resumo?.projeto ?? "Crivo")),
    h(
      "div",
      { class: "widget-botoes" },
      h("button", { title: naFrente ? t("Soltar (deixar de ficar na frente)") : t("Fixar na frente das outras janelas"), class: naFrente ? "ligado" : "", onclick: fixar }, icone("fixar", 14)),
      h("button", { title: t("Fechar"), class: "fechar", onclick: () => void api.widgetAlternar().catch(avisarErro) }, icone("fechar", 14)),
    ),
  ];
}

/** A task: a escolhida aqui, a aberta no Crivo ou a mais recente. No meio, o que está rodando. */
function conteudo(r: ResumoPainel): HTMLElement {
  const item = [escolhida, contexto.task_id].map((id) => r.tasks.find((x) => x.id === id)).find(Boolean) ?? r.tasks[0];
  return h("div", { class: "widget-lista" }, item ? qualTask(r, item) : h("p", { class: "vazio" }, t("Nenhuma task em andamento.")), rodando(r), item ? avanco(r, item) : null);
}

/** O que está rodando agora: a última coisa que o agente fez e o que ele pensa (o mais novo em cima). */
function rodando(r: ResumoPainel): HTMLElement | null {
  if (!r.executando) return null;
  return h(
    "div",
    { class: "widget-rodando" },
    h("div", { class: "widget-quem" }, h("span", { class: "giro" }), h("strong", null, traduzir(r.executando))),
    h("div", { class: "pequeno-texto mono widget-linha", id: "ultima-linha" }, pensamentoDa(r.ultima_linha) === null ? traduzir(r.ultima_linha) : ""),
    h("div", { class: "widget-pensamentos", id: "pensamentos", "aria-live": "polite", "aria-label": t("O que o agente está pensando") }, pensamentos(r)),
  );
}

const pensamentos = (r: ResumoPainel) => (r.pensamentos ?? []).map((texto) => h("p", null, inline(texto)));

/** Quantos ficam na tela (o mesmo que o Rust guarda: remoto.rs › PENSAMENTOS). */
const MAXIMO_DE_PENSAMENTOS = 5;

/** Uma linha de progresso: troca só o pedaço dela, sem ler tudo de novo. */
function aoProgresso(linha: string): void {
  const alvo = document.getElementById("ultima-linha");
  if (!alvo || !resumo) return void carregar();
  const pensamento = pensamentoDa(linha);
  if (pensamento === null) {
    alvo.textContent = traduzir(linha);
    return;
  }
  resumo.pensamentos = [pensamento, ...(resumo.pensamentos ?? [])].slice(0, MAXIMO_DE_PENSAMENTOS);
  trocar(porId("pensamentos"), pensamentos(resumo));
}

/** O nome da task (ou a escolha, se há mais de uma), a etapa e o gate. */
function qualTask(r: ResumoPainel, item: TaskNoPainel): HTMLElement[] {
  const escolher = (e: Event) => {
    [escolhida, pedindoMotivo] = [(e.target as HTMLSelectElement).value, false];
    desenhar();
  };
  return [
    r.tasks.length > 1
      ? h("select", { class: "widget-task", "aria-label": t("Task"), onchange: escolher }, r.tasks.map((x) => h("option", { value: x.id, selected: x.id === item.id }, x.titulo)))
      : h("strong", { class: "widget-task", title: item.titulo }, item.titulo),
    h("div", { class: "widget-etapa-atual" }, miniEtapas(item), h("span", null, traduzir(item.nome_etapa)), linhaGate(item), h("span", { class: "pequeno-texto widget-custo", title: dicaDoCusto(item.custo_incompleto) }, custoDaTask(item.custo_usd, item.custo_incompleto))),
  ];
}

/** As bolinhas das etapas (feitas, atual, futuras). */
function miniEtapas(item: TaskNoPainel): HTMLElement {
  const etapas = etapasDa(item);
  const indice = etapas.findIndex((e) => e.id === item.etapa);
  return h(
    "span",
    { class: "mini-etapas", title: etapas[indice]?.nome ?? "" },
    etapas.map((_, i) => h("span", { class: i < indice ? "feita" : i === indice ? "atual" : "" })),
  );
}

function linhaGate(item: TaskNoPainel): HTMLElement {
  return h(
    "span",
    { class: `pequeno-texto ${item.gate_passou ? "ok-texto" : ""}` },
    item.gate_passou ? t("gate liberado") : t("{pendentes} pendência{v} no gate", { pendentes: item.pendentes, v: item.pendentes === 1 ? "" : "s" }),
  );
}

/** Avançar (com o motivo, se o gate não passou) e abrir a task no Crivo. */
function avanco(r: ResumoPainel, item: TaskNoPainel): HTMLElement {
  const avancar = async (justificativa: string) => {
    try {
      await api.widgetAvancar(r.pasta, item.id, justificativa);
      pedindoMotivo = false;
      desenhado = ""; // some com o campo do motivo, mesmo se a leitura vier igual
      await carregar();
    } catch (e) {
      avisarErro(e);
    }
  };
  const motivo = h("textarea", { rows: 2, placeholder: t("Por que avançar mesmo assim? (vai para o histórico)") });
  const proxima = traduzir(item.proxima ?? "");
  const pedir = () => {
    pedindoMotivo = true;
    desenhar();
    document.querySelector("textarea")?.focus();
  };
  return h(
    "div",
    { class: "widget-lista" },
    pedindoMotivo ? motivo : null,
    h(
      "div",
      { class: "botoes" },
      !item.proxima
        ? null
        : pedindoMotivo
          ? h("button", { class: "botao secundario pequeno", onclick: () => (motivo.value.trim() ? void avancar(motivo.value.trim()) : motivo.focus()) }, t("Avançar mesmo assim"))
          : item.gate_passou
            ? h("button", { class: "botao primario pequeno", onclick: () => void avancar("") }, t("Avançar para {proxima} →", { proxima }))
            : h("button", { class: "botao secundario pequeno", onclick: pedir }, t("Avançar para {proxima}…", { proxima })),
      h("button", { class: "botao fantasma pequeno", onclick: () => void api.widgetAbrirTask(r.pasta, item.id).catch(avisarErro) }, t("Abrir no Crivo")),
    ),
  );
}

/** Na mesma batida do relógio que o celular: um lê, o outro aproveita (painel.rs). */
function agendar(): void {
  window.setTimeout(() => {
    if (!document.hidden) void carregar();
    agendar();
  }, INTERVALO_MS - (Date.now() % INTERVALO_MS));
}

// --- Início ------------------------------------------------------------------

async function iniciar(): Promise<void> {
  try {
    naFrente = (await api.widgetSituacao()).sempre_na_frente;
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
  await aoEventoCom<{ linha: string }>("progresso", (p) => aoProgresso(p.linha));
  document.addEventListener("visibilitychange", () => void (document.hidden || carregar()));
  agendar();
}

void iniciar();
