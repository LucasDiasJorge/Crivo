/**
 * O aviso de que o `.memoria/projeto.json` tem um erro (ex.: uma vírgula sobrando
 * numa edição à mão): onde está, o que vale enquanto isso e como sair dessa. O lado
 * do Rust, que guarda uma cópia antes de gravar por cima: armazem.rs › gravar_config.
 */

import { abrirArquivo, recarregarProjeto } from "../acoes/projeto.js";
import { h } from "../dom.js";
import { t } from "../i18n.js";
import type { ConfigIlegivel } from "../tipos.js";

export function cartaoConfigIlegivel(erro: ConfigIlegivel): HTMLElement {
  return h(
    "section",
    { class: "cartao atencao", style: "margin-bottom:24px" },
    h("h2", null, t("O projeto.json tem um erro")),
    h(
      "p",
      { class: "suave-texto" },
      erro.linha
        ? t("O Crivo não conseguiu ler a configuração do projeto: o erro está perto da linha {linha}, coluna {coluna}.", { linha: erro.linha, coluna: erro.coluna })
        : t("O Crivo não conseguiu ler a configuração do projeto."),
      " ",
      h("code", { class: "mono" }, erro.detalhe),
    ),
    h("p", { class: "suave-texto" }, t("Enquanto isso, vale a configuração padrão: sem comando de teste e com a equipe original. Conserte o arquivo e leia de novo. Se você salvar pelo Crivo antes, ele guarda uma cópia do seu ao lado, em projeto.ilegivel-….json.")),
    h(
      "div",
      { class: "botoes" },
      h("button", { class: "botao primario", onclick: () => void abrirArquivo(".memoria/projeto.json") }, t("Abrir o projeto.json")),
      h("button", { class: "botao secundario", onclick: () => void recarregarProjeto() }, t("Ler de novo")),
    ),
  );
}
