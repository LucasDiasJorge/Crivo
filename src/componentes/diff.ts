/**
 * O painel da direita com o diff do que está aberto (a task ou o projeto), no
 * editor do VS Code (Monaco).
 *
 * - O Rust (diff.rs) diz quais arquivos mudaram e dá o texto antes e depois; o
 *   Monaco compara e pinta.
 * - O Monaco só carrega na primeira vez que o painel abre. Ele vem de
 *   `ui/vendor/monaco/` (copiado por scripts/monaco.mjs), nunca da internet.
 * - O painel é um elemento só, fora do redesenho das telas: a rolagem e o arquivo
 *   aberto não se perdem quando a task muda.
 */

import { api } from "../api.js";
import { h, porId, trocar } from "../dom.js";
import { aoMudar, estado } from "../estado.js";
import { t, traduzir } from "../i18n.js";
import type { ArquivoMudado, ListaDiff } from "../tipos.js";
import { avisarErro, mensagemDoErro } from "./avisos.js";
import { desenharModos, ligarPuxador, modos, mudarLargura, preferencias, puxador } from "./diff/ajustes.js";
import { contagem, linhaDoArquivo } from "./diff/arquivo.js";
import { carregarEditor, lugarDoEditor, mostrarNoEditor, mudarModo } from "./diff/monaco.js";
import { icone } from "./icones.js";

/** Abaixo disto o conteúdo vira uma coluna só (o mesmo efeito do @media do layout.css). */
const CONTEUDO_ESTREITO = 850;
/** Abaixo disto, só a etapa atual mostra o nome (como no celular). */
const CONTEUDO_APERTADO = 560;

let aberto = false;
let lista: ListaDiff | null = null;
let escolhido: ArquivoMudado | null = null;
/** Cresce a cada leitura: uma resposta que chega depois de outra mais nova é ignorada. */
let leitura = 0;

// --- As peças do painel --------------------------------------------------------

const resumo = h("span", { class: "pequeno-texto" });
const nomes = h("nav", { class: "diff-arquivos", "aria-label": t("Arquivos mudados") });
const recado = h("p", { class: "diff-recado", role: "status" });

/** O botão da barra de título. É um elemento só, reaproveitado a cada redesenho. */
export const botaoDiff = h("button", { class: "icone-botao botao-diff", title: t("Diff do código"), "aria-label": t("Diff do código"), "aria-controls": "diff", hidden: true, onclick: () => (aberto ? fecharDiff() : abrirDiff()) }, icone("diff"));

// --- Abrir e fechar ------------------------------------------------------------

/** Há um projeto para comparar? (O diff não passa pela rede: não vale para outro PC.) */
export const podeVerDiff = (): boolean => estado.projeto !== null && estado.outroPc === null;

/** Com um `arquivo`, já abre nele. */
export function abrirDiff(arquivo?: ArquivoMudado): void {
  if (!podeVerDiff()) return;
  if (arquivo) escolhido = arquivo;
  mostrar(true);
  void atualizar();
}

function fecharDiff(): void {
  mostrar(false);
}

function mostrar(abrir: boolean): void {
  aberto = abrir;
  porId("diff").hidden = !abrir;
  botaoDiff.classList.toggle("ativo", abrir);
  botaoDiff.setAttribute("aria-expanded", String(abrir));
}

/** Chamado uma vez, no main.ts. */
export function iniciarDiff(): void {
  trocar(
    porId("diff"),
    puxador,
    h(
      "header",
      { class: "diff-topo" },
      h("strong", null, t("Diff")),
      resumo,
      h(
        "div",
        { class: "diff-acoes" },
        modos,
        h("button", { class: "icone-botao", title: t("Atualizar"), "aria-label": t("Atualizar"), onclick: () => void atualizar() }, icone("atualizar", 16)),
        h("button", { class: "icone-botao", title: t("Fechar"), "aria-label": t("Fechar"), onclick: fecharDiff }, icone("fechar", 16)),
      ),
    ),
    nomes,
    recado,
    lugarDoEditor,
  );
  desenharModos((ladoALado) => mudarModo(ladoALado).catch(avisarErro));
  mudarLargura(preferencias.largura || Math.round(window.innerWidth * 0.5));
  ligarPuxador();

  // Outra task ou projeto, uma ação que terminou, a volta para a janela: lê de novo.
  let antes: unknown[] = [];
  aoMudar(() => {
    botaoDiff.hidden = !podeVerDiff();
    if (aberto && !podeVerDiff()) fecharDiff();
    const agora = [estado.projeto?.pasta, taskAberta(), estado.visao, estado.executando];
    const mudou = agora.some((valor, i) => valor !== antes[i]);
    antes = agora;
    if (aberto && mudou && !estado.executando) void atualizar();
  });
  window.addEventListener("focus", () => {
    if (aberto) void atualizar();
  });

  const conteudo = porId("conteudo");
  new ResizeObserver(() => {
    conteudo.classList.toggle("estreito", aberto && conteudo.clientWidth < CONTEUDO_ESTREITO);
    conteudo.classList.toggle("apertado", aberto && conteudo.clientWidth < CONTEUDO_APERTADO);
  }).observe(conteudo);
}

const taskAberta = (): string | null => (estado.tela === "task" ? (estado.visao?.task.id ?? null) : null);

// --- A lista de arquivos -------------------------------------------------------

const mesmo = (a: ArquivoMudado, b: ArquivoMudado): boolean => a.projeto === b.projeto && a.caminho === b.caminho;

async function atualizar(): Promise<void> {
  const pasta = estado.projeto?.pasta;
  if (!pasta) return;
  const task = taskAberta();
  const esta = ++leitura;
  if (!lista) dizer(t("Lendo as mudanças…"));
  try {
    const nova = await api.listarDiff(pasta, task);
    if (esta !== leitura) return;
    lista = nova;
  } catch (erro) {
    if (esta !== leitura) return;
    lista = null;
    escolhido = null;
    desenharLista();
    dizer(mensagemDoErro(erro));
    return;
  }
  // Fica no mesmo arquivo, se ele ainda estiver no diff.
  const anterior = escolhido;
  escolhido = (anterior && lista.arquivos.find((a) => mesmo(a, anterior))) ?? lista.arquivos[0] ?? null;
  desenharLista();
  if (escolhido) await abrirArquivo(escolhido);
  else dizer(t("Nada mudou desde que a branch saiu da principal."));
}

function desenharLista(): void {
  const arquivos = lista?.arquivos ?? [];
  const soma = (campo: "mais" | "menos") => arquivos.reduce((total, a) => total + a[campo], 0);
  trocar(resumo, arquivos.length ? [t("{n} arquivo(s)", { n: arquivos.length }), " ", contagem(soma("mais"), soma("menos"))] : null);

  const varios = new Set(arquivos.map((a) => a.projeto)).size > 1;
  let projeto = "";
  const rolagem = nomes.scrollTop;
  nomes.hidden = arquivos.length === 0;
  trocar(
    nomes,
    arquivos.map((a) => {
      const titulo = varios && a.projeto !== projeto ? h("div", { class: "lateral-titulo" }, a.projeto_nome) : null;
      projeto = a.projeto;
      return [titulo, linhaDoArquivo(a, { class: escolhido && mesmo(a, escolhido) ? "ativo" : "", onclick: () => escolher(a) })];
    }),
    lista?.omitidos ? h("p", { class: "pequeno-texto" }, t("E mais {n} arquivo(s), que não cabem aqui.", { n: lista.omitidos })) : null,
  );
  nomes.scrollTop = rolagem;
}

function escolher(arquivo: ArquivoMudado): void {
  escolhido = arquivo;
  desenharLista();
  void abrirArquivo(arquivo);
}

/** Um recado no lugar do editor. */
function dizer(texto: string): void {
  recado.textContent = texto;
  recado.hidden = false;
  lugarDoEditor.hidden = true;
}

async function abrirArquivo(arquivo: ArquivoMudado): Promise<void> {
  const pasta = estado.projeto?.pasta;
  if (!pasta) return;
  const esta = ++leitura;
  try {
    const [conteudo, editor] = await Promise.all([api.lerDiff(pasta, taskAberta(), arquivo.projeto, arquivo.caminho), carregarEditor()]);
    if (esta !== leitura) return;
    if (conteudo.aviso) {
      dizer(traduzir(conteudo.aviso));
      return;
    }
    recado.hidden = true;
    lugarDoEditor.hidden = false;
    mostrarNoEditor(editor, arquivo, conteudo.antes, conteudo.depois);
  } catch (erro) {
    if (esta === leitura) dizer(mensagemDoErro(erro));
  }
}
