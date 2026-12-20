/**
 * Harness e regras de negócio: os dois funcionários que trabalham no projeto,
 * fora das tasks (o lado do Rust é analises.rs).
 *
 * - Engenheiro de harness: propõe CLAUDE.md, permissões do Claude Code,
 *   arquivos protegidos e o comando de teste, com o baseline rodado de verdade.
 *   Você marca o que aplicar (nada muda sem o clique).
 * - Analista de negócio: mapeia os fluxos e as regras de cada etapa e gera
 *   `.memoria/regras-de-negocio.html`. As regras passam a ir para o
 *   Especificador, o Planejador, o Revisor e o QA.
 *
 * As execuções usam o mesmo painel de progresso (e o mesmo "Parar") das tasks.
 */

import { abrirArquivo, abrirFuncionario, recarregarProjeto } from "../acoes.js";
import { api } from "../api.js";
import { avisar, avisarErro } from "../componentes/avisos.js";
import { perguntar } from "../componentes/dialogo.js";
import { abrirPainel, fecharPainel } from "../componentes/execucao.js";
import { renderizarMarkdown } from "../markdown.js";
import { custo, dataCurta, duracao, h, tokens, trocar } from "../dom.js";
import { estado, pastaAtual } from "../estado.js";
import type {
  Analise,
  HarnessSalvo,
  PartesHarness,
  ResumoRegras,
  VisaoAnalises,
} from "../tipos.js";

export function desenharAnalises(): HTMLElement {
  const pagina = h(
    "div",
    { class: "pagina" },
    h("p", { class: "vazio" }, "Carregando…"),
  );
  if (!estado.projeto?.preparado) {
    trocar(
      pagina,
      h(
        "p",
        { class: "vazio" },
        "Prepare o projeto primeiro (Visão do projeto).",
      ),
    );
    return pagina;
  }
  const desenhar = (v: VisaoAnalises) =>
    trocar(pagina, ...conteudo(v, desenhar));
  api.lerAnalises(pastaAtual()).then(desenhar).catch(avisarErro);
  return pagina;
}

function conteudo(
  v: VisaoAnalises,
  desenhar: (v: VisaoAnalises) => void,
): HTMLElement[] {
  /** Pergunta um foco opcional e roda a análise com o painel de progresso. */
  const rodar = async (analise: Analise, nome: string) => {
    const instrucao = await perguntar({
      titulo: `Rodar o ${nome}`,
      texto: "Deixe vazio para o projeto inteiro, ou diga um foco.",
      campo: "Foco (opcional)",
      valorInicial: "",
      confirmar: "Rodar",
      opcional: true,
    });
    if (instrucao === null) return;
    abrirPainel(nome);
    try {
      desenhar(await api.executarAnalise(pastaAtual(), analise, instrucao));
      avisar(`${nome}: pronto.`);
    } catch (erro) {
      avisarErro(erro);
    } finally {
      fecharPainel();
    }
  };

  return [
    h(
      "header",
      { class: "cabecalho" },
      h("span", { class: "rotulo" }, "Projeto"),
      h("h1", null, "Harness e regras de negócio"),
      h(
        "p",
        { class: "suave-texto" },
        "Dois funcionários que olham o projeto inteiro, fora das tasks. Rode quando o projeto mudar bastante: o resultado fica na .memoria e serve de contexto para todas as tasks.",
      ),
    ),
    // Uma coluna (com espaço entre os cartões), como nas outras telas.
    h(
      "div",
      { class: "coluna" },
      cartaoHarness(
        v.harness,
        () => rodar("harness", "Engenheiro de harness"),
        desenhar,
      ),
      cartaoRegras(v.regras, () =>
        rodar("regras_de_negocio", "Analista de negócio"),
      ),
    ),
  ];
}

/** Linha "quando · ferramenta · custo · tokens · duração" de uma execução. */
function linhaRegistro(r: HarnessSalvo["registro"]): HTMLElement {
  return h(
    "span",
    { class: "pequeno-texto" },
    [
      dataCurta(r.em),
      r.modelo,
      custo(r.custo_usd),
      `${tokens(r.tokens)} tokens`,
      duracao(r.duracao_ms),
    ].join(" · "),
  );
}

// --- Harness ------------------------------------------------------------------------

function cartaoHarness(
  salvo: HarnessSalvo | null,
  rodar: () => void,
  desenhar: (v: VisaoAnalises) => void,
): HTMLElement {
  const topo = h(
    "div",
    { class: "cartao-topo" },
    h("h2", null, "Harness do projeto"),
    h(
      "div",
      { class: "botoes" },
      h(
        "button",
        {
          class: "botao fantasma pequeno",
          onclick: () => abrirFuncionario("harness"),
        },
        "Ajustar funcionário",
      ),
      h(
        "button",
        { class: `botao ${salvo ? "secundario" : "primario"}`, onclick: rodar },
        salvo ? "Gerar de novo" : "Gerar harness",
      ),
    ),
  );
  const explicacao = h(
    "p",
    { class: "suave-texto" },
    "O que a IA precisa para trabalhar no projeto sem redescobrir o básico: CLAUDE.md, permissões do Claude Code, arquivos protegidos e os comandos de build e teste, rodados de verdade.",
  );
  if (!salvo) return h("section", { class: "cartao" }, topo, explicacao);

  const p = salvo.proposta;
  const partes: PartesHarness = {
    claude_md: true,
    permissoes: true,
    comando_teste: !!p.comandos.testar,
    protegidos: p.protegidos.length > 0,
  };
  const marcar = (
    chave: keyof PartesHarness,
    rotulo: string,
    detalhe: string,
    habilitado: boolean,
  ) =>
    h(
      "label",
      { class: "opcao" },
      h("input", {
        type: "checkbox",
        checked: partes[chave] && habilitado,
        disabled: !habilitado,
        onchange: (e: Event) =>
          (partes[chave] = (e.target as HTMLInputElement).checked),
      }),
      h(
        "span",
        null,
        h("strong", null, rotulo),
        h("span", { class: "pequeno-texto" }, ` ${detalhe}`),
      ),
    );
  const aplicar = async () => {
    try {
      const mudou = await api.aplicarHarness(pastaAtual(), partes);
      avisar(`Aplicado: ${mudou.join(", ")}.`);
      await recarregarProjeto();
      desenhar(await api.lerAnalises(pastaAtual()));
    } catch (erro) {
      avisarErro(erro);
    }
  };

  const claudeMd = h(
    "details",
    null,
    h("summary", null, "Ver o CLAUDE.md proposto"),
    h("div", { class: "markdown" }, renderizarMarkdown(p.claude_md)),
  );

  return h(
    "section",
    { class: "cartao" },
    topo,
    h("p", null, p.resumo),
    h("div", { class: "pequeno-texto" }, `Stack: ${p.stack}`),
    linhaRegistro(salvo.registro),
    salvo.aplicado_em
      ? h(
          "p",
          { class: "selo ok", style: "align-self:flex-start" },
          `Aplicado em ${dataCurta(salvo.aplicado_em)}: ${salvo.aplicado.join(", ")}`,
        )
      : null,

    h("h3", null, "Baseline"),
    h(
      "div",
      { class: "tabela-envoltorio" },
      h(
        "table",
        { class: "tabela" },
        h(
          "thead",
          null,
          h(
            "tr",
            null,
            h("th", null, "Comando"),
            h("th", null, "Resultado"),
            h("th", null, "Evidência"),
          ),
        ),
        h(
          "tbody",
          null,
          p.baseline.map((b) =>
            h(
              "tr",
              null,
              h("td", { class: "mono" }, b.comando),
              h(
                "td",
                null,
                h(
                  "span",
                  {
                    class: `selo ${b.resultado === "passou" ? "ok" : b.resultado === "falhou" ? "erro" : "aviso"}`,
                  },
                  b.resultado.replace("_", " "),
                ),
              ),
              h("td", null, b.evidencia),
            ),
          ),
        ),
      ),
    ),
    p.observacoes.length
      ? h(
          "ul",
          { class: "lista-simples" },
          p.observacoes.map((o) => h("li", null, o)),
        )
      : null,

    h("h3", null, "Aplicar"),
    marcar(
      "claude_md",
      "CLAUDE.md",
      "substitui o da raiz do projeto",
      !!p.claude_md.trim(),
    ),
    claudeMd,
    marcar(
      "permissoes",
      ".claude/settings.json",
      `permitir ${p.permissoes.permitir.length} · negar ${p.permissoes.negar.length} (junta com o que já existe)`,
      p.permissoes.permitir.length + p.permissoes.negar.length > 0,
    ),
    marcar(
      "comando_teste",
      "Comando de teste",
      p.comandos.testar
        ? `\`${p.comandos.testar}\` no projeto.json`
        : "não encontrado",
      !!p.comandos.testar,
    ),
    marcar(
      "protegidos",
      "Arquivos protegidos",
      p.protegidos.join(", ") || "nenhum",
      p.protegidos.length > 0,
    ),
    h(
      "div",
      { class: "botoes" },
      h(
        "button",
        { class: "botao primario", onclick: aplicar },
        "Aplicar o que está marcado",
      ),
    ),
  );
}

// --- Regras de negócio --------------------------------------------------------------

function cartaoRegras(r: ResumoRegras | null, rodar: () => void): HTMLElement {
  const topo = h(
    "div",
    { class: "cartao-topo" },
    h("h2", null, "Regras de negócio e fluxos"),
    h(
      "div",
      { class: "botoes" },
      h(
        "button",
        {
          class: "botao fantasma pequeno",
          onclick: () => abrirFuncionario("analista"),
        },
        "Ajustar funcionário",
      ),
      h(
        "button",
        { class: `botao ${r ? "secundario" : "primario"}`, onclick: rodar },
        r ? "Gerar de novo" : "Gerar relatório",
      ),
    ),
  );
  const explicacao = h(
    "p",
    { class: "suave-texto" },
    "Os fluxos principais do código, com fluxograma, as regras de negócio de cada etapa, riscos e pontos positivos, num HTML para ler e compartilhar. As regras passam a ir para o Especificador, o Planejador, o Revisor e o QA.",
  );
  if (!r) return h("section", { class: "cartao" }, topo, explicacao);
  const abrir = async () => {
    try {
      await api.abrirRelatorio(pastaAtual());
    } catch (erro) {
      avisarErro(erro);
    }
  };
  return h(
    "section",
    { class: "cartao" },
    topo,
    h("p", null, h("strong", null, r.titulo)),
    h(
      "div",
      { class: "numeros" },
      numero(r.fluxos, "fluxos"),
      numero(r.regras, "regras"),
      numero(r.atencao_alta, "riscos altos"),
    ),
    h("span", { class: "pequeno-texto" }, `gerado ${dataCurta(r.em)}`),
    h(
      "div",
      { class: "botoes" },
      h(
        "button",
        { class: "botao primario", onclick: abrir },
        "Abrir o relatório",
      ),
      h(
        "button",
        {
          class: "botao fantasma",
          onclick: () => abrirArquivo(".memoria/regras-de-negocio.json"),
        },
        "Ver o JSON",
      ),
    ),
  );
}

function numero(valor: number, rotulo: string): HTMLElement {
  return h(
    "div",
    null,
    h("strong", null, String(valor)),
    h("span", { class: "pequeno-texto" }, rotulo),
  );
}
