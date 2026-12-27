/** Os cartões no alto da Visão geral: preparar o projeto e a .memoria que foi parar no Git. */

import { copiarComando } from "../../acoes/codigo.js";
import { prepararProjeto } from "../../acoes/projeto.js";
import { h } from "../../dom.js";
import { t } from "../../i18n.js";
import type { ResumoProjeto } from "../../tipos.js";

/**
 * Aviso: a .memoria deve ficar fora do Git, mas há arquivos dela já commitados
 * (de antes do .memoria/.gitignore). O .gitignore não tira o que o Git já
 * rastreia, e isso o app não faz por você: quem roda o comando é você.
 */
export function cartaoMemoriaNoGit(p: ResumoProjeto): HTMLElement {
  const comando = "git rm -r --cached .memoria";
  const n = p.memoria_no_git.length;
  return h(
    "section",
    { class: "cartao atencao", style: "margin-bottom:24px" },
    h("h2", null, t("A .memoria está no Git")),
    h(
      "p",
      { class: "suave-texto" },
      t("{n} arquivo(s) da .memoria já estão no repositório, de antes do .gitignore. Ele impede arquivos novos, mas não tira os que o Git já rastreia. No terminal do projeto, rode:", { n }),
    ),
    h("div", { class: "botoes" }, h("code", { class: "mono" }, comando), h("button", { class: "botao secundario pequeno", onclick: () => copiarComando(comando) }, t("Copiar"))),
    h("p", { class: "suave-texto" }, t("Depois, commite. Os arquivos continuam no seu disco; só saem do Git.")),
    h(
      "details",
      null,
      h("summary", null, t("Ver os arquivos")),
      h("ul", { class: "mono" }, p.memoria_no_git.slice(0, 20).map((a) => h("li", null, a)), n > 20 ? h("li", null, t("… e mais {v}", { v: n - 20 })) : null),
    ),
  );
}

/** Na primeira vez: diz o que vai criar na .memoria e cria. */
export function cartaoPreparar(p: ResumoProjeto): HTMLElement {
  const temClaudeMd = p.arquivos_contexto.some((a) => a.caminho === "CLAUDE.md" && a.existe);
  const marcar = h("input", { type: "checkbox", checked: !temClaudeMd, disabled: temClaudeMd });
  return h(
    "section",
    { class: "cartao destaque", style: "margin-bottom:24px" },
    h("h2", null, t("Preparar este projeto")),
    h(
      "p",
      { class: "suave-texto" },
      t("O Crivo guarda tudo dentro do projeto, em .memoria/, que fica sempre fora do Git (o .gitignore lá dentro cuida disso). Nada é sobrescrito. Vai criar:"),
    ),
    h("ul", { class: "mono" }, p.a_criar.filter((c) => c !== "CLAUDE.md").map((c) => h("li", null, c))),
    h(
      "label",
      { class: "marcar" },
      marcar,
      temClaudeMd ? t("CLAUDE.md já existe (fica como está)") : t("Criar também um CLAUDE.md enxuto (regras do projeto para a IA)"),
    ),
    h("div", { class: "botoes" }, h("button", { class: "botao primario", onclick: () => prepararProjeto(marcar.checked) }, t("Preparar"))),
  );
}
