/**
 * As branches principais: o traço no meio da barra de título, com a cor do pior
 * repositório, e o painel que ele abre, para atualizar um ou todos.
 *
 * Os repositórios são a pasta aberta e os que estão dentro dela ou, num workspace,
 * os de cada projeto. As regras (nunca envia, desfaz o merge com conflito, não toca
 * em mudanças sem commit) estão no Rust: sincronizar.rs.
 *
 * O traço é discreto de propósito: em repouso, só a cor e quantos precisam de você.
 * O texto aparece com o mouse em cima ou com o foco do teclado.
 *
 * É um elemento só, que a barra de título reaproveita: quando a resposta chega,
 * só ele muda. Redesenhar a tela apagaria o que está digitado e ainda não foi salvo.
 */

import { atualizarComAPrincipal } from "../acoes.js";
import { api } from "../api.js";
import { h, porId, trocar } from "../dom.js";
import { aoMudar, estado } from "../estado.js";
import { t, traduzir } from "../i18n.js";
import type { CorDoRepositorio, ProjetoAtualizado, SituacaoAtualizacao, SituacaoDoRepositorio } from "../tipos.js";

/** De quanto em quanto tempo perguntar ao remoto com o app aberto. */
const INTERVALO = 10 * 60 * 1000;
/** Ao voltar para o app, relê o que há no disco (um commit seu no editor), sem ir ao remoto. */
const RELER = 30 * 1000;

export const tracoPrincipais = h("button", { class: "traco-principais", hidden: true, onclick: () => abrirPrincipais() });

/** De que pasta é o que está na tela. */
let pasta = "";
let repositorios: SituacaoDoRepositorio[] = [];
let conferindo = false;
let ultima = 0;
/** O que a última atualização fez em cada pasta (até fechar o painel). */
const resultados = new Map<string, ProjetoAtualizado>();

export function iniciarPrincipais(): void {
  aoMudar(() => {
    const atual = estado.projeto?.pasta ?? "";
    if (atual === pasta) return;
    pasta = atual;
    repositorios = [];
    conferindo = false;
    resultados.clear();
    desenhar();
    if (pasta) void conferir(true);
  });
  setInterval(() => void conferir(true), INTERVALO);
  window.addEventListener("focus", () => {
    if (Date.now() - ultima > RELER) void conferir(false);
  });
}

/** Lê a situação de cada repositório. `buscar`: depois de mostrar o que já se sabe, pergunta ao remoto. */
async function conferir(buscar: boolean): Promise<void> {
  if (!pasta || conferindo || estado.executando) return;
  const desta = pasta;
  conferindo = true;
  desenhar();
  for (const remoto of buscar ? [false, true] : [false]) {
    // Erro aqui (o outro PC tem um Crivo antigo, por exemplo): fica o que já havia.
    const lista = await api.situacaoDasPrincipais(desta, remoto).catch(() => null);
    if (pasta !== desta) return; // abriu outro projeto no meio do caminho
    if (lista) repositorios = lista;
    desenhar();
  }
  ultima = Date.now();
  conferindo = false;
  desenhar();
}

const daCor = (cor: CorDoRepositorio) => repositorios.filter((r) => r.cor === cor);

/** A cor do traço, o texto e quantos são: manda o que mais precisa de você. */
function resumo(): [CorDoRepositorio, string, number] {
  const [vermelhos, amarelos, verdes] = [daCor("vermelho").length, daCor("amarelo").length, daCor("verde").length];
  if (vermelhos) return ["vermelho", t("{n} com problema", { n: vermelhos }), vermelhos];
  if (amarelos) return ["amarelo", repositorios.length === 1 ? t("Atrás da principal") : t("{n} para atualizar", { n: amarelos }), amarelos];
  if (verdes) return ["verde", t("Principal em dia"), 0];
  return ["cinza", t("Sem remoto"), 0];
}

function desenhar(): void {
  // Uma pasta só, fora do Git: não há branch de que falar.
  tracoPrincipais.hidden = !repositorios.some((r) => r.branch || r.cor !== "cinza");
  const [cor, texto, quantos] = resumo();
  tracoPrincipais.className = `traco-principais ${cor}`;
  tracoPrincipais.title = t("As branches principais dos repositórios. Clique para ver e atualizar.");
  tracoPrincipais.setAttribute("aria-label", texto);
  tracoPrincipais.setAttribute("aria-busy", String(conferindo));
  trocar(tracoPrincipais, h("span", { class: "traco" }), quantos ? h("span", { class: "quantos" }, quantos) : null, h("span", { class: "texto" }, texto));
  if (painel.isConnected && porId<HTMLDialogElement>("dialogo").open) desenharPainel();
}

// --- O painel ----------------------------------------------------------------

const painel = h("div", { class: "coluna principais" });

function abrirPrincipais(): void {
  const dialogo = porId<HTMLDialogElement>("dialogo");
  desenharPainel();
  trocar(dialogo, painel);
  dialogo.addEventListener("close", () => resultados.clear(), { once: true });
  dialogo.showModal();
}

function conferirDeNovo(): void {
  resultados.clear(); // o que deu errado antes pode já estar resolvido
  void conferir(true);
}

function desenharPainel(): void {
  const travado = estado.executando !== null;
  const amarelos = daCor("amarelo");
  trocar(
    painel,
    h("h2", null, t("Branches principais")),
    h("p", { class: "pequeno-texto" }, t("Atualizar busca a principal no remoto e junta na branch em que o repositório está, o que pode criar um commit de merge. Se der conflito, desfaz e avisa. Nada é enviado ao remoto.")),
    h("ul", { class: "lista" }, repositorios.map((r) => linha(r, travado))),
    [...resultados.values()].some((r) => r.situacao === "atualizado")
      ? h("p", { class: "pequeno-texto" }, t("O código mudou. Se há task em andamento, rode a verificação de novo."))
      : null,
    travado ? h("p", { class: "pequeno-texto" }, t("Espere a execução terminar para atualizar")) : null,
    h(
      "div",
      { class: "botoes" },
      h("button", { type: "button", class: "botao fantasma", disabled: conferindo || travado, onclick: conferirDeNovo }, conferindo ? t("Conferindo…") : t("Conferir de novo")),
      h("button", { type: "button", class: "botao secundario", style: "margin-left:auto", onclick: () => porId<HTMLDialogElement>("dialogo").close() }, t("Fechar")),
      amarelos.length > 1
        ? h("button", { type: "button", class: "botao primario", disabled: travado, onclick: () => void atualizar(amarelos) }, t("Atualizar todos ({n})", { n: amarelos.length }))
        : null,
    ),
  );
}

/** O que a atualização fez, quando não entrou commit. */
const FEITO: Record<Exclude<SituacaoAtualizacao, "atualizado">, string> = {
  em_dia: t("já estava em dia"),
  pendente: t("não mexi"),
  conflito: t("conflito"),
  falhou: t("falhou"),
};

function linha(r: SituacaoDoRepositorio, travado: boolean): HTMLElement {
  const feito = resultados.get(r.pasta);
  const naoDeu = feito && feito.situacao !== "atualizado" && feito.situacao !== "em_dia" ? feito : null;
  const cor = naoDeu ? "vermelho" : r.cor;
  const detalhe = naoDeu?.detalhe || r.detalhe;
  const arquivos = naoDeu?.arquivos ?? [];
  return h(
    "li",
    null,
    h("span", { class: `ponto ${cor}`, role: "img", "aria-label": NOME_DA_COR[cor] }),
    h(
      "div",
      { class: "repositorio" },
      h("strong", { title: r.pasta }, r.nome),
      // O caminho só quando diz algo além do nome.
      r.dentro && r.dentro !== r.nome ? h("span", { class: "pequeno-texto" }, ` ${r.dentro}`) : null,
      h(
        "div",
        { class: "pequeno-texto quebra" },
        r.branch ? h("span", { class: "mono" }, r.branch) : null,
        r.branch && r.principal ? ` · ${r.atras ? t("faltam {n} commit(s) de {principal}", { n: r.atras, principal: r.principal }) : t("em dia com {principal}", { principal: r.principal })}` : null,
      ),
      detalhe ? h("div", { class: "pequeno-texto quebra" }, traduzir(detalhe)) : null,
      arquivos.slice(0, 8).map((a) => h("div", { class: "pequeno-texto mono quebra" }, a)),
      arquivos.length > 8 ? h("div", { class: "pequeno-texto" }, t("… e mais {v}", { v: arquivos.length - 8 })) : null,
    ),
    h(
      "div",
      { class: "botoes" },
      feito
        ? h("span", { class: `selo ${naoDeu ? "erro" : "ok"}` }, feito.situacao === "atualizado" ? t("{n} commit(s)", { n: feito.commits }) : FEITO[feito.situacao])
        : null,
      // No vermelho também: pode já estar resolvido, e aqui o Git pode pedir o login.
      cor === "amarelo" || cor === "vermelho"
        ? h("button", { type: "button", class: "botao secundario pequeno", disabled: travado, onclick: () => void atualizar([r]) }, cor === "amarelo" ? t("Atualizar") : t("Tentar"))
        : null,
    ),
  );
}

const NOME_DA_COR: Record<CorDoRepositorio, string> = {
  verde: t("em dia"),
  amarelo: t("há o que atualizar"),
  vermelho: t("precisa de você"),
  cinza: t("nada a comparar"),
};

async function atualizar(quais: SituacaoDoRepositorio[]): Promise<void> {
  porId<HTMLDialogElement>("dialogo").close(); // dá lugar ao painel de execução
  const desta = pasta;
  const feitos = await atualizarComAPrincipal(quais.map((r) => r.pasta));
  if (pasta !== desta) return;
  // `close` avisa depois: só agora os resultados anteriores já saíram.
  feitos.forEach((f) => resultados.set(f.pasta, f));
  await conferir(false);
  if (feitos.length && !porId<HTMLDialogElement>("dialogo").open) abrirPrincipais();
}
