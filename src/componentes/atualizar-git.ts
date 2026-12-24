/**
 * "Atualizar com a principal": traz a branch principal do remoto para o projeto ou,
 * num workspace, para todos os projetos dele, e mostra o que aconteceu em cada um.
 *
 * As regras (nunca envia, desfaz o merge com conflito, não toca em mudanças sem
 * commit) estão no Rust: sincronizar.rs.
 */

import { atualizarComAPrincipal } from "../acoes.js";
import { h, porId, trocar } from "../dom.js";
import { estado } from "../estado.js";
import type { ProjetoAtualizado, SituacaoAtualizacao } from "../tipos.js";
import { t, traduzir } from "../i18n.js";
import type { ItemMenu } from "./menu.js";

/** A ação, para o menu da Visão geral de um workspace. `null` se não há o que atualizar (projeto fora do Git). */
export function itemAtualizar(): ItemMenu | null {
  const p = estado.projeto;
  if (!p || (!p.workspace && !p.repositorio_git)) return null;
  return {
    rotulo: p.workspace ? t("Atualizar todos com a branch principal") : t("Atualizar com a branch principal"),
    dica: estado.executando ? t("Espere a execução terminar para atualizar") : t("Busca a branch principal no remoto e junta na branch atual"),
    desativado: estado.executando !== null,
    aoClicar: () => void atualizarComAPrincipal(),
  };
}

/** A mesma ação como botão, na Visão geral de um projeto. */
export function botaoAtualizar(): HTMLElement | null {
  const i = itemAtualizar();
  return i && h("button", { class: "botao secundario", disabled: i.desativado, title: i.dica, onclick: i.aoClicar }, i.rotulo);
}

/** Verde: deu certo. Cinza: nada a fazer. Amarelo: falta algo seu. Vermelho: não deu. */
const SELOS: Record<SituacaoAtualizacao, [string, string]> = {
  atualizado: ["ok", t("atualizado")],
  em_dia: ["", t("já estava em dia")],
  pendente: ["aviso", t("não mexi")],
  conflito: ["erro", t("conflito")],
  falhou: ["erro", t("falhou")],
};

export function mostrarResultado(projetos: ProjetoAtualizado[]): void {
  const dialogo = porId<HTMLDialogElement>("dialogo");
  const mudou = projetos.some((p) => p.situacao === "atualizado");
  const fechar = h("button", { type: "button", class: "botao primario", onclick: () => dialogo.close() }, t("Fechar"));
  trocar(
    dialogo,
    h(
      "div",
      { class: "coluna" },
      h("h2", null, t("Atualização com a branch principal")),
      h("ul", { class: "lista" }, projetos.map(linha)),
      mudou ? h("p", { class: "pequeno-texto" }, t("O código mudou. Se há task em andamento, rode a verificação de novo. Nada foi enviado ao remoto.")) : null,
      h("div", { class: "botoes", style: "justify-content:flex-end" }, fechar),
    ),
  );
  dialogo.showModal();
  fechar.focus();
}

function linha(p: ProjetoAtualizado): HTMLElement {
  const [classe, texto] = SELOS[p.situacao];
  const caminho = p.branch && p.principal && p.principal.split("/").slice(1).join("/") !== p.branch ? `${p.principal} → ${p.branch}` : p.principal || p.branch;
  return h(
    "li",
    null,
    h(
      "div",
      null,
      h("strong", null, p.nome),
      caminho ? h("div", { class: "pequeno-texto mono" }, caminho) : null,
      p.detalhe ? h("div", { class: "pequeno-texto quebra" }, traduzir(p.detalhe)) : null,
      p.arquivos.length
        ? h("div", { class: "mono pequeno-texto quebra" }, p.arquivos.slice(0, 8).map((a) => h("div", null, a)), p.arquivos.length > 8 ? h("div", null, t("… e mais {v}", { v: p.arquivos.length - 8 })) : null)
        : null,
    ),
    h(
      "div",
      { class: "botoes" },
      p.situacao === "atualizado" ? h("span", { class: "pequeno-texto" }, t("{n} commit(s)", { n: p.commits })) : null,
      h("span", { class: `selo ${classe}` }, texto),
    ),
  );
}
