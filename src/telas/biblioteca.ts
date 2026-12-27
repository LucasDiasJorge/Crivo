/**
 * Biblioteca de conceitos: o que você estuda (em livros, cursos), escrito como
 * instrução curta para os agentes aplicarem. É pessoal e vale para todos
 * os projetos (fica na pasta de dados do app, não na .memoria).
 *
 * À esquerda, a lista: os seus conceitos e os exemplos que vêm com o app. À
 * direita, o que está aberto: o texto inteiro do conceito e quais agentes do
 * projeto o aplicam, o editor, ou o pacote inicial (o que cada agente recebe).
 */

import { irPara, recarregarProjeto } from "../acoes/projeto.js";
import { api } from "../api.js";
import { avisar, avisarErro } from "../componentes/avisos.js";
import { confirmar } from "../componentes/dialogo.js";
import { icone } from "../componentes/icones.js";
import { type Filho, h, trocar } from "../dom.js";
import { definir, estado, pastaAtual } from "../estado.js";
import { inline, renderizarMarkdown } from "../markdown.js";
import type { Conceito, Papel, VisaoBiblioteca } from "../tipos.js";
import { t, traduzir } from "../i18n.js";

/** O item "Pacote inicial" da lista (o id de um conceito nunca tem "*"). */
const PACOTE = "*pacote";

// O que está na tela fica fora da função: um redesenho (que pode vir de outro
// lugar do app) não perde o conceito aberto, a busca nem o que você escreveu.
let ultima: VisaoBiblioteca | null = null;
let aberto = "";
let busca = "";
let rascunho: { original: Conceito; atual: Conceito } | null = null;

export function desenharBiblioteca(): HTMLElement {
  const lista = h("div", { class: "biblioteca-itens" });
  const leitor = h("section", { class: "biblioteca-leitor" }, h("p", { class: "vazio" }, t("Carregando…")));

  const desenhar = () => {
    if (!ultima) return;
    const b = ultima;
    if (!existe(b, aberto)) aberto = pacotePendente(b) ? PACOTE : ((b.conceitos[0] ?? b.exemplos[0])?.id ?? "");
    trocarSemPerderOFoco(lista, itensDaLista(b, abrir, adicionar));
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
    try {
      const nova = await chamada();
      depois(nova);
      ultima = nova;
      desenhar();
      return true;
    } catch (erro) {
      avisarErro(erro);
      return false;
    }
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
    await fila; // o Rust lê o projeto.json: antes, termina de gravar o que você clicou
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
      if (ultima) trocar(lista, itensDaLista(ultima, abrir, adicionar));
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

// --- Consultas -----------------------------------------------------------------

/** Os ids que o agente aplica no projeto aberto (projeto.json › equipe). */
function conceitosDe(papel: Papel): string[] {
  return estado.projeto?.config.equipe[papel]?.conceitos ?? estado.equipe.find((f) => f.papel === papel)?.config.conceitos ?? [];
}

/** Os agentes do projeto aberto que aplicam o conceito. */
function usadoPor(id: string): string[] {
  return estado.equipe.filter((f) => conceitosDe(f.papel).includes(id)).map((f) => traduzir(f.nome));
}

/** Os agentes que recebem o conceito no pacote inicial. */
function sugeridoPara(b: VisaoBiblioteca, id: string): string[] {
  return b.pacote.filter((p) => p.conceitos.includes(id)).map((p) => traduzir(p.nome));
}

/** O que o pacote ainda tem a dar, ou `null` se não falta nada. */
function pacotePendente(b: VisaoBiblioteca): { naBiblioteca: boolean; naEquipe: boolean } | null {
  const naBiblioteca = b.pacote.some((p) => p.conceitos.some((id) => !b.conceitos.some((c) => c.id === id)));
  // Só em projeto preparado: antes disso, a .memoria ainda não existe (nem o .gitignore dela).
  const naEquipe = !!estado.projeto?.preparado && b.pacote.some((p) => p.conceitos.some((id) => !conceitosDe(p.papel).includes(id)));
  return naBiblioteca || naEquipe ? { naBiblioteca, naEquipe } : null;
}

function existe(b: VisaoBiblioteca, chave: string): boolean {
  return chave === PACOTE ? !!pacotePendente(b) : [...b.conceitos, ...b.exemplos].some((c) => c.id === chave);
}

function mudou({ original, atual }: { original: Conceito; atual: Conceito }): boolean {
  return original.titulo !== atual.titulo || original.fonte !== atual.fonte || original.texto !== atual.texto;
}

function tokens(texto: string): number {
  return Math.ceil(texto.length / 4);
}

/** "Código" e "codigo" são a mesma busca. */
function simples(texto: string): string {
  return texto.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

// --- Quem aplica -----------------------------------------------------------------

/** As gravações do projeto.json, uma de cada vez e na ordem dos cliques. */
let fila: Promise<unknown> = Promise.resolve();

/** Dá o conceito ao agente, ou tira. A tela muda na hora; se não gravar, volta ao que está no disco. */
function alternarNoAgente(papel: Papel, id: string): void {
  const projeto = estado.projeto;
  const agente = estado.equipe.find((f) => f.papel === papel);
  if (!projeto || !agente) return;
  const atuais = conceitosDe(papel);
  const ajustes = { ...agente.config, conceitos: atuais.includes(id) ? atuais.filter((x) => x !== id) : [...atuais, id] };
  const config = { ...projeto.config, equipe: { ...projeto.config.equipe, [papel]: ajustes } };
  definir({ projeto: { ...projeto, config }, equipe: estado.equipe.map((f) => (f === agente ? { ...f, config: ajustes } : f)) }, false);
  fila = fila
    .then(() => api.salvarConfig(projeto.pasta, config))
    .catch(async (erro) => {
      avisarErro(erro);
      if (estado.projeto?.pasta === projeto.pasta) await recarregarProjeto();
    });
}

// --- A lista -----------------------------------------------------------------------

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

function itensDaLista(b: VisaoBiblioteca, abrir: (chave: string) => void, adicionar: (id: string) => void): Filho[] {
  const procurado = simples(busca.trim());
  const combina = (c: Conceito) => simples([c.titulo, c.fonte, c.texto, ...usadoPor(c.id), ...sugeridoPara(b, c.id)].join("\n")).includes(procurado);
  const meus = b.conceitos.filter(combina);
  const exemplos = b.exemplos.filter(combina);

  const linha = (chave: string, titulo: string, detalhe: string, acao: Filho = null) =>
    h(
      "li",
      { class: "biblioteca-item" },
      h(
        "button",
        { class: "abrir", "data-foco": chave, "aria-current": chave === aberto && !(rascunho && rascunho.original.id !== chave) ? "true" : null, onclick: () => abrir(chave) },
        h("span", { class: "nome" }, titulo),
        h("span", { class: "detalhe" }, detalhe),
      ),
      acao,
    );
  const grupo = (titulo: string, quantos: number, itens: Filho) => [h("h2", { class: "biblioteca-grupo" }, titulo, h("span", null, String(quantos))), itens];

  if (procurado && !meus.length && !exemplos.length) return [h("p", { class: "biblioteca-nada" }, t("Nada com \"{busca}\".", { busca: busca.trim() }))];
  return [
    !procurado && pacotePendente(b) ? h("ul", null, linha(PACOTE, t("Pacote inicial"), t("Conceitos prontos para cada agente"))) : null,
    meus.length || !procurado
      ? grupo(
          t("Seus conceitos"),
          meus.length,
          meus.length
            ? h("ul", null, meus.map((c) => linha(c.id, c.titulo, estado.equipe.length ? usadoPor(c.id).join(", ") || t("Nenhum agente aplica") : c.fonte)))
            : h("p", { class: "biblioteca-nada" }, t("Nenhum ainda. Leia um exemplo e adicione, ou escreva o seu.")),
        )
      : null,
    exemplos.length
      ? grupo(
          t("Exemplos"),
          exemplos.length,
          h(
            "ul",
            null,
            exemplos.map((e) => {
              const rotulo = t("Adicionar \"{titulo}\" à biblioteca", { titulo: e.titulo });
              return linha(e.id, e.titulo, e.fonte, h("button", { class: "icone-botao", "data-foco": `mais:${e.id}`, title: rotulo, "aria-label": rotulo, onclick: () => adicionar(e.id) }, icone("mais", 15)));
            }),
          ),
        )
      : null,
  ];
}

// --- O conceito aberto -------------------------------------------------------------

interface AcoesDoConceito {
  editar: (c: Conceito) => void;
  apagar: (c: Conceito) => void;
  adicionar: (id: string) => void;
  alternar: (papel: Papel, id: string) => void;
}

function leitura(b: VisaoBiblioteca, id: string, acoes: AcoesDoConceito): Filho {
  const meu = b.conceitos.find((c) => c.id === id);
  const c = meu ?? b.exemplos.find((e) => e.id === id);
  if (!c) return h("p", { class: "vazio" }, t("Nenhum conceito ainda."));
  const sugestao = sugeridoPara(b, id);
  return [
    h(
      "div",
      { class: "biblioteca-titulo" },
      h("div", null, h("h2", null, c.titulo), h("p", { class: "pequeno-texto" }, [c.fonte, t("~{tokens} tokens", { tokens: tokens(c.texto) })].filter(Boolean).join(" · "))),
      meu
        ? h("div", { class: "botoes" }, h("button", { class: "botao secundario pequeno", onclick: () => acoes.editar(c) }, t("Editar")), h("button", { class: "botao fantasma pequeno excluir", onclick: () => acoes.apagar(c) }, t("Apagar")))
        : h("button", { class: "botao primario pequeno", onclick: () => acoes.adicionar(id) }, t("Adicionar à biblioteca")),
    ),
    h("div", { class: "biblioteca-texto" }, textoDoConceito(c.texto)),
    h(
      "div",
      { class: "biblioteca-agentes" },
      h("h3", null, t("Quem aplica")),
      meu ? agentes(id, acoes.alternar) : h("p", { class: "pequeno-texto" }, t("Adicione à biblioteca para dar a um agente.")),
      sugestao.length ? h("p", { class: "pequeno-texto" }, t("Sugerido para: {v}", { v: sugestao.join(", ") })) : null,
    ),
  ];
}

/** Com marcadores, é Markdown; sem, cada linha é uma instrução e continua sendo uma linha. */
function textoDoConceito(texto: string): HTMLElement {
  if (/^\s*([-*+#>|]|\d+[.)]|```)/m.test(texto)) return renderizarMarkdown(texto);
  return h("p", { class: "markdown", style: "white-space:pre-wrap" }, inline(texto));
}

/** Um botão por agente do projeto aberto: ligado = o conceito vai no prompt dele. */
function agentes(id: string, alternar: (papel: Papel, id: string) => void): Filho {
  if (!estado.projeto) return h("p", { class: "pequeno-texto" }, t("Abra um projeto para escolher quais agentes o aplicam."));
  if (!estado.equipe.length) {
    return h("p", { class: "pequeno-texto" }, t("Prepare o projeto para escolher quais agentes o aplicam."), " ", h("button", { class: "biblioteca-link", onclick: () => irPara("projeto") }, t("Ir para o projeto")));
  }
  return [
    h("p", { class: "pequeno-texto" }, t("Neste projeto. Clique para dar ou tirar.")),
    h(
      "div",
      { class: "botoes" },
      estado.equipe.map((f) => h("button", { class: "alternar", "data-foco": f.papel, "aria-pressed": String(conceitosDe(f.papel).includes(id)), onclick: () => alternar(f.papel, id) }, traduzir(f.nome))),
    ),
  ];
}

// --- O editor ------------------------------------------------------------------------

function editor({ atual }: { atual: Conceito }, salvar: () => void, cancelar: () => void): HTMLElement {
  const titulo = h("input", { type: "text", "data-foco": "titulo", value: atual.titulo, placeholder: t("Ex.: TDD: vermelho, verde, refatorar"), oninput: () => (atual.titulo = titulo.value) });
  const fonte = h("input", { type: "text", "data-foco": "fonte", value: atual.fonte, placeholder: t("Ex.: Kent Beck, Test-Driven Development: By Example"), oninput: () => (atual.fonte = fonte.value) });
  const contador = h("span", { class: "pequeno-texto" }, t("~{tokens} tokens", { tokens: tokens(atual.texto) }));
  const texto = h("textarea", {
    class: "editor",
    "data-foco": "texto",
    value: atual.texto,
    placeholder: t("Instruções curtas, uma por linha. Ex.:\n- Escreva o teste antes do código e veja-o falhar.\n- Um comportamento por teste."),
    oninput: () => {
      atual.texto = texto.value;
      contador.textContent = t("~{tokens} tokens", { tokens: tokens(texto.value) });
    },
  });
  return h(
    "div",
    { class: "biblioteca-editor" },
    h("h2", null, atual.id ? t("Editar conceito") : t("Novo conceito")),
    h("label", { class: "campo" }, h("span", null, t("Título")), titulo),
    h("label", { class: "campo" }, h("span", null, t("Fonte (livro, autor)")), fonte),
    h("label", { class: "campo texto" }, h("span", null, t("O conceito, como instrução")), texto),
    h(
      "div",
      { class: "cartao-topo" },
      contador,
      h("div", { class: "botoes" }, h("button", { class: "botao secundario", onclick: cancelar }, t("Cancelar")), h("button", { class: "botao primario", onclick: salvar }, t("Salvar"))),
    ),
  );
}

// --- O pacote inicial -------------------------------------------------------------------

/** O que cada agente recebe. Sai da lista quando não falta nada. */
function pacote(b: VisaoBiblioteca, abrir: (chave: string) => void, usar: (naEquipe: boolean) => void): Filho {
  const falta = pacotePendente(b);
  const conceito = (id: string) => b.conceitos.find((c) => c.id === id) ?? b.exemplos.find((c) => c.id === id);
  return [
    h(
      "div",
      { class: "biblioteca-titulo" },
      h(
        "div",
        null,
        h("h2", null, t("Pacote inicial")),
        h("p", { class: "suave-texto" }, t("Até três conceitos por agente, escolhidos para o que cada um faz. Só acrescenta: o que você já escreveu ou escolheu fica como está. Clique em um para ler.")),
      ),
    ),
    h(
      "div",
      { class: "botoes" },
      falta?.naEquipe ? h("button", { class: "botao primario", onclick: () => usar(true) }, t("Dar aos agentes deste projeto")) : null,
      falta?.naBiblioteca ? h("button", { class: `botao ${falta.naEquipe ? "secundario" : "primario"}`, onclick: () => usar(false) }, t("Pôr na biblioteca")) : null,
    ),
    h(
      "ul",
      { class: "biblioteca-pacote" },
      b.pacote.map((p) => {
        const seus = p.conceitos.map(conceito).filter((c): c is Conceito => !!c);
        return h(
          "li",
          null,
          h("strong", null, traduzir(p.nome)),
          h("div", null, seus.map((c) => h("button", { class: "biblioteca-link", onclick: () => abrir(c.id) }, c.titulo))),
          h("span", { class: "pequeno-texto" }, t("~{tokens} tokens", { tokens: seus.reduce((soma, c) => soma + tokens(c.texto), 0) })),
        );
      }),
    ),
  ];
}
