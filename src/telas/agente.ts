/**
 * Tela de um agente: a "constituição" dele (artigos que só ele cumpre), os
 * conceitos da biblioteca que ele aplica e a prévia do prompt de sistema que ele
 * vai receber, com o tamanho de cada parte (o custo em tokens de cada escolha).
 *
 * Os artigos e os conceitos ficam em `.memoria/projeto.json` › `equipe` (por
 * projeto). O texto dos conceitos fica na biblioteca pessoal (tela Biblioteca).
 */

import { irPara, recarregarProjeto } from "../acoes/projeto.js";
import { api } from "../api.js";
import { avisar, avisarErro } from "../componentes/avisos.js";
import { formulario, guardado, redesenhar } from "../componentes/nao-salvo.js";
import { h, trocar } from "../dom.js";
import { estado, pastaAtual } from "../estado.js";
import type { Conceito, ConfigProjeto, Papel, PromptMontado, VisaoAgente } from "../tipos.js";
import { personalizar, restaurar } from "./equipe.js";
import { localDoIdioma, t, traduzir } from "../i18n.js";

/** Exemplos de artigo por papel, para o campo vazio dar uma ideia. */
const EXEMPLOS_DE_ARTIGO: Record<Papel, string> = {
  entrevistador: t("Sempre pergunte o que acontece com os dados que já existem."),
  especificador: t("Todo critério traz um exemplo com valores concretos."),
  planejador: t("Todo plano diz qual teste será escrito primeiro."),
  desenvolvedor: t("Escreva o teste antes do código e mostre-o falhando.\nSem unwrap() ou expect() fora dos testes."),
  revisor: t("Função com mais de 40 linhas é achado importante."),
  qa: t("Teste sempre os valores-limite de toda entrada numérica."),
  arquivista: t("Só proponha decisões que afetam mais de um módulo."),
  roteirista: t("Todo insert preenche as colunas de auditoria (criado_por, criado_em)."),
  harness: t("O CLAUDE.md nunca passa de 60 linhas."),
  analista: t("Todo fluxo que mexe com dinheiro tem um passo de risco."),
};

export function desenharAgente(): HTMLElement {
  const f = estado.equipe.find((x) => x.papel === estado.agente);
  if (!f || !estado.projeto) return h("div", { class: "pagina" }, h("p", { class: "vazio" }, t("Agente não encontrado.")));
  const pagina = h("div", { class: "pagina" }, h("p", { class: "vazio" }, t("Carregando…")));
  // A biblioteca e a prévia vêm do Rust; a tela aparece quando as duas chegam.
  Promise.all([api.listarBiblioteca(), api.previaPrompt(pastaAtual(), f.papel)])
    .then(([biblioteca, previa]) => {
      // Outra tela já entrou no lugar: não leva para esta o que está em edição lá.
      if (pagina.isConnected) trocar(pagina, ...conteudo(f, biblioteca.conceitos, previa));
    })
    .catch(avisarErro);
  return pagina;
}

/** Os artigos e os conceitos em edição, com o Salvar. */
interface Edicao {
  coluna: HTMLElement;
  /** De volta à tela com algo não salvo: a biblioteca pode ter mudado. */
  atualizar(biblioteca: Conceito[]): void;
}

function novaEdicao(f: VisaoAgente, chave: string, inicial: Conceito[]): Edicao {
  let biblioteca = inicial;
  const form = formulario(chave);
  // O rascunho desta tela: só vai para o projeto.json no "Salvar". Enquanto você não
  // mexe nos conceitos, valem os do projeto (a Biblioteca também os muda).
  let mexidos: string[] | null = null;
  const doProjeto = () => (estado.equipe.find((x) => x.papel === f.papel) ?? f).config;
  const lista = () => mexidos ?? doProjeto().conceitos;
  const mudarConceitos = (nova: string[]) => {
    mexidos = nova;
    form.mudou();
    desenharConceitos();
  };
  const artigos = h("textarea", {
    class: "editor",
    style: "min-height:150px",
    spellcheck: "false",
    placeholder: EXEMPLOS_DE_ARTIGO[f.papel],
    value: f.config.artigos.join("\n"),
  });
  const blocoConceitos = h("div", { class: "coluna" });
  artigos.addEventListener("input", form.mudou);

  const desenharConceitos = () => {
    const conceitos = lista();
    const disponiveis = biblioteca.filter((c) => !conceitos.includes(c.id));
    const escolha = h(
      "select",
      null,
      disponiveis.map((c) => h("option", { value: c.id }, c.titulo)),
    );
    trocar(
      blocoConceitos,
      conceitos.length
        ? h(
            "div",
            { class: "botoes" },
            conceitos.map((id) => {
              const c = biblioteca.find((x) => x.id === id);
              return h(
                "span",
                { class: `chip ${c ? "" : "faltando"}`, title: c ? c.fonte : t("não existe mais na biblioteca") },
                c ? c.titulo : id,
                h(
                  "button",
                  {
                    title: t("Tirar"),
                    "aria-label": t("Tirar {v}", { v: c?.titulo ?? id }),
                    onclick: () => mudarConceitos(conceitos.filter((x) => x !== id)),
                  },
                  t("×"),
                ),
              );
            }),
          )
        : h("p", { class: "vazio" }, t("Nenhum conceito ainda.")),
      disponiveis.length
        ? h(
            "div",
            { class: "botoes" },
            escolha,
            h(
              "button",
              {
                class: "botao secundario pequeno",
                onclick: () => {
                  if (escolha.value) mudarConceitos([...conceitos, escolha.value]);
                },
              },
              t("Adicionar"),
            ),
          )
        : h(
            "p",
            { class: "pequeno-texto" },
            biblioteca.length ? t("Todos os conceitos da biblioteca já estão aqui. ") : t("Sua biblioteca está vazia. "),
            h("a", { href: "#", onclick: (e: Event) => (e.preventDefault(), irPara("biblioteca")) }, t("Abrir a biblioteca")),
            biblioteca.length ? "" : t(" (há exemplos de TDD, AAA, valores-limite…)."),
          ),
    );
  };

  const salvar = async () => {
    const projeto = estado.projeto;
    if (!projeto) return;
    const config: ConfigProjeto = structuredClone(projeto.config);
    config.equipe[f.papel] = {
      ...doProjeto(),
      artigos: artigos.value.split("\n").map((l) => l.trim()).filter(Boolean),
      conceitos: lista(),
    };
    try {
      await form.gravar(() => api.salvarConfig(pastaAtual(), config));
      await recarregarProjeto();
      // recarregarProjeto redesenha a tela; a prévia nova vem com ela.
      avisar(t("Constituição do {nome} salva.", { nome: traduzir(f.nome) }));
    } catch (erro) {
      avisarErro(erro);
    }
  };

  desenharConceitos();
  const coluna = h(
    "div",
    { class: "coluna" },
    h(
      "section",
      { class: "cartao" },
      h("div", { class: "cartao-topo" }, h("h2", null, t("Constituição do {nome}", { nome: traduzir(f.nome) })), form.situacao),
      h(
        "p",
        { class: "suave-texto" },
        t("Regras que só ele cumpre, um artigo por linha. Valem depois da Constituição do projeto e antes da skill. Bom lugar para o que você decidiu exigir dele."),
      ),
      artigos,
    ),
    h(
      "section",
      { class: "cartao" },
      h("h2", null, t("Conceitos que aplica")),
      h(
        "p",
        { class: "suave-texto" },
        t("Da sua biblioteca pessoal: o que você estudou (TDD, padrões de teste, revisão…), escrito como instrução. O texto de cada um vai no prompt dele."),
      ),
      blocoConceitos,
    ),
    h(
      "div",
      { class: "botoes" },
      h("button", { class: "botao primario", onclick: salvar }, t("Salvar")),
      h("button", { class: "botao fantasma", onclick: () => irPara("equipe") }, t("Voltar para a equipe")),
    ),
  );
  const edicao: Edicao = {
    coluna,
    atualizar(nova) {
      biblioteca = nova;
      desenharConceitos();
    },
  };
  form.prender(coluna, edicao);
  return edicao;
}

function conteudo(f: VisaoAgente, biblioteca: Conceito[], previa: PromptMontado): HTMLElement[] {
  const chave = `agente/${pastaAtual()}/${f.papel}`;
  const emEdicao = guardado<Edicao>(chave);
  emEdicao?.atualizar(biblioteca);
  const { coluna } = emEdicao ?? novaEdicao(f, chave, biblioteca);

  return [
    h(
      "header",
      { class: "cabecalho" },
      h("span", { class: "rotulo" }, t("Agente")),
      h("h1", null, traduzir(f.nome)),
      h("p", { class: "suave-texto" }, traduzir(f.descricao)),
      h(
        "div",
        { class: "meta" },
        h("span", { class: "mono" }, f.ferramentas.join(" · ")),
        h("span", null, f.edita_codigo ? t("edita código") : t("só lê")),
        h("span", null, f.config.modelo),
      ),
    ),
    h(
      "div",
      { class: "grade-task" },
      coluna,
      h(
        "aside",
        { class: "coluna coluna-lateral" },
        cartaoPrevia(previa),
        h(
          "section",
          { class: "cartao" },
          h("span", { class: "rotulo" }, t("Skill")),
          h("p", { class: "pequeno-texto" }, f.skill_personalizada ? t("Personalizada: {arquivo_skill}", { arquivo_skill: f.arquivo_skill }) : t("Padrão do app.")),
          h(
            "div",
            { class: "botoes" },
            h("button", { class: "botao fantasma pequeno", onclick: () => void personalizar(f.papel).then(redesenhar) }, f.skill_personalizada ? t("Editar skill") : t("Personalizar skill")),
            f.skill_personalizada ? h("button", { class: "botao fantasma pequeno", onclick: () => void restaurar(f.papel).then(redesenhar) }, t("Voltar ao padrão")) : null,
          ),
        ),
      ),
    ),
  ];
}

/** O tamanho de cada parte do prompt de sistema e o texto completo. */
function cartaoPrevia(p: PromptMontado): HTMLElement {
  const maior = Math.max(1, ...p.partes.map((x) => x.tokens));
  return h(
    "section",
    { class: "cartao" },
    h("div", { class: "cartao-topo" }, h("span", { class: "rotulo" }, t("Prompt de sistema")), h("span", { class: "pequeno-texto" }, t("~{v} tokens", { v: p.tokens.toLocaleString(localDoIdioma()) }))),
    h(
      "ul",
      { class: "partes-prompt" },
      p.partes.map((parte) =>
        h(
          "li",
          null,
          h("span", null, traduzir(parte.nome)),
          h("span", { class: "pequeno-texto" }, `~${parte.tokens.toLocaleString(localDoIdioma())}`),
          h("span", { class: "barra" }, h("span", { style: `width:${Math.round((parte.tokens / maior) * 100)}%` })),
        ),
      ),
    ),
    p.conceitos_faltando.length
      ? h("p", { class: "pequeno-texto", style: "color:var(--erro)" }, t("Não existem mais na biblioteca (ficam de fora): {v}.", { v: p.conceitos_faltando.join(", ") }))
      : null,
    h(
      "p",
      { class: "pequeno-texto" },
      t("Vai em toda execução dele. Depois da primeira, o Claude lê do cache (mais barato), mas ainda ocupa contexto: prefira conceitos curtos."),
    ),
    h("details", null, h("summary", null, t("Ver o prompt completo")), h("pre", { class: "saida", style: "margin-top:8px;max-height:420px" }, p.texto)),
  );
}
