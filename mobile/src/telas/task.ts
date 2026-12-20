/**
 * Tela da task no celular: tudo o que o app do PC faz numa task, em uma coluna.
 *
 * Em cima, as etapas e o gate; no meio, o que a etapa atual pede (spec, plano,
 * implementação, revisão, QA ou conclusão); embaixo, voltar/avançar.
 * As execuções de IA rodam no PC e são acompanhadas pela folha de progresso.
 */

import { avisar, avisarErro } from "../../../src/componentes/avisos.js";
import { perguntar, perguntarMais } from "../../../src/componentes/dialogo.js";
import { barraEtapas } from "../../../src/componentes/etapas.js";
import { cartaoGate } from "../../../src/componentes/gate.js";
import { faixaPendencias } from "../../../src/componentes/pendencias.js";
import { custo, dataCurta, h } from "../../../src/dom.js";
import { renderizarMarkdown } from "../../../src/markdown.js";
import type { Acao, Achado, AjusteCriterio, ResultadoCriterio, TipoPendencia, VisaoTask } from "../../../src/tipos.js";
import { ETAPAS, indiceEtapa, NOME_SEVERIDADE } from "../../../src/tipos.js";
import { pc } from "../api.js";
import { definir, estado, pasta } from "../estado.js";
import { acompanhar } from "../progresso.js";

/** O funcionário de cada etapa: a ação e o texto do botão. */
const ACAO_DA_ETAPA: Record<VisaoTask["task"]["etapa"], [Acao, string]> = {
  especificar: ["especificar", "Pedir ao Especificador"],
  planejar: ["planejar", "Pedir plano ao Planejador"],
  implementar: ["implementar", "Implementar"],
  revisar: ["revisar", "Revisar"],
  qa: ["qa", "Testar os critérios"],
  concluida: ["memoria", "Pedir sugestões ao Arquivista"],
};

/** Modo do cartão da spec (ver formatado ou editar o texto). */
let modoSpec: "ver" | "editar" = "ver";

// --- Ações (todas recarregam a task no fim) -----------------------------------

/** Faz uma chamada que devolve a task nova e põe na tela. */
async function trocarTask(fn: () => Promise<VisaoTask>, aviso = ""): Promise<void> {
  try {
    definir({ visao: await fn() });
    if (aviso) avisar(aviso);
  } catch (erro) {
    avisarErro(erro);
  }
}

async function recarregar(): Promise<void> {
  const id = estado.visao?.task.id;
  if (id) await trocarTask(() => pc.abrirTask(pasta(), id));
}

/** A última execução pedida (para "Intervir" rodar de novo a mesma coisa). */
let ultima: { acao: Acao; titulo: string; instrucao: string } | null = null;

async function rodar(acao: Acao, titulo: string, instrucao = ""): Promise<void> {
  const id = estado.visao!.task.id;
  ultima = { acao, titulo, instrucao };
  try {
    await acompanhar(titulo, () => pc.executar(pasta(), id, acao, instrucao), recarregar, intervir);
  } catch (erro) {
    avisarErro(erro);
  }
}

// --- Pendências, intervenções e ajustes (os mesmos do PC) -------------------------

const TIPOS = [
  { valor: "externa", texto: "Depende de fora" },
  { valor: "negocio", texto: "Decisão de negócio" },
];

async function perguntarPendencia(titulo: string): Promise<{ texto: string; tipo: TipoPendencia } | null> {
  const r = await perguntarMais({ titulo, texto: "Vira uma pendência: não trava o gate e segue na descrição do PR.", campo: "Do que depende", escolha: { rotulo: "Origem", opcoes: TIPOS }, confirmar: "Virar pendência" });
  return r ? { texto: r.texto, tipo: r.escolha as TipoPendencia } : null;
}

/** Mudança de rumo ou de negócio. Com o PC rodando um funcionário: para, registra e roda de novo. */
async function intervir(): Promise<void> {
  const rodando = estado.acompanhando && ultima !== null;
  const r = await perguntarMais({
    titulo: "Intervir na task",
    texto: rodando ? "O funcionário é parado e roda de novo já com isto." : "Vale para todos os funcionários daqui em diante, acima do plano.",
    campo: "O que mudou",
    multilinha: true,
    marcar: [{ texto: "Mudança de negócio: registrar também na spec" }, ...(rodando ? [{ texto: "Rodar de novo com isto", inicial: true }] : [])],
    confirmar: "Intervir",
  });
  if (!r) return;
  const repetir = rodando && r.marcados[1] ? ultima : null;
  if (rodando) {
    await pc.pararExecucao();
    for (let i = 0; i < 100 && estado.acompanhando; i++) await new Promise((ok) => setTimeout(ok, 200));
  }
  await trocarTask(() => pc.intervir(pasta(), estado.visao!.task.id, r.texto, r.marcados[0]), "Intervenção registrada.");
  if (repetir) await rodar(repetir.acao, repetir.titulo, repetir.instrucao);
}

const acoesPendencias = {
  intervir: () => void intervir(),
  novaPendencia: async () => {
    const r = await perguntarPendencia("Nova pendência");
    if (r) await trocarTask(() => pc.novaPendencia(pasta(), estado.visao!.task.id, r.tipo, r.texto));
  },
  resolver: async (id: string) => {
    const r = await perguntar({ titulo: `Resolver ${id}`, campo: "Como resolveu (opcional)", opcional: true, confirmar: "Resolver" });
    if (r !== null) await trocarTask(() => pc.resolverPendencia(pasta(), estado.visao!.task.id, id, r));
  },
  tirarNota: (id: string) => void trocarTask(() => pc.desativarNota(pasta(), estado.visao!.task.id, id)),
};

async function adiarChecagem(descricao: string): Promise<void> {
  const r = await perguntarPendencia(`Não travar "${descricao}"`);
  if (r) await trocarTask(() => pc.adiarChecagem(pasta(), estado.visao!.task.id, descricao, r.tipo, r.texto));
}

/** Sua dica para a correção (achado ou critério): vai para o Desenvolvedor. */
function campoDica(id: string, valor: string): HTMLElement {
  return h("input", {
    type: "text",
    class: "campo-dica",
    value: valor,
    placeholder: "Dica para a correção (opcional)",
    onchange: (e: Event) => void pc.orientar(pasta(), estado.visao!.task.id, id, (e.target as HTMLInputElement).value).then((v) => (estado.visao = v)).catch(avisarErro),
  });
}

async function verificar(): Promise<void> {
  const id = estado.visao!.task.id;
  try {
    await acompanhar("Verificação", () => pc.rodarVerificacao(pasta(), id), recarregar);
  } catch (erro) {
    avisarErro(erro);
  }
}

// --- Tela --------------------------------------------------------------------------

export function telaTask(): HTMLElement {
  const v = estado.visao;
  if (!v) return h("div");
  return h(
    "div",
    { class: "coluna" },
    // Os mesmos componentes do PC: barra de etapas, faixa de pendências e gate.
    barraEtapas(v.task.etapa),
    h("p", { class: "pequeno-texto" }, `${v.task.id} · ${custo(v.custo_usd)}${v.task.origem ? ` · ${v.task.origem.chave}` : ""}`),
    faixaPendencias(v, acoesPendencias, estado.acompanhando),
    cartaoGate(v.gate, adiarChecagem),
    v.task.proposta ? cartaoProposta(v) : null,
    painelDaEtapa(v),
    cartaoFuncionario(v),
    rodape(v),
  );
}

function cartaoProposta(v: VisaoTask): HTMLElement | null {
  const p = v.task.proposta;
  if (!p) return null;
  const id = v.task.id;
  if (p.tipo === "memoria") {
    return h(
      "section",
      { class: "cartao destaque" },
      h("span", { class: "rotulo" }, "Memória proposta pelo Arquivista"),
      p.itens.length
        ? p.itens.map((item) => h("div", null, h("strong", null, `${item.tipo === "decisao" ? "Decisão" : "Aprendizado"}: ${item.titulo}`), h("p", { class: "suave-texto" }, item.texto)))
        : h("p", { class: "vazio" }, "Nada que valha registrar."),
      h(
        "div",
        { class: "botoes" },
        p.itens.length ? h("button", { class: "botao primario", onclick: () => trocarTask(() => pc.gravarMemoria(pasta(), id, p.itens), "Gravado na memória do projeto.") }, "Gravar todos") : null,
        h("button", { class: "botao secundario", onclick: () => trocarTask(() => pc.descartarProposta(pasta(), id)) }, "Descartar"),
      ),
    );
  }
  return h(
    "section",
    { class: "cartao destaque" },
    h("span", { class: "rotulo" }, p.tipo === "spec" ? "Proposta do Especificador" : "Plano proposto"),
    p.tipo === "spec" && p.mudancas.length ? h("ul", null, p.mudancas.map((m) => h("li", null, m))) : null,
    h("details", null, h("summary", null, "Ver o texto proposto"), renderizarMarkdown(p.texto)),
    h(
      "div",
      { class: "botoes" },
      h("button", { class: "botao primario", onclick: () => trocarTask(() => pc.aplicarProposta(pasta(), id), "Aplicado no spec.md.") }, "Aplicar"),
      h("button", { class: "botao secundario", onclick: () => trocarTask(() => pc.descartarProposta(pasta(), id)) }, "Descartar"),
    ),
  );
}

/** O botão do funcionário da etapa, com a instrução extra opcional. */
function cartaoFuncionario(v: VisaoTask): HTMLElement {
  const [acao, rotulo] = ACAO_DA_ETAPA[v.task.etapa];
  const instrucao = h("input", { type: "text", placeholder: "Instrução extra (opcional)" });
  return h(
    "section",
    { class: "cartao" },
    instrucao,
    h("button", { class: "botao primario largo", disabled: estado.acompanhando, onclick: () => rodar(acao, rotulo, instrucao.value) }, rotulo),
  );
}

function painelDaEtapa(v: VisaoTask): HTMLElement | null {
  switch (v.task.etapa) {
    case "especificar":
      return cartaoSpec(v);
    case "planejar":
      return h("div", { class: "coluna" }, cartaoAprovar(v), cartaoSpec(v));
    case "implementar":
      return cartaoImplementacao(v);
    case "revisar":
      return cartaoRevisao(v);
    case "qa":
      return cartaoQa(v);
    case "concluida":
      return cartaoConcluida(v);
  }
}

/** A spec: ver formatada ou editar (com Salvar explícito: no celular não há autosave). */
function cartaoSpec(v: VisaoTask): HTMLElement {
  const cartao = h("section", { class: "cartao" });
  const desenhar = () => {
    const area = h("textarea", { class: "editor", spellcheck: "false", value: v.spec_md });
    const salvar = () => trocarTask(() => pc.salvarSpec(pasta(), v.task.id, area.value), "Spec salva.");
    cartao.replaceChildren(
      h(
        "div",
        { class: "cartao-topo" },
        h("span", { class: "rotulo" }, "Spec"),
        h(
          "div",
          { class: "segmentado" },
          h("button", { class: modoSpec === "ver" ? "escolhido" : "", onclick: () => ((modoSpec = "ver"), desenhar()) }, "Ver"),
          h("button", { class: modoSpec === "editar" ? "escolhido" : "", onclick: () => ((modoSpec = "editar"), desenhar()) }, "Editar"),
        ),
      ),
      ...(modoSpec === "ver" ? [renderizarMarkdown(v.spec_md)] : [area, h("button", { class: "botao primario largo", onclick: salvar }, "Salvar spec")]),
    );
  };
  desenhar();
  return cartao;
}

function cartaoAprovar(v: VisaoTask): HTMLElement {
  const caixa = h("input", {
    type: "checkbox",
    checked: v.task.plano_aprovado,
    style: "width:22px;height:22px",
    onchange: (e: Event) => trocarTask(() => pc.aprovarPlano(pasta(), v.task.id, (e.target as HTMLInputElement).checked)),
  });
  return h("label", { class: "cartao marcar" }, caixa, "Li o plano e aprovo");
}

function cartaoImplementacao(v: VisaoTask): HTMLElement {
  const r = v.task.implementacao;
  const ver = v.task.verificacao;
  return h(
    "div",
    { class: "coluna" },
    r
      ? h(
          "section",
          { class: "cartao" },
          h("span", { class: "rotulo" }, r.correcao ? "Última correção" : "Última implementação"),
          h("p", null, r.resumo),
          r.arquivos_alterados.length ? h("p", { class: "pequeno-texto mono" }, r.arquivos_alterados.join(" · ")) : null,
          r.pendencias.length ? h("ul", null, r.pendencias.map((p) => h("li", null, p))) : null,
        )
      : null,
    h(
      "section",
      { class: "cartao" },
      h("div", { class: "cartao-topo" }, h("span", { class: "rotulo" }, "Verificação"), ver ? h("span", { class: `selo ${ver.ok ? "ok" : "erro"}` }, ver.ok ? "passou" : "falhou") : null),
      v.comando_teste ? h("p", { class: "pequeno-texto mono" }, v.comando_teste) : h("p", { class: "vazio" }, "Sem comando de teste (configure no PC)."),
      ver ? h("details", { open: !ver.ok }, h("summary", null, `Saída · ${dataCurta(ver.em)}`), h("pre", { class: "saida" }, ver.saida || "(sem saída)")) : null,
      h(
        "div",
        { class: "botoes" },
        h("button", { class: "botao secundario", disabled: estado.acompanhando || !v.comando_teste, onclick: verificar }, "Rodar verificação"),
        ver && !ver.ok ? h("button", { class: "botao primario", disabled: estado.acompanhando, onclick: () => rodar("corrigir_verificacao", "Corrigindo a verificação") }, "Corrigir") : null,
      ),
    ),
  );
}

function cartaoRevisao(v: VisaoTask): HTMLElement {
  const r = v.task.revisoes[v.task.revisoes.length - 1];
  if (!r) return h("p", { class: "vazio" }, "Ainda sem revisão.");
  const aceitos = r.achados.filter((a) => a.decisao === "aceito").length;
  const semDecisao = r.achados.filter((a) => a.decisao === "pendente");
  return h(
    "section",
    { class: "cartao" },
    h("div", { class: "cartao-topo" }, h("span", { class: "rotulo" }, `Rodada ${r.rodada}`), h("span", { class: "selo" }, `nota ${r.nota.toFixed(1)}`)),
    r.resumo ? h("p", null, r.resumo) : null,
    r.achados.length ? r.achados.map((a) => cartaoAchado(v, a)) : h("p", { class: "suave-texto" }, "Nenhum achado. ✓"),
    semDecisao.length > 1
      ? h(
          "button",
          {
            class: "botao fantasma",
            onclick: async () => {
              for (const a of semDecisao) await trocarTask(() => pc.decidirAchado(pasta(), v.task.id, a.id, "aceito", ""));
            },
          },
          `Aceitar os ${semDecisao.length} sem decisão`,
        )
      : null,
    aceitos
      ? h("button", { class: "botao primario largo", disabled: estado.acompanhando, onclick: () => rodar("corrigir_revisao", "Corrigindo os achados") }, `Corrigir ${aceitos} aceito(s)`)
      : null,
  );
}

function cartaoAchado(v: VisaoTask, a: Achado): HTMLElement {
  const decidir = async (decisao: Achado["decisao"]) => {
    let motivo = "";
    let tipo: TipoPendencia = "externa";
    if (decisao === "descartado") {
      const r = await perguntar({ titulo: `${a.id} não procede?`, campo: "Por quê", confirmar: "Descartar" });
      if (!r) return;
      motivo = r;
    }
    if (decisao === "adiado") {
      const r = await perguntarPendencia(`Adiar ${a.id}`);
      if (!r) return;
      [motivo, tipo] = [r.texto, r.tipo];
    }
    await trocarTask(() => pc.decidirAchado(pasta(), v.task.id, a.id, decisao, motivo, tipo));
  };
  const ROTULO: Record<string, string> = { aceito: "aceito · vai para correção", corrigido: "corrigido à mão", descartado: `não procede: ${a.motivo_descarte}`, adiado: `adiado: ${a.motivo_descarte}` };
  const botao = (rotulo: string, d: Achado["decisao"], classe = "fantasma") => h("button", { class: `botao ${classe} pequeno`, onclick: () => decidir(d) }, rotulo);
  return h(
    "article",
    { class: `achado ${a.severidade} ${["descartado", "corrigido", "adiado"].includes(a.decisao) ? "descartado" : ""}` },
    h(
      "div",
      { class: "linha-topo" },
      h("span", { class: `selo ${a.severidade === "bloqueia" ? "erro" : a.severidade === "importante" ? "aviso" : ""}` }, NOME_SEVERIDADE[a.severidade]),
      h("span", { class: "pequeno-texto mono" }, a.linha ? `${a.arquivo}:${a.linha}` : a.arquivo),
      a.decisao !== "pendente" ? h("span", { class: `selo ${a.decisao === "aceito" ? "destaque" : a.decisao === "corrigido" ? "ok" : ""}` }, ROTULO[a.decisao]) : null,
    ),
    h("strong", null, a.problema),
    h("p", { class: "pequeno-texto" }, a.cenario),
    h("p", { class: "pequeno-texto" }, `Sugestão: ${a.sugestao}`),
    a.decisao === "aceito" ? campoDica(a.id, a.orientacao) : null,
    a.decisao === "pendente"
      ? h("div", { class: "botoes" }, botao("Aceitar", "aceito", "secundario"), botao("Já corrigi", "corrigido"), botao("Não procede…", "descartado"), botao("Adiar…", "adiado"))
      : h("div", { class: "botoes" }, a.decisao === "aceito" ? botao("Já corrigi", "corrigido") : null, botao("Desfazer", "pendente")),
  );
}

/** Ainda precisa de correção? (Reprovado e sem ajuste seu.) Igual ao Rust. */
function precisaCorrecao(r: ResultadoCriterio): boolean {
  return r.status !== "passou" && r.ajuste === "nenhum";
}

async function ajustar(v: VisaoTask, r: ResultadoCriterio, ajuste: AjusteCriterio): Promise<void> {
  let texto = "";
  let tipo: TipoPendencia = "externa";
  if (ajuste === "conferido_a_mao") {
    const t = await perguntar({ titulo: `${r.id} conferido à mão`, texto: "Vai na tabela de evidências como \"conferido à mão\".", campo: "Como conferi", multilinha: true, confirmar: "Marcar" });
    if (!t) return;
    texto = t;
  }
  if (ajuste === "adiado") {
    const p = await perguntarPendencia(`Adiar ${r.id}`);
    if (!p) return;
    [texto, tipo] = [p.texto, p.tipo];
  }
  await trocarTask(() => pc.ajustarCriterio(pasta(), v.task.id, r.id, ajuste, texto, tipo));
}

function cartaoQa(v: VisaoTask): HTMLElement {
  const r = v.task.qa[v.task.qa.length - 1];
  if (!r) return h("p", { class: "vazio" }, "O QA ainda não rodou.");
  const falhas = r.resultados.filter(precisaCorrecao).length;
  const status = { passou: ["ok", "passou"], falhou: ["erro", "falhou"], nao_testado: ["aviso", "não testado"] } as const;
  return h(
    "section",
    { class: "cartao" },
    h("span", { class: "rotulo" }, `Evidências · rodada ${r.rodada}`),
    r.resultados.map((x) =>
      h(
        "div",
        { class: "cartao suave" },
        h(
          "div",
          { class: "cartao-topo" },
          h("strong", null, x.id),
          x.ajuste === "conferido_a_mao"
            ? h("span", { class: "selo ok" }, "conferido à mão")
            : x.ajuste === "adiado"
              ? h("span", { class: "selo" }, "adiado")
              : h("span", { class: `selo ${status[x.status][0]}` }, status[x.status][1]),
        ),
        h("p", { class: "pequeno-texto" }, x.criterio),
        h("p", { class: "pequeno-texto mono" }, x.como),
        h("p", { class: "pequeno-texto mono" }, x.evidencia),
        x.observacao ? h("p", { class: "pequeno-texto" }, x.observacao) : null,
        x.ajuste !== "nenhum" ? h("p", { class: "pequeno-texto" }, `Você: ${x.nota_ajuste}`) : null,
        x.status === "passou"
          ? null
          : x.ajuste !== "nenhum"
            ? h("button", { class: "botao fantasma pequeno", onclick: () => ajustar(v, x, "nenhum") }, "Desfazer")
            : h(
                "div",
                { class: "coluna", style: "gap:6px" },
                campoDica(x.id, x.orientacao),
                h(
                  "div",
                  { class: "botoes" },
                  h("button", { class: "botao fantasma pequeno", onclick: () => ajustar(v, x, "conferido_a_mao") }, "Conferi à mão…"),
                  h("button", { class: "botao fantasma pequeno", onclick: () => ajustar(v, x, "adiado") }, "Adiar…"),
                ),
              ),
      ),
    ),
    falhas ? h("button", { class: "botao primario largo", disabled: estado.acompanhando, onclick: () => rodar("corrigir_qa", "Corrigindo os critérios") }, `Corrigir ${falhas} critério(s)`) : null,
    falhas ? h("button", { class: "botao secundario largo", disabled: estado.acompanhando, onclick: () => rodar("retestar_qa", "Testando de novo o que faltava") }, `Testar de novo só ${falhas === 1 ? "esse" : `esses ${falhas}`}`) : null,
  );
}

function cartaoConcluida(v: VisaoTask): HTMLElement {
  const qa = v.task.qa[v.task.qa.length - 1];
  const passaram = qa?.resultados.filter((r) => r.status === "passou").length ?? 0;
  return h(
    "section",
    { class: "cartao" },
    h("h2", null, "Pronta para o seu commit."),
    h("p", { class: "suave-texto" }, `${qa ? `${passaram}/${qa.resultados.length} critérios no QA · ` : ""}${custo(v.custo_usd)} · ${v.task.execucoes.length} execução(ões)`),
    h("p", { class: "pequeno-texto" }, "Para gravar na memória: peça sugestões ao Arquivista abaixo e grave a proposta."),
  );
}

function rodape(v: VisaoTask): HTMLElement {
  const atual = indiceEtapa(v.task.etapa);
  const avancar = async () => {
    let justificativa = "";
    if (!v.gate.passou) {
      const motivo = await perguntar({ titulo: "Avançar sem passar no gate?", texto: "Fica registrado no histórico da task.", campo: "Por quê?", multilinha: true, confirmar: "Avançar" });
      if (!motivo) return;
      justificativa = motivo;
    }
    await trocarTask(() => pc.avancar(pasta(), v.task.id, justificativa));
  };
  return h(
    "div",
    { class: "rodape-movel" },
    atual > 0 ? h("button", { class: "botao secundario", disabled: estado.acompanhando, onclick: () => trocarTask(() => pc.voltar(pasta(), v.task.id)) }, "Voltar") : null,
    atual < ETAPAS.length - 1
      ? h("button", { class: `botao ${v.gate.passou ? "primario" : "secundario"}`, disabled: estado.acompanhando, onclick: avancar }, v.gate.passou ? "Avançar" : "Avançar…")
      : null,
  );
}
