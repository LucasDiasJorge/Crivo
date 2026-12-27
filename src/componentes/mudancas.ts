/**
 * "Mudanças no código": os arquivos que a task mudou, um por linha, com quantas linhas
 * entraram e saíram. Um clique abre aquele arquivo no diff (componentes/diff.ts).
 *
 * Primeiro o que o Desenvolvedor mudou nesta task. O que já estava mudado na pasta, ou
 * que você mudou, fica recolhido embaixo: continua à vista, sem atrapalhar.
 */

import { h } from "../dom.js";
import { t } from "../i18n.js";
import type { ArquivoMudado, VisaoTask } from "../tipos.js";
import { abrirDiff, contagem, linhaDoArquivo, podeVerDiff } from "./diff.js";
import { linhaVoltarAtras } from "./voltar-atras.js";

/** Quantas linhas aparecem antes de "Mostrar todos". */
const PRIMEIROS = 12;

/** As tasks em que você pediu para ver a lista inteira. */
const inteiras = new Set<string>();

export function cartaoMudancas(v: VisaoTask): HTMLElement {
  const lista = v.mudancas;
  const arquivos = lista?.arquivos ?? [];
  const dele = arquivos.filter((a) => a.do_agente);
  // Sem saber o que é dele (você implementou, ou foi num Crivo anterior), a lista é uma só.
  const principais = dele.length ? dele : arquivos;
  const outros = dele.length ? arquivos.filter((a) => !a.do_agente) : [];
  const soma = (campo: "mais" | "menos") => principais.reduce((total, a) => total + a[campo], 0);
  const textoAntigo = lista ? "" : v.diff_estatistica.trim(); // outro PC, com um Crivo anterior à lista

  return h(
    "section",
    { class: "cartao", id: "cartao-mudancas" },
    h(
      "div",
      { class: "cartao-topo" },
      h(
        "span",
        { class: "mudancas-titulo" },
        h("span", { class: "rotulo" }, t("Mudanças no código")),
        principais.length ? h("span", { class: "pequeno-texto" }, t("{n} arquivo(s)", { n: principais.length }), " ", contagem(soma("mais"), soma("menos"))) : null,
      ),
      podeVerDiff() && arquivos.length ? h("button", { class: "botao secundario pequeno", onclick: () => abrirDiff() }, t("Ver o diff")) : null,
    ),
    textoAntigo ? h("pre", { class: "mono estatistica" }, textoAntigo) : null,
    !textoAntigo && !arquivos.length ? h("p", { class: "vazio" }, t("Nenhuma mudança (ou a pasta não é um repositório Git).")) : null,
    principais.length ? listaDeArquivos(v, principais, true) : null,
    outros.length
      ? h(
          "details",
          null,
          h("summary", { title: t("Mudaram desde a branch principal, mas não foi o Desenvolvedor nesta task") }, t("Outros arquivos mudados na pasta ({n})", { n: outros.length })),
          listaDeArquivos(v, outros, false),
        )
      : null,
    lista?.omitidos ? h("p", { class: "pequeno-texto" }, t("E mais {n} arquivo(s), que não cabem aqui.", { n: lista.omitidos })) : null,
    linhaVoltarAtras(v),
  );
}

/** Os arquivos, separados por projeto quando há mais de um. */
export function listaDeArquivos(v: VisaoTask, arquivos: ArquivoMudado[], cortar: boolean): HTMLElement {
  const chave = v.task.id;
  const varios = new Set(v.mudancas?.arquivos.map((a) => a.projeto)).size > 1;
  const visiveis = cortar && !inteiras.has(chave) && arquivos.length > PRIMEIROS + 2 ? arquivos.slice(0, PRIMEIROS) : arquivos;
  const lugar = h("div", { class: "mudancas-lista" });
  let projeto = "";
  const linhas = visiveis.map((a) => {
    const titulo = varios && a.projeto !== projeto ? h("div", { class: "mudancas-projeto" }, a.projeto_nome) : null;
    projeto = a.projeto;
    const achados = achadosEm(v, a);
    return [titulo, linhaDoArquivo(a, { disabled: !podeVerDiff(), onclick: () => abrirDiff(a) }, achados ? h("span", { class: "selo aviso" }, t("{n} achado(s)", { n: achados })) : null)];
  });
  const verTodos = () => {
    inteiras.add(chave);
    lugar.replaceWith(listaDeArquivos(v, arquivos, cortar));
  };
  lugar.append(
    ...linhas.flat().filter((l) => l !== null),
    ...(visiveis.length < arquivos.length ? [h("button", { class: "botao fantasma pequeno", onclick: verTodos }, t("Mostrar todos ({n})", { n: arquivos.length }))] : []),
  );
  return lugar;
}

/** Quantos achados da última revisão ainda valem neste arquivo. */
function achadosEm(v: VisaoTask, a: ArquivoMudado): number {
  const nomes = [a.caminho, `${a.projeto_nome}/${a.caminho}`];
  const ultima = v.task.revisoes[v.task.revisoes.length - 1];
  return ultima?.achados.filter((x) => ["pendente", "aceito"].includes(x.decisao) && nomes.includes(x.arquivo.replace(/\\/g, "/").replace(/^\.\//, ""))).length ?? 0;
}
