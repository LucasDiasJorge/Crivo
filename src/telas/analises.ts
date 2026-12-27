/**
 * Harness e regras de negócio: os dois agentes que trabalham no projeto,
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

import { abrirAgente, abrirArquivo, recarregarProjeto } from "../acoes/projeto.js";
import { api } from "../api.js";
import { avisarNoSistema } from "../componentes/aviso-do-sistema.js";
import { avisar, avisarErro, mensagemDoErro } from "../componentes/avisos.js";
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
import { t } from "../i18n.js";

export function desenharAnalises(): HTMLElement {
  const pagina = h(
    "div",
    { class: "pagina" },
    h("p", { class: "vazio" }, t("Carregando…")),
  );
  if (!estado.projeto?.preparado) {
    trocar(
      pagina,
      h(
        "p",
        { class: "vazio" },
        t("Prepare o projeto primeiro (Visão do projeto)."),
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
      titulo: t("Rodar o {nome}", { nome }),
      texto: t("Deixe vazio para o projeto inteiro, ou diga um foco."),
      campo: t("Foco (opcional)"),
      valorInicial: "",
      confirmar: t("Rodar"),
      opcional: true,
    });
    if (instrucao === null) return;
    abrirPainel(nome);
    try {
      desenhar(await api.executarAnalise(pastaAtual(), analise, instrucao));
      avisar(t("{nome}: pronto.", { nome }));
      avisarNoSistema(estado.projeto?.nome ?? "Crivo", t("{nome}: pronto.", { nome }));
    } catch (erro) {
      avisarErro(erro);
      avisarNoSistema(estado.projeto?.nome ?? "Crivo", t("{titulo}: falhou. {erro}", { titulo: nome, erro: mensagemDoErro(erro) }));
    } finally {
      fecharPainel();
    }
  };

  return [
    h(
      "header",
      { class: "cabecalho" },
      h("span", { class: "rotulo" }, t("Projeto")),
      h("h1", null, t("Harness e regras de negócio")),
      h(
        "p",
        { class: "suave-texto" },
        t("Dois agentes que olham o projeto inteiro, fora das tasks. Rode quando o projeto mudar bastante: o resultado fica na .memoria e serve de contexto para todas as tasks."),
      ),
    ),
    // Uma coluna (com espaço entre os cartões), como nas outras telas.
    h(
      "div",
      { class: "coluna" },
      cartaoHarness(
        v.harness,
        () => rodar("harness", t("Engenheiro de harness")),
        desenhar,
      ),
      cartaoRegras(v.regras, () =>
        rodar("regras_de_negocio", t("Analista de negócio")),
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
    h("h2", null, t("Harness do projeto")),
    h(
      "div",
      { class: "botoes" },
      h(
        "button",
        {
          class: "botao fantasma pequeno",
          onclick: () => abrirAgente("harness"),
        },
        t("Ajustar agente"),
      ),
      h(
        "button",
        { class: `botao ${salvo ? "secundario" : "primario"}`, onclick: rodar },
        salvo ? t("Gerar de novo") : t("Gerar harness"),
      ),
    ),
  );
  const explicacao = h(
    "p",
    { class: "suave-texto" },
    t("O que a IA precisa para trabalhar no projeto sem redescobrir o básico: CLAUDE.md, permissões do Claude Code, arquivos protegidos e os comandos de build e teste, rodados de verdade."),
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
      avisar(t("Aplicado: {v}.", { v: mudou.join(", ") }));
      await recarregarProjeto();
      desenhar(await api.lerAnalises(pastaAtual()));
    } catch (erro) {
      avisarErro(erro);
    }
  };

  const claudeMd = h(
    "details",
    null,
    h("summary", null, t("Ver o CLAUDE.md proposto")),
    h("div", { class: "markdown" }, renderizarMarkdown(p.claude_md)),
  );

  return h(
    "section",
    { class: "cartao" },
    topo,
    h("p", null, p.resumo),
    h("div", { class: "pequeno-texto" }, t("Stack: {stack}", { stack: p.stack })),
    linhaRegistro(salvo.registro),
    salvo.aplicado_em
      ? h(
          "p",
          { class: "selo ok", style: "align-self:flex-start" },
          t("Aplicado em {v}: {v2}", { v: dataCurta(salvo.aplicado_em), v2: salvo.aplicado.join(", ") }),
        )
      : null,

    h("h3", null, t("Baseline")),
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
            h("th", null, t("Comando")),
            h("th", null, t("Resultado")),
            h("th", null, t("Evidência")),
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
                  { passou: t("passou"), falhou: t("falhou"), nao_rodado: t("não rodou") }[b.resultado] ?? b.resultado.replace("_", " "),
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

    h("h3", null, t("Aplicar")),
    marcar(
      "claude_md",
      "CLAUDE.md",
      t("substitui o da raiz do projeto"),
      !!p.claude_md.trim(),
    ),
    claudeMd,
    marcar(
      "permissoes",
      ".claude/settings.json",
      t("permitir {length} · negar {length2} (junta com o que já existe)", { length: p.permissoes.permitir.length, length2: p.permissoes.negar.length }),
      p.permissoes.permitir.length + p.permissoes.negar.length > 0,
    ),
    marcar(
      "comando_teste",
      t("Comando de teste"),
      p.comandos.testar
        ? t("`{testar}` no projeto.json", { testar: p.comandos.testar })
        : t("não encontrado"),
      !!p.comandos.testar,
    ),
    marcar(
      "protegidos",
      t("Arquivos protegidos"),
      p.protegidos.join(", ") || "nenhum",
      p.protegidos.length > 0,
    ),
    h(
      "div",
      { class: "botoes" },
      h(
        "button",
        { class: "botao primario", onclick: aplicar },
        t("Aplicar o que está marcado"),
      ),
    ),
  );
}

// --- Regras de negócio --------------------------------------------------------------

function cartaoRegras(r: ResumoRegras | null, rodar: () => void): HTMLElement {
  const topo = h(
    "div",
    { class: "cartao-topo" },
    h("h2", null, t("Regras de negócio e fluxos")),
    h(
      "div",
      { class: "botoes" },
      h(
        "button",
        {
          class: "botao fantasma pequeno",
          onclick: () => abrirAgente("analista"),
        },
        t("Ajustar agente"),
      ),
      h(
        "button",
        { class: `botao ${r ? "secundario" : "primario"}`, onclick: rodar },
        r ? t("Gerar de novo") : t("Gerar relatório"),
      ),
    ),
  );
  const explicacao = h(
    "p",
    { class: "suave-texto" },
    t("Os fluxos principais do código, com fluxograma, as regras de negócio de cada etapa, riscos e pontos positivos, num HTML para ler e compartilhar. As regras passam a ir para o Especificador, o Planejador, o Revisor e o QA."),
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
      numero(r.atencao_alta, t("riscos altos")),
    ),
    h("span", { class: "pequeno-texto" }, t("gerado {v}", { v: dataCurta(r.em) })),
    h(
      "div",
      { class: "botoes" },
      h(
        "button",
        { class: "botao primario", onclick: abrir },
        t("Abrir o relatório"),
      ),
      h(
        "button",
        {
          class: "botao fantasma",
          onclick: () => abrirArquivo(".memoria/regras-de-negocio.json"),
        },
        t("Ver o JSON"),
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
