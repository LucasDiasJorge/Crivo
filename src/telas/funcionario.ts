/**
 * Tela de um funcionário: a "constituição" dele (artigos que só ele cumpre), os
 * conceitos da biblioteca que ele aplica e a prévia do prompt de sistema que ele
 * vai receber, com o tamanho de cada parte (o custo em tokens de cada escolha).
 *
 * Os artigos e os conceitos ficam em `.memoria/projeto.json` › `equipe` (por
 * projeto). O texto dos conceitos fica na biblioteca pessoal (tela Biblioteca).
 */

import { irPara, recarregarProjeto } from "../acoes.js";
import { api } from "../api.js";
import { avisar, avisarErro } from "../componentes/avisos.js";
import { h, trocar } from "../dom.js";
import { estado, pastaAtual } from "../estado.js";
import type { Conceito, ConfigProjeto, Papel, PromptMontado, VisaoFuncionario } from "../tipos.js";
import { personalizar, restaurar } from "./equipe.js";

/** Exemplos de artigo por papel, para o campo vazio dar uma ideia. */
const EXEMPLOS_DE_ARTIGO: Record<Papel, string> = {
  especificador: "Todo critério traz um exemplo com valores concretos.",
  planejador: "Todo plano diz qual teste será escrito primeiro.",
  desenvolvedor: "Escreva o teste antes do código e mostre-o falhando.\nSem unwrap() ou expect() fora dos testes.",
  revisor: "Função com mais de 40 linhas é achado importante.",
  qa: "Teste sempre os valores-limite de toda entrada numérica.",
  arquivista: "Só proponha decisões que afetam mais de um módulo.",
  harness: "O CLAUDE.md nunca passa de 60 linhas.",
  analista: "Todo fluxo que mexe com dinheiro tem um passo de risco.",
};

export function desenharFuncionario(): HTMLElement {
  const f = estado.equipe.find((x) => x.papel === estado.funcionario);
  if (!f || !estado.projeto) return h("div", { class: "pagina" }, h("p", { class: "vazio" }, "Funcionário não encontrado."));
  const pagina = h("div", { class: "pagina" }, h("p", { class: "vazio" }, "Carregando…"));
  // A biblioteca e a prévia vêm do Rust; a tela aparece quando as duas chegam.
  Promise.all([api.listarBiblioteca(), api.previaPrompt(pastaAtual(), f.papel)])
    .then(([biblioteca, previa]) => trocar(pagina, ...conteudo(f, biblioteca.conceitos, previa)))
    .catch(avisarErro);
  return pagina;
}

function conteudo(f: VisaoFuncionario, biblioteca: Conceito[], previaInicial: PromptMontado): HTMLElement[] {
  // O rascunho desta tela: só vai para o projeto.json no "Salvar".
  let conceitos = [...f.config.conceitos];
  const artigos = h("textarea", {
    class: "editor",
    style: "min-height:150px",
    spellcheck: "false",
    placeholder: EXEMPLOS_DE_ARTIGO[f.papel],
    value: f.config.artigos.join("\n"),
  });
  const situacao = h("span", { class: "pequeno-texto" });
  const blocoConceitos = h("div", { class: "coluna" });
  const blocoPrevia = h("div");
  artigos.addEventListener("input", () => (situacao.textContent = "não salvo"));

  const desenharConceitos = () => {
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
                { class: `chip ${c ? "" : "faltando"}`, title: c ? c.fonte : "não existe mais na biblioteca" },
                c ? c.titulo : id,
                h(
                  "button",
                  {
                    title: "Tirar",
                    "aria-label": `Tirar ${c?.titulo ?? id}`,
                    onclick: () => {
                      conceitos = conceitos.filter((x) => x !== id);
                      situacao.textContent = "não salvo";
                      desenharConceitos();
                    },
                  },
                  "×",
                ),
              );
            }),
          )
        : h("p", { class: "vazio" }, "Nenhum conceito ainda."),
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
                  if (!escolha.value) return;
                  conceitos = [...conceitos, escolha.value];
                  situacao.textContent = "não salvo";
                  desenharConceitos();
                },
              },
              "Adicionar",
            ),
          )
        : h(
            "p",
            { class: "pequeno-texto" },
            biblioteca.length ? "Todos os conceitos da biblioteca já estão aqui. " : "Sua biblioteca está vazia. ",
            h("a", { href: "#", onclick: (e: Event) => (e.preventDefault(), irPara("biblioteca")) }, "Abrir a biblioteca"),
            biblioteca.length ? "" : " (há exemplos de TDD, AAA, valores-limite…).",
          ),
    );
  };

  const salvar = async () => {
    const projeto = estado.projeto;
    if (!projeto) return;
    const config: ConfigProjeto = structuredClone(projeto.config);
    config.equipe[f.papel] = {
      ...f.config,
      artigos: artigos.value.split("\n").map((l) => l.trim()).filter(Boolean),
      conceitos,
    };
    try {
      await api.salvarConfig(pastaAtual(), config);
      await recarregarProjeto();
      // recarregarProjeto redesenha a tela; a prévia nova vem com ela.
      avisar(`Constituição do ${f.nome} salva.`);
    } catch (erro) {
      avisarErro(erro);
    }
  };

  desenharConceitos();
  trocar(blocoPrevia, cartaoPrevia(previaInicial));

  return [
    h(
      "header",
      { class: "cabecalho" },
      h("span", { class: "rotulo" }, "Funcionário"),
      h("h1", null, f.nome),
      h("p", { class: "suave-texto" }, f.descricao),
      h(
        "div",
        { class: "meta" },
        h("span", { class: "mono" }, f.ferramentas.join(" · ")),
        h("span", null, f.edita_codigo ? "edita código" : "só lê"),
        h("span", null, f.config.modelo),
      ),
    ),
    h(
      "div",
      { class: "grade-task" },
      h(
        "div",
        { class: "coluna" },
        h(
          "section",
          { class: "cartao" },
          h("div", { class: "cartao-topo" }, h("h2", null, `Constituição do ${f.nome}`), situacao),
          h(
            "p",
            { class: "suave-texto" },
            "Regras que só ele cumpre, um artigo por linha. Valem depois da Constituição do projeto e antes da skill. Bom lugar para o que você decidiu exigir dele.",
          ),
          artigos,
        ),
        h(
          "section",
          { class: "cartao" },
          h("h2", null, "Conceitos que aplica"),
          h(
            "p",
            { class: "suave-texto" },
            "Da sua biblioteca pessoal: o que você estudou (TDD, padrões de teste, revisão…), escrito como instrução. O texto de cada um vai no prompt dele.",
          ),
          blocoConceitos,
        ),
        h(
          "div",
          { class: "botoes" },
          h("button", { class: "botao primario", onclick: salvar }, "Salvar"),
          h("button", { class: "botao fantasma", onclick: () => irPara("equipe") }, "Voltar para a equipe"),
        ),
      ),
      h(
        "aside",
        { class: "coluna coluna-lateral" },
        blocoPrevia,
        h(
          "section",
          { class: "cartao" },
          h("span", { class: "rotulo" }, "Skill"),
          h("p", { class: "pequeno-texto" }, f.skill_personalizada ? `Personalizada: ${f.arquivo_skill}` : "Padrão do app."),
          h(
            "div",
            { class: "botoes" },
            h("button", { class: "botao fantasma pequeno", onclick: () => personalizar(f.papel) }, f.skill_personalizada ? "Editar skill" : "Personalizar skill"),
            f.skill_personalizada ? h("button", { class: "botao fantasma pequeno", onclick: () => restaurar(f.papel) }, "Voltar ao padrão") : null,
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
    h("div", { class: "cartao-topo" }, h("span", { class: "rotulo" }, "Prompt de sistema"), h("span", { class: "pequeno-texto" }, `~${p.tokens.toLocaleString("pt-BR")} tokens`)),
    h(
      "ul",
      { class: "partes-prompt" },
      p.partes.map((parte) =>
        h(
          "li",
          null,
          h("span", null, parte.nome),
          h("span", { class: "pequeno-texto" }, `~${parte.tokens.toLocaleString("pt-BR")}`),
          h("span", { class: "barra" }, h("span", { style: `width:${Math.round((parte.tokens / maior) * 100)}%` })),
        ),
      ),
    ),
    p.conceitos_faltando.length
      ? h("p", { class: "pequeno-texto", style: "color:var(--erro)" }, `Não existem mais na biblioteca (ficam de fora): ${p.conceitos_faltando.join(", ")}.`)
      : null,
    h(
      "p",
      { class: "pequeno-texto" },
      "Vai em toda execução dele. Depois da primeira, o Claude lê do cache (mais barato), mas ainda ocupa contexto: prefira conceitos curtos.",
    ),
    h("details", null, h("summary", null, "Ver o prompt completo"), h("pre", { class: "saida", style: "margin-top:8px;max-height:420px" }, p.texto)),
  );
}
