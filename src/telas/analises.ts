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
import { avisar, avisarErro, mensagemDoErro, tentar } from "../componentes/avisos.js";
import { caixa } from "../componentes/campos.js";
import { perguntar } from "../componentes/dialogo.js";
import { abrirPainel, fecharPainel } from "../componentes/execucao.js";
import { cabecalho, paginaQueBusca, paginaVazia } from "../componentes/pagina.js";
import { custo, dataCurta, duracao, h, tokens, trocar } from "../dom.js";
import { estado, pastaAtual } from "../estado.js";
import { t } from "../i18n.js";
import { renderizarMarkdown } from "../markdown.js";
import type { Analise, HarnessSalvo, PartesHarness, ResumoRegras, VisaoAnalises } from "../tipos.js";

type Desenhar = (v: VisaoAnalises) => void;

export function desenharAnalises(): HTMLElement {
  if (!estado.projeto?.preparado) return paginaVazia(t("Prepare o projeto primeiro (Visão do projeto)."));
  const pagina = paginaQueBusca(api.lerAnalises(pastaAtual()), (v) => conteudo(v, desenhar));
  const desenhar: Desenhar = (v) => trocar(pagina, conteudo(v, desenhar));
  return pagina;
}

function conteudo(v: VisaoAnalises, desenhar: Desenhar): HTMLElement[] {
  return [
    cabecalho(
      t("Projeto"),
      t("Harness e regras de negócio"),
      t("Dois agentes que olham o projeto inteiro, fora das tasks. Rode quando o projeto mudar bastante: o resultado fica na .memoria e serve de contexto para todas as tasks."),
    ),
    // Uma coluna (com espaço entre os cartões), como nas outras telas.
    h(
      "div",
      { class: "coluna" },
      cartaoHarness(v.harness, () => rodar("harness", t("Engenheiro de harness"), desenhar), desenhar),
      cartaoRegras(v.regras, () => rodar("regras_de_negocio", t("Analista de negócio"), desenhar)),
    ),
  ];
}

/** Pergunta um foco opcional e roda a análise com o painel de progresso. */
async function rodar(analise: Analise, nome: string, desenhar: Desenhar): Promise<void> {
  const instrucao = await perguntar({
    titulo: t("Rodar o {nome}", { nome }),
    texto: t("Deixe vazio para o projeto inteiro, ou diga um foco."),
    campo: t("Foco (opcional)"),
    confirmar: t("Rodar"),
    opcional: true,
  });
  if (instrucao === null) return;
  abrirPainel(nome);
  const avisarForaDaJanela = (texto: string) => avisarNoSistema(estado.projeto?.nome ?? "Crivo", texto);
  try {
    desenhar(await api.executarAnalise(pastaAtual(), analise, instrucao));
    avisar(t("{nome}: pronto.", { nome }));
    avisarForaDaJanela(t("{nome}: pronto.", { nome }));
  } catch (erro) {
    avisarErro(erro);
    avisarForaDaJanela(t("{titulo}: falhou. {erro}", { titulo: nome, erro: mensagemDoErro(erro) }));
  } finally {
    fecharPainel();
  }
}

/** O título do cartão, com o agente que o faz e o botão de gerar. */
const topo = (titulo: string, agente: "harness" | "analista", gerado: boolean, gerar: string, aoGerar: () => void) =>
  h(
    "div",
    { class: "cartao-topo" },
    h("h2", null, titulo),
    h(
      "div",
      { class: "botoes" },
      h("button", { class: "botao fantasma pequeno", onclick: () => abrirAgente(agente) }, t("Ajustar agente")),
      h("button", { class: `botao ${gerado ? "secundario" : "primario"}`, onclick: aoGerar }, gerado ? t("Gerar de novo") : gerar),
    ),
  );

// --- Harness ------------------------------------------------------------------------

function cartaoHarness(salvo: HarnessSalvo | null, aoGerar: () => void, desenhar: Desenhar): HTMLElement {
  const cartao = h("section", { class: "cartao" }, topo(t("Harness do projeto"), "harness", salvo !== null, t("Gerar harness"), aoGerar));
  if (!salvo) {
    cartao.append(
      h(
        "p",
        { class: "suave-texto" },
        t("O que a IA precisa para trabalhar no projeto sem redescobrir o básico: CLAUDE.md, permissões do Claude Code, arquivos protegidos e os comandos de build e teste, rodados de verdade."),
      ),
    );
    return cartao;
  }
  const { proposta: p, registro: r } = salvo;
  cartao.append(
    h("p", null, p.resumo),
    h("div", { class: "pequeno-texto" }, t("Stack: {stack}", { stack: p.stack })),
    h("span", { class: "pequeno-texto" }, [dataCurta(r.em), r.modelo, custo(r.custo_usd), tokens(r.tokens), duracao(r.duracao_ms)].join(" · ")),
    ...(salvo.aplicado_em ? [h("p", { class: "selo ok", style: "align-self:flex-start" }, t("Aplicado em {v}: {v2}", { v: dataCurta(salvo.aplicado_em), v2: salvo.aplicado.join(", ") }))] : []),
    h("h3", null, t("Baseline")),
    tabelaBaseline(p.baseline),
    ...(p.observacoes.length ? [h("ul", { class: "lista-simples" }, p.observacoes.map((o) => h("li", null, o)))] : []),
    ...oQueAplicar(p, desenhar),
  );
  return cartao;
}

function tabelaBaseline(baseline: HarnessSalvo["proposta"]["baseline"]): HTMLElement {
  const selos: Record<string, [string, string]> = { passou: ["ok", t("passou")], falhou: ["erro", t("falhou")], nao_rodado: ["aviso", t("não rodou")] };
  const linha = (b: (typeof baseline)[number]) => {
    const [cor, nome] = selos[b.resultado] ?? ["aviso", b.resultado.replace("_", " ")];
    return h("tr", null, h("td", { class: "mono" }, b.comando), h("td", null, h("span", { class: `selo ${cor}` }, nome)), h("td", null, b.evidencia));
  };
  return h(
    "div",
    { class: "tabela-envoltorio" },
    h(
      "table",
      { class: "tabela" },
      h("thead", null, h("tr", null, h("th", null, t("Comando")), h("th", null, t("Resultado")), h("th", null, t("Evidência")))),
      h("tbody", null, baseline.map(linha)),
    ),
  );
}

/** Uma caixa por parte da proposta (desligada quando não há o que aplicar) e o botão. */
function oQueAplicar(p: HarnessSalvo["proposta"], desenhar: Desenhar): HTMLElement[] {
  const { permitir, negar } = p.permissoes;
  const partes: PartesHarness = { claude_md: true, permissoes: true, comando_teste: p.comandos.testar !== "", protegidos: p.protegidos.length > 0 };
  const marcar = (chave: keyof PartesHarness, rotulo: string, detalhe: string, habilitado: boolean) => {
    const opcao = caixa([h("strong", null, rotulo), h("span", { class: "pequeno-texto" }, ` ${detalhe}`)], partes[chave] && habilitado, (sim) => (partes[chave] = sim));
    opcao.querySelector("input")!.disabled = !habilitado;
    return opcao;
  };
  const aplicar = () =>
    tentar(async () => {
      const mudou = await api.aplicarHarness(pastaAtual(), partes);
      avisar(t("Aplicado: {v}.", { v: mudou.join(", ") }));
      await recarregarProjeto();
      desenhar(await api.lerAnalises(pastaAtual()));
    });
  return [
    h("h3", null, t("Aplicar")),
    marcar("claude_md", "CLAUDE.md", t("substitui o da raiz do projeto"), p.claude_md.trim() !== ""),
    h("details", null, h("summary", null, t("Ver o CLAUDE.md proposto")), h("div", { class: "markdown" }, renderizarMarkdown(p.claude_md))),
    marcar(
      "permissoes",
      ".claude/settings.json",
      t("permitir {length} · negar {length2} (junta com o que já existe)", { length: permitir.length, length2: negar.length }),
      permitir.length + negar.length > 0,
    ),
    marcar("comando_teste", t("Comando de teste"), partes.comando_teste ? t("`{testar}` no projeto.json", { testar: p.comandos.testar }) : t("não encontrado"), partes.comando_teste),
    marcar("protegidos", t("Arquivos protegidos"), p.protegidos.join(", ") || t("nenhum"), partes.protegidos),
    h("div", { class: "botoes" }, h("button", { class: "botao primario", onclick: aplicar }, t("Aplicar o que está marcado"))),
  ];
}

// --- Regras de negócio --------------------------------------------------------------

function cartaoRegras(r: ResumoRegras | null, aoGerar: () => void): HTMLElement {
  const numero = (valor: number, rotulo: string) => h("div", null, h("strong", null, String(valor)), h("span", { class: "pequeno-texto" }, rotulo));
  return h(
    "section",
    { class: "cartao" },
    topo(t("Regras de negócio e fluxos"), "analista", r !== null, t("Gerar relatório"), aoGerar),
    r
      ? [
          h("p", null, h("strong", null, r.titulo)),
          h("div", { class: "numeros" }, numero(r.fluxos, t("fluxos")), numero(r.regras, t("regras")), numero(r.atencao_alta, t("riscos altos"))),
          h("span", { class: "pequeno-texto" }, t("gerado {v}", { v: dataCurta(r.em) })),
          h(
            "div",
            { class: "botoes" },
            h("button", { class: "botao primario", onclick: () => tentar(() => api.abrirRelatorio(pastaAtual())) }, t("Abrir o relatório")),
            h("button", { class: "botao fantasma", onclick: () => abrirArquivo(".memoria/regras-de-negocio.json") }, t("Ver o JSON")),
          ),
        ]
      : h(
          "p",
          { class: "suave-texto" },
          t("Os fluxos principais do código, com fluxograma, as regras de negócio de cada etapa, riscos e pontos positivos, num HTML para ler e compartilhar. As regras passam a ir para o Especificador, o Planejador, o Revisor e o QA."),
        ),
  );
}
