/**
 * Tela da Constituição: os artigos fixos (só leitura) e o editor do
 * `.memoria/constituicao.md` (os artigos do projeto e os arquivos protegidos), e
 * os anexos: arquivos que dão contexto aos artigos (anexos.rs).
 *
 * A tela pede o conteúdo ao Rust quando abre e mostra o resumo do que ele
 * entendeu (artigos A1, A2… e padrões protegidos). Salvar devolve o resumo novo.
 */

import { abrirArquivo } from "../acoes.js";
import { api } from "../api.js";
import { avisar, avisarErro } from "../componentes/avisos.js";
import { confirmar } from "../componentes/dialogo.js";
import { cartaoErroRepetido } from "../componentes/erros-repetidos.js";
import { editorMarkdown } from "../componentes/editor-markdown.js";
import { h, trocar } from "../dom.js";
import { estado, noWorkspace, pastaAtual, rotuloDoEscopo } from "../estado.js";
import type { Anexo, VisaoConstituicao } from "../tipos.js";
import { t, traduzir } from "../i18n.js";
import { tamanho } from "./ambiente.js";

/** Espelho de `MAXIMO_DE_BYTES` (anexos.rs): recusa aqui, antes de ler e enviar. */
const MAXIMO_DE_BYTES = 10 * 1024 * 1024;

export function desenharConstituicao(): HTMLElement {
  const pagina = h("div", { class: "pagina" }, h("p", { class: "vazio" }, t("Carregando…")));
  if (!estado.projeto?.preparado) {
    trocar(pagina, h("p", { class: "vazio" }, t("Prepare o projeto primeiro (Visão do projeto).")));
    return pagina;
  }
  // Um artigo novo (de um erro repetido) muda o texto do editor: redesenha tudo.
  const desenhar = (c: VisaoConstituicao): void => trocar(pagina, ...conteudo(c, desenhar));
  api
    .lerConstituicao(pastaAtual())
    .then((c) => desenhar(c))
    .catch(avisarErro);
  return pagina;
}

function conteudo(c: VisaoConstituicao, redesenhar: (c: VisaoConstituicao) => void): HTMLElement[] {
  const resumo = h("div", { class: "coluna" });
  const situacao = h("span", { class: "pequeno-texto" }, c.existe ? "" : t("ainda não existe: salve para criar"));

  let mudou = false;

  const desenharResumo = (atual: VisaoConstituicao) => trocar(resumo, cartaoDoProjeto(atual), cartaoHerdados(atual));
  desenharResumo(c);

  const salvar = async () => {
    try {
      const nova = await api.salvarConstituicao(pastaAtual(), editor.texto());
      desenharResumo(nova);
      mudou = false;
      situacao.textContent = t("salvo");
      avisar(t("Constituição salva. Vale a partir da próxima execução."));
    } catch (erro) {
      avisarErro(erro);
    }
  };
  const editor = editorMarkdown({
    texto: c.texto,
    rotulo: t("Constituição"),
    aoMudar: () => {
      mudou = true;
      situacao.textContent = t("não salvo");
    },
    aoSalvar: () => void salvar(),
  });

  return [
    h(
      "header",
      { class: "cabecalho" },
      h("span", { class: "rotulo" }, rotuloDoEscopo()),
      h("h1", null, t("Constituição")),
      h(
        "p",
        { class: "suave-texto" },
        t("Regras que todo agente cumpre, em toda task. Vão no prompt de todos, antes de qualquer outra instrução. As marcadas como garantidas o app também impõe: bloqueando no Claude Code ou barrando no gate."),
      ),
      noWorkspace() ? h("p", { class: "suave-texto" }, t("A do workspace vale em todos os projetos dele, inclusive nas tasks que moram em cada projeto.")) : null,
    ),
    h(
      "div",
      { class: "grade-task" },
      h(
        "div",
        { class: "coluna" },
        (c.erros_repetidos ?? []).map((e) =>
          cartaoErroRepetido(e, {
            // O que está no editor e ainda não foi salvo vai primeiro.
            antes: async () => void (mudou && (await api.salvarConstituicao(pastaAtual(), editor.texto()))),
            depois: redesenhar,
          }),
        ),
        cartaoFixos(c),
        h(
          "section",
          { class: "cartao" },
          h("div", { class: "cartao-topo" }, h("span", { class: "caminho" }, t(".memoria/constituicao.md")), h("div", { class: "botoes" }, situacao, editor.alternador)),
          editor.corpo,
          h(
            "div",
            { class: "cartao-topo" },
            h(
              "span",
              { class: "pequeno-texto" },
              t("Itens de lista em "),
              h("code", null, t("## Artigos")),
              t(" e em "),
              h("code", null, t("## Arquivos protegidos")),
              t(" (padrões estilo .gitignore)."),
            ),
            h("button", { class: "botao primario", onclick: salvar }, t("Salvar")),
          ),
        ),
        cartaoAnexos(c.anexos ?? []),
      ),
      h("aside", { class: "coluna coluna-lateral" }, resumo),
    ),
  ];
}

/** O que vem dos workspaces do projeto (só leitura: muda-se lá). `null` se não há. */
function cartaoHerdados(c: VisaoConstituicao): HTMLElement | null {
  const herdados = c.herdados ?? [];
  if (!herdados.length) return null;
  // A mesma numeração do prompt: W1, W2… seguindo de um workspace para o outro.
  let numero = 0;
  return h(
    "section",
    { class: "cartao" },
    herdados.map((w) => [
      h("span", { class: "rotulo" }, t("Do workspace {nome}", { nome: w.workspace })),
      h(
        "ul",
        { class: "lista" },
        w.artigos.map((a) => h("li", null, h("span", null, h("strong", null, `W${++numero}. `), a))),
        w.protegidos.map((p) => h("li", null, h("code", null, p))),
      ),
    ]).flat(),
    h("p", { class: "pequeno-texto" }, t("Também vale aqui. Para mudar, abra o workspace.")),
  );
}

function cartaoFixos(c: VisaoConstituicao): HTMLElement {
  return h(
    "section",
    { class: "cartao" },
    h("div", { class: "cartao-topo" }, h("span", { class: "rotulo" }, t("Artigos fixos")), h("span", { class: "pequeno-texto" }, t("vêm com o app, não se mudam"))),
    h(
      "ul",
      { class: "lista" },
      c.fixos.map((a) =>
        h(
          "li",
          null,
          h("span", null, h("strong", null, `${a.id}. `), traduzir(a.texto)),
          a.garantido ? h("span", { class: "selo ok" }, t("garantido pelo app")) : h("span", { class: "selo" }, t("no prompt")),
        ),
      ),
    ),
  );
}

/**
 * Os anexos: escolher arquivos, dizer quando consultar cada um, abrir e remover.
 * Só este cartão se redesenha: o texto ainda não salvo no editor fica como está.
 */
function cartaoAnexos(iniciais: Anexo[]): HTMLElement {
  const cartao = h("section", { class: "cartao" });
  let anexos = iniciais;

  const atualizar = (c: VisaoConstituicao) => {
    anexos = c.anexos ?? [];
    desenhar();
  };

  const anexar = async (arquivos: File[]) => {
    for (const arquivo of arquivos) {
      try {
        if (arquivo.size > MAXIMO_DE_BYTES) throw new Error(t("O arquivo {nome} passa de 10 MB.", { nome: arquivo.name }));
        // O Windows não separa maiúsculas de minúsculas nos nomes.
        const existe = anexos.some((a) => a.nome.toLowerCase() === arquivo.name.toLowerCase());
        if (existe && !(await confirmar(t("Substituir {nome}?", { nome: arquivo.name }), t("Já existe um anexo com esse nome. O conteúdo antigo é trocado pelo novo."), t("Substituir")))) continue;
        atualizar(await api.anexarNaConstituicao(pastaAtual(), arquivo.name, await emBase64(arquivo)));
        avisar(t("{nome} anexado. Vale a partir da próxima execução.", { nome: arquivo.name }));
      } catch (erro) {
        avisarErro(erro); // e segue para o próximo arquivo
      }
    }
  };

  const descrever = async (anexo: Anexo, campo: HTMLInputElement) => {
    try {
      const c = await api.descreverAnexo(pastaAtual(), anexo.nome, campo.value);
      // Sem redesenhar: o foco já pode estar em outro campo.
      anexos = c.anexos ?? [];
      campo.value = anexos.find((a) => a.nome === anexo.nome)?.descricao ?? "";
    } catch (erro) {
      avisarErro(erro);
    }
  };

  const remover = async (anexo: Anexo) => {
    if (!(await confirmar(t("Remover {nome}?", { nome: anexo.nome }), t("Apaga a cópia que está em .memoria/anexos. O arquivo original não muda."), t("Remover")))) return;
    try {
      atualizar(await api.removerAnexo(pastaAtual(), anexo.nome));
    } catch (erro) {
      avisarErro(erro);
    }
  };

  const linha = (anexo: Anexo) => {
    const campo = h("input", {
      type: "text",
      class: "campo-dica",
      value: anexo.descricao,
      maxlength: 200,
      placeholder: t("Quando consultar. Ex.: ao criar ou mudar um endpoint"),
      "aria-label": t("Quando consultar {nome}", { nome: anexo.nome }),
      onchange: () => void descrever(anexo, campo),
    });
    return h(
      "li",
      null,
      h("div", { class: "anexo" }, h("span", { class: "mono" }, anexo.nome), campo),
      h(
        "div",
        { class: "botoes" },
        h("span", { class: "pequeno-texto" }, tamanho(anexo.bytes)),
        h("button", { class: "botao fantasma pequeno", onclick: () => abrirArquivo(anexo.caminho) }, t("Abrir")),
        h("button", { class: "botao fantasma pequeno", onclick: () => remover(anexo) }, t("Remover")),
      ),
    );
  };

  const desenhar = () => {
    // O seletor de arquivos do navegador: funciona também controlando outro PC
    // (o arquivo é deste PC, e o conteúdo vai para o projeto de lá).
    const seletor = h("input", {
      type: "file",
      multiple: true,
      hidden: true,
      onchange: () => void anexar([...(seletor.files ?? [])]),
    });
    trocar(
      cartao,
      h("div", { class: "cartao-topo" }, h("span", { class: "rotulo" }, t("Anexos ({length})", { length: anexos.length })), h("span", { class: "caminho" }, t(".memoria/anexos"))),
      h(
        "p",
        { class: "pequeno-texto" },
        t("Arquivos que explicam os artigos: o padrão de API, o guia de estilo, um contrato. Todo agente recebe a lista e lê o que tiver a ver com a task; o conteúdo não gasta tokens nas outras."),
      ),
      anexos.length ? h("ul", { class: "lista" }, anexos.map(linha)) : h("p", { class: "vazio" }, t("Nenhum ainda.")),
      h(
        "div",
        { class: "cartao-topo" },
        h("span", { class: "pequeno-texto" }, t("Texto, PDF ou imagem, até 10 MB cada. Sem segredos: eles ficam em Ambiente e dados.")),
        h("button", { class: "botao secundario", onclick: () => seletor.click() }, t("Anexar arquivos…")),
      ),
      seletor,
    );
  };
  desenhar();
  return cartao;
}

/** O conteúdo do arquivo em base64 (a parte depois da vírgula de uma "data URL"). */
function emBase64(arquivo: File): Promise<string> {
  return new Promise((resolver, rejeitar) => {
    const leitor = new FileReader();
    leitor.onload = () => {
      const url = String(leitor.result);
      // Um arquivo vazio dá "data:" sem vírgula: vai vazio, e o Rust explica.
      resolver(url.includes(",") ? url.slice(url.indexOf(",") + 1) : "");
    };
    leitor.onerror = () => rejeitar(new Error(t("Não consegui ler {nome}.", { nome: arquivo.name })));
    leitor.readAsDataURL(arquivo);
  });
}

/** O que o Rust entendeu do arquivo: os artigos numerados e os padrões protegidos. */
function cartaoDoProjeto(c: VisaoConstituicao): HTMLElement {
  return h(
    "section",
    { class: "cartao" },
    h("span", { class: "rotulo" }, noWorkspace() ? t("Artigos do workspace ({length})", { length: c.artigos.length }) : t("Artigos do projeto ({length})", { length: c.artigos.length })),
    c.artigos.length
      ? h(
          "ol",
          { class: "lista" },
          c.artigos.map((a, i) => h("li", null, h("span", null, h("strong", null, `A${i + 1}. `), a))),
        )
      : h("p", { class: "vazio" }, t("Nenhum ainda.")),
    h("span", { class: "rotulo" }, t("Arquivos protegidos ({length})", { length: c.protegidos.length })),
    c.protegidos.length
      ? h(
          "ul",
          { class: "lista" },
          c.protegidos.map((p) => h("li", null, h("code", null, p))),
        )
      : h("p", { class: "vazio" }, t("Nenhum.")),
    h(
      "p",
      { class: "pequeno-texto" },
      t("Protegido = o Claude Code recusa editar (Edit/Write) e o gate de Implementar, Revisar e QA barra se o arquivo mudar por outro caminho."),
    ),
  );
}
