/**
 * O cartão "Ambiente de teste" dentro da task (etapas Implementar e QA):
 * quais variáveis o Desenvolvedor e o QA vão receber (só os nomes) e os dados
 * de teste. Dá para editar as variáveis só desta task (valem por cima do comum).
 */

import { abrirTask, irPara } from "../acoes.js";
import { api } from "../api.js";
import { h } from "../dom.js";
import { pastaAtual } from "../estado.js";
import type { VisaoTask } from "../tipos.js";
import { avisar, avisarErro } from "./avisos.js";
import { perguntar } from "./dialogo.js";

export function cartaoAmbienteTask(v: VisaoTask): HTMLElement {
  const id = v.task.id;

  const editarDaTask = async () => {
    try {
      const atual = await api.lerAmbiente(pastaAtual(), id);
      const texto = await perguntar({
        titulo: "Variáveis desta task",
        texto: `Valem por cima do comum.env${atual.herdadas.length ? ` (que já tem: ${atual.herdadas.join(", ")})` : ""}. Ficam em .memoria/ambiente/${id}.env, fora do Git.`,
        campo: "NOME=valor, uma por linha",
        valorInicial: atual.texto,
        multilinha: true,
        opcional: true,
        confirmar: "Salvar",
      });
      if (texto === null) return;
      const salvo = await api.salvarAmbiente(pastaAtual(), id, texto);
      avisar(salvo.erros.length ? `Salvo, com ${salvo.erros.length} linha(s) ignorada(s).` : "Variáveis da task salvas.");
      await abrirTask(id);
    } catch (erro) {
      avisarErro(erro);
    }
  };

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
    h("span", { class: "rotulo" }, "Ambiente de teste"),
    v.ambiente.length
      ? h(
          "div",
          { class: "botoes" },
          v.ambiente.map((n) =>
            h(
              "span",
              { class: `selo ${n.segredo ? "aviso" : ""}`, title: n.da_task ? "desta task" : "do comum.env" },
              `$${n.nome}${n.da_task ? " · task" : ""}`,
            ),
          ),
        )
      : h("p", { class: "vazio" }, "Nenhuma variável."),
    h(
      "p",
      { class: "pequeno-texto" },
      `O Desenvolvedor e o QA recebem os valores no terminal; o prompt leva só os nomes. ${v.dados.length} arquivo(s) de dados de teste.`,
    ),
    h(
      "div",
      { class: "botoes" },
      h("button", { class: "botao fantasma pequeno", onclick: editarDaTask }, "Variáveis desta task…"),
      h("button", { class: "botao fantasma pequeno", onclick: abrirPasta }, "Dados da task"),
      h("button", { class: "botao fantasma pequeno", onclick: () => irPara("ambiente") }, "Comum"),
    ),
  );
}
