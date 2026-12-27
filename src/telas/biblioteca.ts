/**
 * Biblioteca de conceitos: o que você estuda (em livros, cursos), escrito como
 * instrução curta para os agentes aplicarem. É pessoal e vale para todos
 * os projetos (fica na pasta de dados do app, não na .memoria).
 *
 * À esquerda, a lista: os seus conceitos e os exemplos que vêm com o app. À
 * direita, o que está aberto: o texto inteiro do conceito e quais agentes do
 * projeto o aplicam, o editor, ou o pacote inicial (o que cada agente recebe).
 */

import { recarregarProjeto } from "../acoes/projeto.js";
import { api } from "../api.js";
import { avisar, avisarErro, tentar } from "../componentes/avisos.js";
import { confirmar } from "../componentes/dialogo.js";
import { icone } from "../componentes/icones.js";
import { type Filho, h, trocar } from "../dom.js";
import { pastaAtual } from "../estado.js";
import { t } from "../i18n.js";
import type { Conceito, Papel, VisaoBiblioteca } from "../tipos.js";
import { alternarNoAgente, esperarGravacoes } from "./biblioteca/agentes.js";
import { editor, leitura } from "./biblioteca/conceito.js";
import { existe, mudou, PACOTE, pacotePendente, type Rascunho } from "./biblioteca/consultas.js";
import { itensDaLista } from "./biblioteca/lista.js";
import { pacote } from "./biblioteca/pacote.js";

// O que está na tela fica fora da função: um redesenho (que pode vir de outro
// lugar do app) não perde o conceito aberto, a busca nem o que você escreveu.
let ultima: VisaoBiblioteca | null = null;
let aberto = "";
let busca = "";
let rascunho: Rascunho | null = null;

export function desenharBiblioteca(): HTMLElement {
  const lista = h("div", { class: "biblioteca-itens" });
  const leitor = h("section", { class: "biblioteca-leitor" }, h("p", { class: "vazio" }, t("Carregando…")));

  const itens = (b: VisaoBiblioteca) => itensDaLista(b, { busca, atual: rascunho ? rascunho.original.id : aberto, abrir, adicionar });
  const desenhar = () => {
    if (!ultima) return;
    const b = ultima;
    if (!existe(b, aberto)) aberto = pacotePendente(b) ? PACOTE : ((b.conceitos[0] ?? b.exemplos[0])?.id ?? "");
    trocarSemPerderOFoco(lista, itens(b));
    trocarSemPerderOFoco(leitor, rascunho ? editor(rascunho, salvar, cancelar) : aberto === PACOTE ? pacote(b, abrir, usarPacote) : leitura(b, aberto, { editar, apagar, adicionar, alternar }));
  };

  /** Só sai do editor com o seu "sim", se há algo escrito nele. */
  const podeSair = async (): Promise<boolean> => {
    if (!rascunho || !mudou(rascunho)) return true;
    return confirmar(t("Descartar o que você escreveu?"), t("O conceito ainda não foi salvo."), t("Descartar"));
  };
  const editar = (c: Conceito) => {
    rascunho = { original: c, atual: { ...c } };
    desenhar();
    leitor.scrollTop = 0;
    leitor.querySelector("input")?.focus();
  };
  const novo = async () => {
    if (await podeSair()) editar({ id: "", titulo: "", fonte: "", texto: "" });
  };
  const cancelar = async () => {
    if (!(await podeSair())) return;
    rascunho = null;
    desenhar();
  };
  const abrir = async (chave: string) => {
    if (!(await podeSair())) return;
    rascunho = null;
    aberto = chave;
    desenhar();
    leitor.scrollTop = 0;
  };

  /** Chama o Rust e mostra a biblioteca que voltou. Devolve se deu certo. */
  const gravar = async (chamada: () => Promise<VisaoBiblioteca>, depois: (nova: VisaoBiblioteca) => void = () => {}): Promise<boolean> => {
    const nova = await tentar(chamada);
    if (!nova) return false;
    depois(nova);
    ultima = nova;
    desenhar();
    return true;
  };

  let salvando = false; // dois cliques seguidos criariam dois conceitos
  const salvar = async () => {
    if (!rascunho || salvando) return;
    salvando = true;
    const { atual } = rascunho;
    const antes = new Set(ultima?.conceitos.map((c) => c.id));
    const ok = await gravar(
      () => api.salvarConceito(atual),
      (nova) => {
        rascunho = null;
        // Num conceito novo, o id sai do título, lá no Rust: é o que não existia antes.
        aberto = atual.id || (nova.conceitos.find((c) => !antes.has(c.id))?.id ?? aberto);
      },
    );
    salvando = false;
    if (ok) avisar(t("Conceito salvo."));
  };
  const apagar = async (c: Conceito) => {
    if (!(await confirmar(t("Apagar \"{titulo}\"?", { titulo: c.titulo }), t("Os agentes que o usam deixam de recebê-lo (em todos os projetos)."), t("Apagar")))) return;
    await gravar(() => api.apagarConceito(c.id));
  };
  const adicionar = async (id: string) => {
    if (await gravar(() => api.adicionarExemplo(id))) avisar(t("Adicionado à sua biblioteca. Edite à vontade: agora é seu."));
  };
  const usarPacote = async (naEquipe: boolean) => {
    await esperarGravacoes(); // o Rust lê o projeto.json: antes, termina de gravar o que você clicou
    if (!(await gravar(() => api.adicionarPacote(naEquipe ? pastaAtual() : null)))) return;
    if (naEquipe) await recarregarProjeto(); // redesenha a tela, já com quem usa cada um
    avisar(naEquipe ? t("Pacote na biblioteca e na equipe deste projeto.") : t("Pacote na sua biblioteca. Edite à vontade: agora é seu."));
  };
  const alternar = (papel: Papel, id: string) => {
    alternarNoAgente(papel, id);
    desenhar();
  };

  const campo = h("input", {
    type: "search",
    value: busca,
    placeholder: t("Buscar por título, autor ou agente"),
    "aria-label": t("Buscar por título, autor ou agente"),
    oninput: () => {
      busca = campo.value;
      if (ultima) trocar(lista, itens(ultima));
      lista.scrollTop = 0;
    },
  });

  desenhar();
  api
    .listarBiblioteca()
    .then((b) => {
      if (JSON.stringify(b) === JSON.stringify(ultima)) return;
      ultima = b;
      desenhar();
    })
    .catch(avisarErro);

  return h(
    "div",
    { class: "biblioteca" },
    h(
      "header",
      { class: "biblioteca-topo" },
      h(
        "div",
        null,
        h("span", { class: "rotulo" }, t("Pessoal · vale para todos os projetos")),
        h("h1", null, t("Biblioteca de conceitos")),
        h("p", { class: "suave-texto" }, t("O que você estuda, escrito como instrução curta para os agentes. Curto é melhor: o texto vai no prompt em toda execução.")),
      ),
      h("button", { class: "botao primario", onclick: novo }, icone("mais", 15), t("Novo conceito")),
    ),
    h("div", { class: "biblioteca-corpo" }, h("nav", { class: "biblioteca-lista", "aria-label": t("Conceitos") }, h("div", { class: "biblioteca-busca" }, icone("busca", 15), campo), lista), leitor),
  );
}

/** Troca o conteúdo e devolve o foco e a rolagem (cada controle tem um `data-foco`). */
function trocarSemPerderOFoco(el: HTMLElement, ...filhos: Filho[]): void {
  const foco = el.contains(document.activeElement) ? (document.activeElement as HTMLElement).dataset.foco : undefined;
  const rolagem = el.scrollTop;
  trocar(el, ...filhos);
  el.scrollTop = rolagem;
  if (!foco) return;
  const achar = (chave: string) => [...el.querySelectorAll<HTMLElement>("[data-foco]")].find((x) => x.dataset.foco === chave);
  // O "+" some quando o exemplo passa a ser seu: o foco vai para a linha dele.
  (achar(foco) ?? achar(foco.replace(/^mais:/, "")))?.focus({ preventScroll: true });
}
