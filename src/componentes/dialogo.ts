/**
 * Diálogos modais com o elemento nativo <dialog> (sem biblioteca).
 *
 * Cada função devolve uma Promise que resolve quando o dev responde. Assim o
 * código que pergunta fica linear:
 *
 *   const titulo = await perguntar({ titulo: "Nova task", campo: "Título" });
 *   if (titulo === null) return; // cancelou
 */

import { type Filho, h, porId, trocar } from "../dom.js";
import { t } from "../i18n.js";
import { tentar } from "./avisos.js";
import { caixa, campo, seletor } from "./campos.js";

interface OpcoesPergunta {
  titulo: string;
  texto?: string;
  /** Rótulo do campo de texto. Sem ele, o diálogo é só de confirmação. */
  campo?: string;
  valorInicial?: string;
  multilinha?: boolean;
  confirmar?: string;
  /** Campo pode ficar vazio? */
  opcional?: boolean;
}

/** Para `perguntarMais`: uma escolha entre opções e caixas de marcar. */
interface OpcoesMais extends OpcoesPergunta {
  escolha?: { rotulo: string; opcoes: { valor: string; texto: string }[]; inicial?: string };
  /** Uma escolha entre muitas opções: um <select>, com a primeira já escolhida. */
  lista?: { rotulo: string; opcoes: { valor: string; texto: string }[] };
  marcar?: { texto: string; inicial?: boolean }[];
  /** Um título acima das caixas de marcar. */
  rotuloMarcar?: string;
  /** Outros textos, embaixo do primeiro. */
  outros?: { campo: string; valorInicial?: string; opcional?: boolean }[];
}

export interface RespostaMais {
  texto: string;
  escolha: string;
  lista: string;
  marcados: boolean[];
  outros: string[];
}

/** Pergunta um texto. Resolve com o texto, ou `null` se cancelar. */
export async function perguntar(opcoes: OpcoesPergunta): Promise<string | null> {
  return (await perguntarMais(opcoes))?.texto ?? null;
}

/** Como `perguntar`, mas também com uma escolha (ex.: tipo) e caixas de marcar. */
export function perguntarMais(o: OpcoesMais): Promise<RespostaMais | null> {
  const inicial = o.valorInicial ?? "";
  const entrada = !o.campo ? null : o.multilinha ? h("textarea", { rows: o.outros ? 4 : 8, class: "mono", value: inicial }) : h("input", { type: "text", value: inicial });
  const outros = (o.outros ?? []).map((um) => ({ ...um, entrada: h("textarea", { rows: 3, value: um.valorInicial ?? "" }) }));
  let escolha = o.escolha?.inicial ?? o.escolha?.opcoes[0]?.valor ?? "";
  let lista = o.lista?.opcoes[0]?.valor ?? "";
  const marcados = (o.marcar ?? []).map((m) => m.inicial ?? false);
  let resposta: RespostaMais | null = null; // fechar sem enviar (Esc, Cancelar) é não responder
  const aoEnviar = () => {
    const vazio = [{ entrada, opcional: o.opcional }, ...outros].find((c) => c.entrada && !c.opcional && !c.entrada.value.trim());
    vazio?.entrada?.focus();
    if (!vazio) resposta = { texto: entrada ? entrada.value.trim() : "ok", escolha, lista, marcados, outros: outros.map((c) => c.entrada.value.trim()) };
    return !vazio;
  };
  const dialogo = abrirFormulario({
    titulo: o.titulo,
    texto: o.texto,
    corpo: [
      entrada ? campo(o.campo ?? "", entrada) : null,
      outros.map((c) => campo(c.campo, c.entrada)),
      o.lista ? campo(o.lista.rotulo, seletor(o.lista.opcoes.map((x) => [x.valor, x.texto] as const), lista, (valor) => (lista = valor))) : null,
      o.escolha ? h("div", { class: "campo" }, h("span", null, o.escolha.rotulo), segmentado(o.escolha.opcoes, escolha, (valor) => (escolha = valor))) : null,
      o.rotuloMarcar && o.marcar?.length ? h("span", { class: "rotulo" }, o.rotuloMarcar) : null,
      o.marcar?.map((m, i) => caixa(m.texto, marcados[i], (sim) => (marcados[i] = sim))),
    ],
    enviar: o.confirmar ?? t("Confirmar"),
    aoEnviar,
  });
  (entrada ?? dialogo.querySelector<HTMLElement>("[type=submit]"))?.focus();
  // Já aberto de novo? O aviso é do fechamento do diálogo anterior.
  return new Promise((resolver) => (dialogo.onclose = () => dialogo.open || resolver(resposta)));
}

interface Formulario {
  titulo: string;
  texto?: string;
  corpo: Filho;
  /** O botão que envia. */
  enviar: string;
  /** Terminou bem: o diálogo fecha. Com `false` ou um erro, continua aberto, com o que você escreveu. */
  aoEnviar: () => unknown;
  /** Outro jeito de enviar, com um botão ao lado. */
  outro?: { rotulo: string; aoEnviar: () => unknown };
}

/** O diálogo de preencher algo: título, campos e, embaixo, Cancelar e o botão que envia. */
export function abrirFormulario(f: Formulario): HTMLDialogElement {
  const dialogo = porId<HTMLDialogElement>("dialogo");
  let enviando = false; // dois cliques não enviam duas vezes
  const enviar = async (acao: () => unknown) => {
    if (enviando) return;
    enviando = true;
    const certo = await tentar(async () => (await acao()) !== false);
    enviando = false;
    if (certo) dialogo.close();
  };
  const { outro } = f;
  trocar(
    dialogo,
    h(
      "form",
      { method: "dialog", onsubmit: (e: Event) => (e.preventDefault(), void enviar(f.aoEnviar)) },
      h("h2", null, f.titulo),
      f.texto ? h("p", { class: "suave-texto" }, f.texto) : null,
      f.corpo,
      h(
        "div",
        { class: "botoes", style: "justify-content:flex-end" },
        h("button", { type: "button", class: `botao ${outro ? "fantasma" : "secundario"}`, onclick: () => dialogo.close() }, t("Cancelar")),
        outro ? h("button", { type: "button", class: "botao secundario", onclick: () => enviar(outro.aoEnviar) }, outro.rotulo) : null,
        h("button", { type: "submit", class: "botao primario" }, f.enviar),
      ),
    ),
  );
  // Vindo de outro diálogo ("Abrir workspace"), ele já está aberto: só o conteúdo muda.
  if (!dialogo.open) dialogo.showModal();
  return dialogo;
}

/** Botões lado a lado, um deles escolhido. */
function segmentado(opcoes: { valor: string; texto: string }[], inicial: string, aoMudar: (valor: string) => void): HTMLElement {
  const botoes = opcoes.map((o) => {
    const botao = h("button", { type: "button", class: o.valor === inicial ? "escolhido" : "" }, o.texto);
    botao.onclick = () => {
      botoes.forEach((b) => b.classList.toggle("escolhido", b === botao));
      aoMudar(o.valor);
    };
    return botao;
  });
  return h("div", { class: "segmentado" }, botoes);
}

/** Pede um "sim". Resolve `true` se confirmar. */
export async function confirmar(titulo: string, texto: string, rotulo = t("Confirmar")): Promise<boolean> {
  return (await perguntar({ titulo, texto, confirmar: rotulo })) !== null;
}
