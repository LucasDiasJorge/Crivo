/**
 * Equipe e configuração: o que vale para o projeto (equipe/projeto.ts) e, para cada
 * agente, a ferramenta, o modelo, o esforço e a skill (equipe/agentes.ts).
 */

import { recarregarProjeto } from "../acoes/projeto.js";
import { api } from "../api.js";
import { avisar, avisarErro, tentar } from "../componentes/avisos.js";
import { cartaoConfigIlegivel } from "../componentes/config-ilegivel.js";
import { aplicarMudancas, formulario, guardado, redesenhar } from "../componentes/nao-salvo.js";
import { cabecalho } from "../componentes/pagina.js";
import { h } from "../dom.js";
import { estado, noWorkspace, pastaAtual } from "../estado.js";
import { t } from "../i18n.js";
import type { ConfigProjeto, InfoFerramenta } from "../tipos.js";
import { cartaoEquipeToda, cartaoMembro, type Escolha } from "./equipe/agentes.js";
import { cartoesDoProjeto } from "./equipe/projeto.js";

/** As ferramentas e os modelos de cada uma (vêm do Rust: ferramentas.rs). */
let catalogo: InfoFerramenta[] = [];

/** O que está nos campos: a config como era e com as suas mudanças. */
interface Edicao {
  antes: ConfigProjeto;
  config: ConfigProjeto;
  escolha: Escolha;
}

function novaEdicao(projeto: ConfigProjeto): Edicao {
  const config = structuredClone(projeto);
  // Garante uma entrada editável para cada papel.
  for (const f of estado.equipe) config.equipe[f.papel] ??= { ...f.config };
  return { antes: structuredClone(config), config, escolha: { ferramenta: "claude_code", modelo: "", esforco: "manter" } };
}

export function desenharEquipe(): HTMLElement {
  const projeto = estado.projeto;
  if (!projeto) return h("div");
  if (!projeto.preparado) return h("div", { class: "pagina pagina-estreita" }, h("p", { class: "vazio" }, t("Prepare o projeto primeiro (Visão do projeto).")));

  // O catálogo vem uma vez do Rust; quando chegar, a tela se redesenha (o que você já mudou fica).
  if (!catalogo.length) {
    api
      .listarFerramentas(projeto.pasta)
      .then((c) => {
        catalogo = c;
        if (estado.tela === "equipe") redesenhar();
      })
      .catch(avisarErro);
  }

  // Uma cópia da config para editar; só vai ao disco no "Salvar".
  const chave = `equipe/${projeto.pasta}`;
  const form = formulario(chave);
  const edicao = guardado<Edicao>(chave) ?? novaEdicao(projeto.config);
  const { antes, config, escolha } = edicao;
  const salvar = () =>
    tentar(async () => {
      // Sobre a config de agora: um conceito dado pela Biblioteca enquanto isso continua lá.
      await form.gravar(() => api.salvarConfig(pastaAtual(), aplicarMudancas(antes, config, estado.projeto?.config ?? projeto.config)));
      avisar(t("Configuração salva em .memoria/projeto.json"));
      await recarregarProjeto();
    });

  const pagina = h(
    "div",
    // Todo campo desta tela está na config: mexer em qualquer um já é "não salvo".
    { class: "pagina", oninput: form.mudou },
    projeto.config_ilegivel ? cartaoConfigIlegivel(projeto.config_ilegivel) : null,
    cabecalho(
      t("Configuração"),
      noWorkspace() ? t("Equipe do workspace") : t("Equipe e projeto"),
      t("Gravado em .memoria/projeto.json. Modelos menores custam menos: use opus só onde o raciocínio paga."),
    ),
    cartoesDoProjeto(config, form.mudou),
    h("h2", { style: "margin-bottom:12px" }, t("Equipe")),
    cartaoEquipeToda(catalogo, config, escolha, salvar),
    h(
      "div",
      { class: "grade-cartoes" },
      estado.equipe.map((f) => cartaoMembro(catalogo, f, config)),
    ),
    h(
      "div",
      { class: "rodape-etapa" },
      h("span", { class: "pequeno-texto" }, t("As mudanças valem para as próximas execuções.")),
      h("div", { class: "botoes" }, form.situacao, h("button", { class: "botao primario", onclick: salvar }, t("Salvar"))),
    ),
  );
  form.prender(pagina, edicao);
  return pagina;
}
