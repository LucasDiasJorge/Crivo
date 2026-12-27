/**
 * Os critérios de aceite em Especificar: a lista que o app reconheceu na spec, o
 * formulário "Dado, quando, então" com o tipo de prova e a divisão da task em partes.
 *
 * Tudo vira texto no spec.md (o Rust escreve a linha): a spec continua sendo o arquivo.
 */

import { dividirTask, gravarCriterio } from "../acoes.js";
import { h, porId, trocar } from "../dom.js";
import { estado } from "../estado.js";
import type { Criterio, CriterioEmCampos, ParteDaTask, Prova, VisaoTask } from "../tipos.js";
import { NOME_PROVA } from "../tipos.js";
import { avisar } from "./avisos.js";
import { t } from "../i18n.js";

/** Uma task com tantos critérios assim costuma render mais dividida. */
const MUITOS = 7;

export function cartaoCriterios(v: VisaoTask): HTMLElement {
  const editavel = v !== estado.etapaVista && v.task.etapa === "especificar" && estado.executando === null;
  return h(
    "section",
    { class: "cartao suave", id: "cartao-criterios" },
    h("span", { class: "rotulo" }, t("Critérios reconhecidos ({length})", { length: v.criterios.length })),
    v.criterios.length
      ? h(
          "ul",
          { class: "lista lista-criterios" },
          v.criterios.map((c) =>
            h(
              "li",
              null,
              h(
                "span",
                null,
                h("strong", null, c.id),
                " ",
                c.prova && c.prova !== "livre" ? [h("span", { class: "selo destaque" }, NOME_PROVA[c.prova]), " "] : null,
                c.texto || h("span", { class: "vazio" }, t("sem texto")),
              ),
              editavel ? h("button", { class: "botao fantasma pequeno", "aria-label": t("Editar {id} em campos", { id: c.id }), onclick: () => abrirCampos(c) }, t("Editar")) : null,
            ),
          ),
        )
      : h("p", { class: "vazio" }, t("Nenhum ainda.")),
    v.criterios.length >= MUITOS && editavel ? h("p", { class: "pequeno-texto" }, t("São muitos critérios para uma entrega só: dividir deixa cada revisão e cada QA menores.")) : null,
    editavel
      ? h(
          "div",
          { class: "botoes" },
          h("button", { class: "botao secundario pequeno", onclick: () => abrirCampos(null) }, t("+ Critério em campos")),
          v.criterios.length > 1 ? h("button", { class: "botao fantasma pequeno", onclick: () => abrirDivisao(v) }, t("Dividir a task…")) : null,
        )
      : null,
  );
}

/**
 * Separa "Dado X, quando Y, então Z". O que não estiver nesse formato vai inteiro
 * para o "então", que é onde está o resultado esperado.
 */
function emCampos(c: Criterio | null): CriterioEmCampos {
  const texto = c?.texto ?? "";
  const partes = /^dad[oa]s?\s+(?:que\s+)?(.*?),?\s+quando\s+(.*?),?\s+ent[ãa]o\s+(.*?)\.?$/i.exec(texto);
  return { dado: partes?.[1] ?? "", quando: partes?.[2] ?? "", entao: partes?.[3] ?? texto, prova: c?.prova ?? "livre" };
}

const O_QUE_A_PROVA_FAZ: Record<Prova, string> = {
  livre: t("O QA escolhe o jeito mais direto de provar."),
  comando: t("O QA roda um comando (ou os testes do projeto) e confere a saída."),
  http: t("O QA faz a requisição e confere o status e o corpo da resposta."),
  tela: t("O QA confere na tela, no navegador, e guarda um print. Precisa do navegador ligado em Equipe."),
  playwright: t("O QA escreve um teste do Playwright, e o app roda. O projeto precisa ter o Playwright instalado."),
};

/** O formulário de um critério: novo (`null`) ou um que já está na spec. */
function abrirCampos(c: Criterio | null): void {
  const dialogo = porId<HTMLDialogElement>("dialogo");
  const campos = emCampos(c);
  const campo = (rotulo: string, chave: "dado" | "quando" | "entao", dica: string) =>
    h(
      "label",
      { class: "campo" },
      h("span", null, rotulo),
      h("textarea", { rows: 2, required: true, value: campos[chave], placeholder: dica, oninput: (e: Event) => (campos[chave] = (e.target as HTMLTextAreaElement).value) }),
    );
  const explicacao = h("p", { class: "pequeno-texto" }, O_QUE_A_PROVA_FAZ[campos.prova]);
  const prova = h(
    "select",
    {
      onchange: (e: Event) => {
        campos.prova = (e.target as HTMLSelectElement).value as Prova;
        trocar(explicacao, O_QUE_A_PROVA_FAZ[campos.prova]);
      },
    },
    Object.entries(NOME_PROVA).map(([valor, nome]) => h("option", { value: valor, selected: valor === campos.prova }, nome)),
  );
  const salvar = async () => {
    if (await gravarCriterio(c?.id ?? "", campos)) dialogo.close();
  };
  trocar(
    dialogo,
    h(
      "form",
      { method: "dialog", onsubmit: (e: Event) => (e.preventDefault(), void salvar()) },
      h("h2", null, c ? t("Critério {id}", { id: c.id }) : t("Novo critério")),
      campo(t("Dado"), "dado", t("um cliente com o carrinho vazio")),
      campo(t("Quando"), "quando", t("ele abre o checkout")),
      campo(t("Então"), "entao", t("vê a mensagem \"Seu carrinho está vazio\"")),
      h("label", { class: "campo" }, h("span", null, t("Como provar")), prova),
      explicacao,
      h(
        "div",
        { class: "botoes", style: "justify-content:flex-end" },
        h("button", { type: "button", class: "botao secundario", onclick: () => dialogo.close() }, t("Cancelar")),
        h("button", { type: "submit", class: "botao primario" }, c ? t("Salvar") : t("Adicionar")),
      ),
    ),
  );
  dialogo.showModal();
}

/** Reparte os critérios em tasks menores, em ordem. Sem IA: você escolhe quem vai para onde. */
function abrirDivisao(v: VisaoTask): void {
  const dialogo = porId<HTMLDialogElement>("dialogo");
  // Um começo razoável: a metade de cima continua aqui.
  const meio = Math.ceil(v.criterios.length / 2);
  const parteDe = new Map(v.criterios.map((c, i) => [c.id, i < meio ? 0 : 1]));
  const titulos = [v.task.titulo, ""];
  const corpo = h("div", { class: "coluna" });

  const desenhar = () => {
    trocar(
      corpo,
      h(
        "div",
        { class: "coluna" },
        titulos.map((titulo, i) =>
          h(
            "label",
            { class: "campo" },
            h("span", null, i === 0 ? t("Parte 1 (continua nesta task)") : t("Parte {n}", { n: i + 1 })),
            h("input", { type: "text", value: titulo, disabled: i === 0, placeholder: t("Título da task nova"), oninput: (e: Event) => (titulos[i] = (e.target as HTMLInputElement).value) }),
          ),
        ),
        h(
          "div",
          { class: "botoes" },
          titulos.length < v.criterios.length ? h("button", { type: "button", class: "botao fantasma pequeno", onclick: () => (titulos.push(""), desenhar()) }, t("+ parte")) : null,
          titulos.length > 2
            ? h(
                "button",
                {
                  type: "button",
                  class: "botao fantasma pequeno",
                  onclick: () => {
                    titulos.pop();
                    for (const [id, parte] of parteDe) if (parte >= titulos.length) parteDe.set(id, titulos.length - 1);
                    desenhar();
                  },
                },
                t("Tirar a última"),
              )
            : null,
        ),
      ),
      h(
        "ul",
        { class: "lista lista-criterios" },
        v.criterios.map((c) =>
          h(
            "li",
            null,
            h("span", null, h("strong", null, c.id), " ", c.texto),
            h(
              "select",
              { "aria-label": t("Em que parte fica {id}", { id: c.id }), onchange: (e: Event) => void parteDe.set(c.id, Number((e.target as HTMLSelectElement).value)) },
              titulos.map((_, i) => h("option", { value: String(i), selected: parteDe.get(c.id) === i }, t("Parte {n}", { n: i + 1 }))),
            ),
          ),
        ),
      ),
    );
  };

  const dividir = async () => {
    const partes: ParteDaTask[] = titulos.map((titulo, i) => ({ titulo, criterios: v.criterios.filter((c) => parteDe.get(c.id) === i).map((c) => c.id) }));
    if (await dividirTask(partes)) {
      dialogo.close();
      avisar(t("Task dividida em {n}. As outras partes já estão na lista.", { n: partes.length }));
    }
  };
  desenhar();
  trocar(
    dialogo,
    h(
      "form",
      { method: "dialog", onsubmit: (e: Event) => (e.preventDefault(), void dividir()) },
      h("h2", null, t("Dividir a task")),
      h("p", { class: "suave-texto" }, t("Cada parte vira uma task com a mesma spec e só os critérios dela. Uma parte só vai para o código quando a anterior terminar.")),
      corpo,
      h(
        "div",
        { class: "botoes", style: "justify-content:flex-end" },
        h("button", { type: "button", class: "botao secundario", onclick: () => dialogo.close() }, t("Cancelar")),
        h("button", { type: "submit", class: "botao primario" }, t("Dividir")),
      ),
    ),
  );
  dialogo.showModal();
}
