/**
 * O cartão "Ambiente de teste" dentro da task (etapas Implementar e QA):
 * quais variáveis o Desenvolvedor e o QA vão receber (só os nomes) e os dados
 * de teste. Dá para editar as variáveis só desta task (valem por cima do comum).
 */

import { irPara } from "../acoes/projeto.js";
import { abrirTask } from "../acoes/task.js";
import { api } from "../api.js";
import { h } from "../dom.js";
import { pastaAtual } from "../estado.js";
import type { VisaoTask } from "../tipos.js";
import { avisar, avisarErro } from "./avisos.js";
import { perguntar } from "./dialogo.js";
import { t } from "../i18n.js";

/** Edita as variáveis só desta task. `faltam`: nomes que já entram na lista, para preencher. */
export async function editarVariaveisDaTask(v: VisaoTask, faltam: string[] = []): Promise<void> {
  const id = v.task.id;
  try {
    const atual = await api.lerAmbiente(pastaAtual(), id);
    const texto = await perguntar({
      titulo: t("Variáveis desta task"),
      texto: t("Valem por cima do comum.env{v}. Ficam em .memoria/ambiente/{id}.env, fora do Git.", { v: atual.herdadas.length ? t(" (que já tem: {v})", { v: atual.herdadas.join(", ") }) : "", id }),
      campo: t("NOME=valor, uma por linha"),
      valorInicial: [atual.texto.trimEnd(), ...faltam.map((n) => `${n}=`)].filter(Boolean).join("\n"),
      multilinha: true,
      opcional: true,
      confirmar: t("Salvar"),
    });
    if (texto === null) return;
    const salvo = await api.salvarAmbiente(pastaAtual(), id, texto);
    avisar(salvo.erros.length ? t("Salvo, com {length} linha(s) ignorada(s).", { length: salvo.erros.length }) : t("Variáveis da task salvas."));
    await abrirTask(id);
  } catch (erro) {
    avisarErro(erro);
  }
}

export function cartaoAmbienteTask(v: VisaoTask): HTMLElement {
  const id = v.task.id;

  const abrirPasta = async () => {
    try {
      await api.abrirPastaDados(pastaAtual(), id);
    } catch (erro) {
      avisarErro(erro);
    }
  };

  return h(
    "section",
    { class: "cartao" },
    h("span", { class: "rotulo" }, t("Ambiente de teste")),
    v.ambiente.length
      ? h(
          "div",
          { class: "botoes" },
          v.ambiente.map((n) =>
            h(
              "span",
              { class: `selo ${n.segredo ? "aviso" : ""}`, title: n.da_task ? t("desta task") : t("do comum.env") },
              `$${n.nome}${n.da_task ? t(" · task") : ""}`,
            ),
          ),
        )
      : h("p", { class: "vazio" }, t("Nenhuma variável.")),
    h(
      "p",
      { class: "pequeno-texto" },
      t("O Desenvolvedor e o QA recebem os valores no terminal; o prompt leva só os nomes. {length} arquivo(s) de dados de teste.", { length: v.dados.length }),
    ),
    h(
      "div",
      { class: "botoes" },
      h("button", { class: "botao fantasma pequeno", onclick: () => editarVariaveisDaTask(v) }, t("Variáveis desta task…")),
      h("button", { class: "botao fantasma pequeno", onclick: abrirPasta }, t("Dados da task")),
      h("button", { class: "botao fantasma pequeno", onclick: () => irPara("ambiente") }, t("Comum")),
    ),
  );
}
