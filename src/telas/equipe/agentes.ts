/** A ferramenta, o modelo e o esforço: de todos os agentes de uma vez, de um só ou de um trabalho dele. */

import { abrirAgente } from "../../acoes/projeto.js";
import { campo, seletor, texto } from "../../componentes/campos.js";
import { nomeDaAcao } from "../../componentes/historico.js";
import { botoesDaSkill } from "../../componentes/skill.js";
import { h, trocar } from "../../dom.js";
import { estado } from "../../estado.js";
import { t, traduzir } from "../../i18n.js";
import type { Acao, ConfigAgente, ConfigProjeto, Ferramenta, InfoFerramenta, ModeloDaAcao, Papel, VisaoAgente } from "../../tipos.js";

/** A ferramenta para a equipe toda (cartaoEquipeToda). */
export interface Escolha {
  ferramenta: Ferramenta;
  modelo: string;
  esforco: string;
}

const ESFORCOS: [string, string][] = [
  ["", t("padrão")],
  ["low", t("baixo")],
  ["medium", t("médio")],
  ["high", t("alto")],
];

const modelosDe = (catalogo: InfoFerramenta[], id: Ferramenta) => catalogo.find((c) => c.id === id)?.modelos ?? [];
const listaDeModelos = (id: string, modelos: [string, string][]) => h("datalist", { id }, modelos.map(([valor, rotulo]) => h("option", { value: valor }, traduzir(rotulo))));

/** O catálogo pode não ter chegado do Rust: mostra ao menos a ferramenta escolhida. */
function seletorDeFerramenta(catalogo: InfoFerramenta[], escolhida: Ferramenta, nome: string, aoMudar: (f: Ferramenta) => void): HTMLElement {
  const opcoes: [Ferramenta, string][] = catalogo.length ? catalogo.map((c) => [c.id, `${traduzir(c.nome)}${c.instalada ? "" : t(" (não instalado)")}`]) : [[escolhida, nome]];
  return seletor(opcoes, escolhida, aoMudar);
}

/** O cartão se refaz para a ferramenta nova; quem usa o teclado continua no seletor. */
function trocarCartao(antigo: HTMLElement, novo: HTMLElement): void {
  antigo.replaceWith(novo);
  novo.querySelector("select")?.focus({ preventScroll: true });
}

const camposDoModelo = (ferramenta: HTMLElement, modelo: HTMLElement, esforco: HTMLElement) =>
  h("div", { class: "campos" }, campo(t("Ferramenta"), ferramenta), campo(t("Modelo"), modelo), campo(t("Esforço"), esforco));

/**
 * A equipe toda de uma vez: a mesma ferramenta (e, se quiser, o mesmo modelo e
 * esforço) para todos os agentes. Aplica na cópia da config, junto com o
 * que mais você tiver mudado na tela, e salva.
 */
export function cartaoEquipeToda(catalogo: InfoFerramenta[], config: ConfigProjeto, escolha: Escolha, salvar: () => unknown): HTMLElement {
  const cartao = h("section", { class: "cartao suave", style: "margin-bottom:16px" });
  const modelos = modelosDe(catalogo, escolha.ferramenta);
  // No chat do VS Code o modelo é o que estiver escolhido lá.
  const noVsCode = escolha.ferramenta === "copilot_vscode";
  const modelo = texto(escolha.modelo, (v) => (escolha.modelo = v), { list: "modelos-equipe", disabled: noVsCode, placeholder: noVsCode ? t("escolhido no VS Code") : t("o primeiro sugerido") });
  const ferramenta = seletorDeFerramenta(catalogo, escolha.ferramenta, t("Claude Code"), (nova) => {
    escolha.ferramenta = nova;
    escolha.modelo = "";
    trocarCartao(cartao, cartaoEquipeToda(catalogo, config, escolha, salvar));
  });
  const esforco = seletor([["manter", t("manter o de cada um")], ...ESFORCOS], escolha.esforco, (v) => (escolha.esforco = v));

  const aplicar = () => {
    for (const f of estado.equipe) {
      const ajuste = (config.equipe[f.papel] ??= { ...f.config });
      if (ajuste.ferramenta !== escolha.ferramenta) esquecerModelosPorAcao(ajuste);
      ajuste.ferramenta = escolha.ferramenta;
      ajuste.modelo = noVsCode ? "" : escolha.modelo.trim() || (modelos[0]?.[0] ?? "");
      if (escolha.esforco !== "manter") ajuste.esforco = escolha.esforco;
    }
    return salvar();
  };

  trocar(
    cartao,
    h("div", { class: "cartao-topo" }, h("h3", null, t("A equipe toda")), h("span", { class: "pequeno-texto" }, t("{length} agentes", { length: estado.equipe.length }))),
    h("p", { class: "suave-texto" }, t("A mesma ferramenta para todos, de uma vez. Depois dá para ajustar um por um nos cartões abaixo.")),
    camposDoModelo(ferramenta, modelo, esforco),
    listaDeModelos("modelos-equipe", modelos),
    h("div", { class: "botoes" }, h("button", { class: "botao primario", onclick: aplicar }, t("Aplicar a todos e salvar"))),
  );
  return cartao;
}

export function cartaoMembro(catalogo: InfoFerramenta[], f: VisaoAgente, config: ConfigProjeto): HTMLElement {
  const cartao = h("section", { class: "cartao" });
  // Garante uma entrada editável para este papel na cópia da config.
  const ajuste = (config.equipe[f.papel] ??= { ...f.config });
  const info = catalogo.find((c) => c.id === ajuste.ferramenta);
  // Cada cartão tem a sua lista de sugestões (depende da ferramenta escolhida nele).
  const idLista = `modelos-${f.papel}`;
  const noVsCode = ajuste.ferramenta === "copilot_vscode";
  const modelo = texto(ajuste.modelo, (v) => (ajuste.modelo = v), { list: idLista, disabled: noVsCode, placeholder: noVsCode ? t("escolhido no VS Code") : "" });
  const ferramenta = seletorDeFerramenta(catalogo, ajuste.ferramenta, ajuste.ferramenta, (nova) => {
    ajuste.ferramenta = nova;
    // Modelo de uma ferramenta não serve na outra: sugere o primeiro da nova.
    ajuste.modelo = modelosDe(catalogo, nova)[0]?.[0] ?? "";
    esquecerModelosPorAcao(ajuste);
    trocarCartao(cartao, cartaoMembro(catalogo, f, config));
  });

  trocar(
    cartao,
    h("div", { class: "cartao-topo" }, h("h3", null, traduzir(f.nome)), f.edita_codigo ? h("span", { class: "selo aviso" }, t("edita código")) : h("span", { class: "selo" }, t("só lê"))),
    h("p", { class: "suave-texto" }, traduzir(f.descricao)),
    h("p", { class: "pequeno-texto mono" }, f.ferramentas.join(" · ")),
    h(
      "div",
      { class: "resumo-agente" },
      h("span", { class: "pequeno-texto" }, t("Constituição própria: {length} artigo(s) · {length2} conceito(s)", { length: f.config.artigos.length, length2: f.config.conceitos.length })),
      h("button", { class: "botao secundario pequeno", onclick: () => abrirAgente(f.papel) }, t("Abrir")),
    ),
    camposDoModelo(ferramenta, modelo, seletor(ESFORCOS, ajuste.esforco, (v) => (ajuste.esforco = v))),
    modelosPorAcao(f.papel, ajuste, idLista),
    listaDeModelos(idLista, info?.modelos ?? []),
    info?.limites ? h("p", { class: "pequeno-texto", style: "color:var(--aviso)" }, traduzir(info.limites)) : null,
    h(
      "div",
      { class: "cartao-topo" },
      h("span", { class: "pequeno-texto" }, f.skill_personalizada ? t("Skill personalizada: {arquivo_skill}", { arquivo_skill: f.arquivo_skill }) : t("Skill padrão")),
      botoesDaSkill(f),
    ),
  );
  return cartao;
}

// --- Um modelo por ação ------------------------------------------------------------

/** Quem faz mais de um trabalho: corrigir um teste não pede o mesmo modelo que implementar. */
const ACOES_DO_PAPEL: Partial<Record<Papel, Acao[]>> = {
  desenvolvedor: ["implementar", "corrigir_verificacao", "corrigir_revisao", "corrigir_qa"],
  qa: ["qa", "retestar_qa"],
};

/** O modelo de uma ferramenta não serve na outra. Fica vazio, e não apagado: vazio = o do agente. */
function esquecerModelosPorAcao(ajuste: ConfigAgente): void {
  for (const a of Object.values(ajuste.por_acao ?? {})) a.modelo = "";
}

function modelosPorAcao(papel: Papel, ajuste: ConfigAgente, idLista: string): HTMLElement | null {
  const acoes = ACOES_DO_PAPEL[papel];
  if (!acoes || ajuste.ferramenta === "copilot_vscode") return null; // lá, o modelo é o do chat
  const da = (acao: Acao): ModeloDaAcao => ajuste.por_acao?.[acao] ?? { modelo: "", esforco: "" };
  const mudar = (acao: Acao, mudanca: Partial<ModeloDaAcao>) => (ajuste.por_acao = { ...ajuste.por_acao, [acao]: { ...da(acao), ...mudanca } });
  const proprios = acoes.filter((a) => da(a).modelo || da(a).esforco).length;
  const esforcos: [string, string][] = ESFORCOS.map(([valor, rotulo]) => [valor, valor ? rotulo : t("o do agente")]);
  return h(
    "details",
    null,
    h("summary", null, proprios ? t("Outro modelo em {n} trabalho(s)", { n: proprios }) : t("Outro modelo em cada trabalho")),
    h("p", { class: "pequeno-texto", style: "margin-top:8px" }, t("Um modelo menor costuma bastar para corrigir ou testar de novo. Vazio = o do agente.")),
    h(
      "div",
      { class: "por-acao" },
      acoes.map((acao) => [
        h("span", null, nomeDaAcao(acao)),
        texto(da(acao).modelo, (modelo) => mudar(acao, { modelo }), { list: idLista, "aria-label": t("Modelo para {acao}", { acao: nomeDaAcao(acao) }), placeholder: ajuste.modelo || t("o do agente") }),
        seletor(esforcos, da(acao).esforco, (esforco) => mudar(acao, { esforco }), { "aria-label": t("Esforço para {acao}", { acao: nomeDaAcao(acao) }) }),
      ]),
    ),
  );
}
