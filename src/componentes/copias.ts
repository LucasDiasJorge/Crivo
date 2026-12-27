/**
 * A cópia de segurança da `.memoria`, no fim da Visão geral. A pasta fica fora do
 * Git: sem isto, a spec, as decisões e as evidências só existem neste disco.
 *
 * O lado do Rust: copia_da_memoria.rs. As variáveis de ambiente não entram na cópia.
 */

import { recarregarProjeto } from "../acoes/projeto.js";
import { api } from "../api.js";
import { dataCurta, h, trocar } from "../dom.js";
import { estado } from "../estado.js";
import type { ConfigCopia, VisaoCopias } from "../tipos.js";
import { avisar, avisarErro, tentar } from "./avisos.js";
import { caixa } from "./campos.js";
import { confirmar } from "./dialogo.js";
import { numero, t } from "../i18n.js";

export function secaoCopias(pasta: string): HTMLElement {
  const corpo = h("div");
  api.lerCopias(pasta).then((v) => trocar(corpo, conteudo(pasta, corpo, v))).catch(avisarErro);
  return h("section", { class: "secao" }, h("div", { class: "secao-topo" }, h("h2", null, t("Cópia de segurança"))), corpo);
}

function conteudo(pasta: string, corpo: HTMLElement, v: VisaoCopias): HTMLElement {
  const { config, copias } = v;
  const fazer = (acao: () => Promise<VisaoCopias>, pronto = "") =>
    tentar(async () => {
      const nova = await acao();
      if (pronto) avisar(pronto);
      trocar(corpo, conteudo(pasta, corpo, nova));
    });
  const mudar = (mudanca: Partial<ConfigCopia>, pronto = "") => fazer(() => api.salvarCopias(pasta, { ...config, ...mudanca }), pronto);
  const escolher = async () => {
    const nova = await api.escolherPasta().catch(() => null);
    if (nova) await mudar({ pasta: nova }, t("As cópias vão para {pasta}.", { pasta: nova }));
  };
  const restaurar = async (arquivo: string, em: string) => {
    const sim = await confirmar(
      t("Voltar à cópia de {quando}?", { quando: dataCurta(em) }),
      t("A memória do projeto volta a ser a dessa cópia: as tasks, a configuração e as decisões. A de agora vai antes para uma cópia, e as variáveis de ambiente ficam como estão."),
      t("Restaurar"),
    );
    if (!sim) return;
    await fazer(() => api.restaurarMemoria(pasta, arquivo), t("Memória restaurada."));
    await recarregarProjeto();
  };

  if (!config.pasta) {
    return h(
      "div",
      { class: "coluna" },
      h("p", { class: "secao-vazia" }, t("A pasta .memoria fica fora do Git e só existe neste disco. Escolha uma pasta (de preferência sincronizada, como a do OneDrive) para o Crivo guardar uma cópia por dia.")),
      h("div", { class: "botoes" }, h("button", { class: "botao secundario pequeno", onclick: escolher }, t("Escolher a pasta…"))),
    );
  }
  return h(
    "div",
    { class: "coluna" },
    h("p", { class: "pequeno-texto quebra" }, copias.length ? t("Última: {quando}.", { quando: dataCurta(copias[0].em) }) : t("Nenhuma cópia deste projeto ainda."), " ", h("span", { class: "mono" }, config.pasta)),
    caixa(t("Uma cópia por dia, ao abrir o projeto. Vale para todos os projetos."), config.automatica, (automatica) => mudar({ automatica })),
    h(
      "div",
      { class: "botoes" },
      h("button", { class: "botao secundario pequeno", onclick: () => fazer(() => api.copiarMemoria(pasta), t("Cópia feita.")) }, t("Copiar agora")),
      h("button", { class: "botao fantasma pequeno", onclick: escolher }, t("Trocar a pasta…")),
    ),
    copias.length
      ? h(
          "details",
          null,
          h("summary", null, t("Cópias guardadas ({n})", { n: copias.length })),
          h(
            "ul",
            { class: "lista" },
            copias.map((c) =>
              h(
                "li",
                null,
                h("span", null, dataCurta(c.em), " ", h("span", { class: "pequeno-texto" }, t("{n} KB", { n: numero(Math.max(1, Math.round(c.bytes / 1024)), 0) }))),
                h("button", { class: "botao fantasma pequeno", disabled: estado.executando !== null, onclick: () => void restaurar(c.arquivo, c.em) }, t("Restaurar…")),
              ),
            ),
          ),
        )
      : null,
  );
}
