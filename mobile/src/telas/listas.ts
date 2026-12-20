/**
 * Telas de conectar, de projetos e do projeto (tasks, Entrada e análises) do
 * celular. O desenho segue o do PC: cartões, listas e os mesmos selos.
 */

import { avisar, avisarErro } from "../../../src/componentes/avisos.js";
import { perguntar } from "../../../src/componentes/dialogo.js";
import { dataCurta, h } from "../../../src/dom.js";
import type { ItemDaEntrada, ResumoProjeto, VisaoAnalises } from "../../../src/tipos.js";
import { nomeEtapa } from "../../../src/tipos.js";
import { conectar, pc } from "../api.js";
import { sincronizarAparencia } from "../aparencia.js";
import { definir, estado, pasta } from "../estado.js";
import { lerConviteQr, lerQr, temCamera } from "../qr.js";

// --- Conectar --------------------------------------------------------------------

async function entrar(endereco: string, codigo: string): Promise<void> {
  try {
    await conectar(endereco, codigo);
    await sincronizarAparencia();
    definir({ endereco, tela: "projetos" });
  } catch (erro) {
    avisarErro(erro);
  }
}

/** Lê o QR code do PC (Celular › Ligar) e conecta. */
async function conectarPorQr(): Promise<void> {
  try {
    const convite = lerConviteQr(await lerQr());
    if (!convite) {
      avisar("Esse QR code não é do Crivo. Use o de Celular › Ligar, no PC.", "erro");
      return;
    }
    await entrar(convite.endereco, convite.codigo);
  } catch (erro) {
    avisarErro(erro);
  }
}

export function telaConectar(): HTMLElement {
  const endereco = h("input", { type: "text", inputmode: "url", placeholder: "192.168.0.12", value: estado.endereco });
  const codigo = h("input", { type: "text", placeholder: "XXXX-XXXX", autocapitalize: "characters" });
  const camera = temCamera();
  return h(
    "div",
    { class: "coluna" },
    h(
      "section",
      { class: "cartao" },
      h("h2", null, "Conectar ao PC"),
      h("p", { class: "suave-texto" }, "No PC: Crivo › Celular (ícone na barra lateral) › Ligar. Os dois precisam estar no mesmo Wi-Fi."),
      camera ? h("button", { class: "botao primario largo", onclick: conectarPorQr }, "Ler QR code") : null,
    ),
    h(
      camera ? "details" : "section",
      { class: "cartao" },
      camera ? h("summary", null, "Ou digite o endereço e o código") : h("span", { class: "rotulo" }, "Digite o que aparece no PC"),
      h("label", { class: "campo" }, h("span", null, "Endereço do PC"), endereco),
      h("label", { class: "campo" }, h("span", null, "Código de pareamento"), codigo),
      h("button", { class: `botao ${camera ? "secundario" : "primario"} largo`, onclick: () => entrar(endereco.value, codigo.value) }, "Conectar"),
    ),
  );
}

// --- Projetos -----------------------------------------------------------------------

export function telaProjetos(): HTMLElement {
  const lista = h("ul", { class: "lista lista-toque" }, h("li", { class: "vazio" }, "Carregando…"));
  pc.projetosRecentes()
    .then((pastas) =>
      lista.replaceChildren(
        ...(pastas.length
          ? pastas.map((p) =>
              h(
                "li",
                null,
                h(
                  "button",
                  { class: "item-toque", onclick: () => void abrirProjeto(p) },
                  h("div", null, h("strong", null, p.split(/[\\/]/).pop() ?? p), h("span", { class: "pequeno-texto mono" }, p)),
                  h("span", { class: "seta" }, "›"),
                ),
              ),
            )
          : [h("li", { class: "vazio" }, "Nenhum projeto aberto no PC ainda. Abra um lá primeiro.")]),
      ),
    )
    .catch(avisarErro);
  return h("section", { class: "cartao" }, h("span", { class: "rotulo" }, "Projetos abertos no PC"), lista);
}

async function abrirProjeto(p: string): Promise<void> {
  try {
    definir({ projeto: await pc.abrirProjeto(p), tela: "tasks" });
  } catch (erro) {
    avisarErro(erro);
  }
}

// --- O projeto: tasks, Entrada (Jira/GitHub) e análises ---------------------------

/** Mostrar as concluídas? (Igual à barra lateral do PC.) */
let verConcluidas = false;

async function abrirTask(id: string): Promise<void> {
  try {
    definir({ visao: await pc.abrirTask(pasta(), id), tela: "task" });
  } catch (erro) {
    avisarErro(erro);
  }
}

export function telaTasks(): HTMLElement {
  const projeto = estado.projeto;
  if (!projeto) return h("div");
  const nova = async () => {
    const titulo = await perguntar({ titulo: "Nova task", campo: "Título", confirmar: "Criar" });
    if (!titulo) return;
    try {
      definir({ visao: await pc.criarTask(pasta(), titulo), tela: "task" });
    } catch (erro) {
      avisarErro(erro);
    }
  };
  const ativas = projeto.tasks.filter((t) => t.etapa !== "concluida");
  const concluidas = projeto.tasks.filter((t) => t.etapa === "concluida");
  const linha = (t: ResumoProjeto["tasks"][number]) =>
    h(
      "li",
      null,
      h(
        "button",
        { class: "item-toque", onclick: () => void abrirTask(t.id) },
        h("span", { class: "nome" }, t.titulo),
        h("span", { class: "etapa-mini" }, nomeEtapa(t.etapa)),
      ),
    );

  const entrada = h("div");
  const analises = h("div");
  void desenharEntrada(entrada, projeto);
  void desenharAnalises(analises, projeto);

  return h(
    "div",
    { class: "coluna" },
    h(
      "section",
      { class: "cartao" },
      h("div", { class: "cartao-topo" }, h("span", { class: "rotulo" }, "Tasks"), h("button", { class: "botao secundario pequeno", onclick: nova }, "+ nova")),
      h(
        "ul",
        { class: "lista lista-toque" },
        ativas.length ? ativas.map(linha) : h("li", { class: "vazio" }, "Nenhuma task em andamento."),
        concluidas.length
          ? h(
              "li",
              null,
              h(
                "button",
                {
                  class: `lateral-concluidas ${verConcluidas ? "aberto" : ""}`,
                  onclick: () => {
                    verConcluidas = !verConcluidas;
                    definir({});
                  },
                },
                `${verConcluidas ? "▾" : "▸"} Concluídas (${concluidas.length})`,
              ),
            )
          : null,
        verConcluidas ? concluidas.map(linha) : null,
      ),
    ),
    entrada,
    analises,
  );
}

/** A Entrada (Jira/GitHub) deste projeto, se tiver fontes configuradas. */
async function desenharEntrada(alvo: HTMLElement, projeto: ResumoProjeto): Promise<void> {
  try {
    const v = await pc.lerEntrada(projeto.pasta);
    if (v.pasta !== projeto.pasta || !v.configurada) return;
    const item = (i: ItemDaEntrada) =>
      h(
        "li",
        { class: "item-entrada" },
        h(
          "div",
          null,
          h(
            "div",
            { class: "botoes" },
            h("span", { class: `selo ${i.origem === "jira" ? "destaque" : ""}` }, i.origem === "jira" ? "Jira" : "GitHub"),
            h("strong", { class: "mono" }, i.chave),
            i.mudou ? h("span", { class: "selo aviso" }, "mudou") : null,
          ),
          h("div", null, i.titulo),
          h("div", { class: "pequeno-texto" }, [i.estado, i.responsavel].filter(Boolean).join(" · ")),
        ),
        i.task_id
          ? h("button", { class: "botao fantasma pequeno", onclick: () => void abrirTask(i.task_id!) }, "Abrir")
          : h(
              "button",
              {
                class: "botao secundario pequeno",
                onclick: async () => {
                  try {
                    definir({ visao: await pc.criarTaskDeItem(projeto.pasta, i), tela: "task" });
                  } catch (erro) {
                    avisarErro(erro);
                  }
                },
              },
              "Criar task",
            ),
      );
    alvo.replaceWith(
      h(
        "section",
        { class: "cartao" },
        h("div", { class: "cartao-topo" }, h("span", { class: "rotulo" }, "Entrada · Jira e GitHub"), v.atualizado_em ? h("span", { class: "pequeno-texto" }, dataCurta(v.atualizado_em)) : null),
        v.itens.length ? h("ul", { class: "lista" }, v.itens.map(item)) : h("p", { class: "vazio" }, "Nada na Entrada."),
      ),
    );
  } catch {
    // Sem Entrada (ou PC antigo): nada a mostrar.
  }
}

/** O resumo do harness e das regras de negócio (gerados no PC). */
async function desenharAnalises(alvo: HTMLElement, projeto: ResumoProjeto): Promise<void> {
  let v: VisaoAnalises;
  try {
    v = await pc.lerAnalises(projeto.pasta);
  } catch {
    return;
  }
  if (!v.harness && !v.regras) return;
  alvo.replaceWith(
    h(
      "section",
      { class: "cartao" },
      h("span", { class: "rotulo" }, "Harness e regras de negócio"),
      v.regras
        ? h(
            "div",
            null,
            h("strong", null, v.regras.titulo),
            h("div", { class: "pequeno-texto" }, `${v.regras.fluxos} fluxos · ${v.regras.regras} regras · ${v.regras.atencao_alta} riscos altos · ${dataCurta(v.regras.em)}`),
          )
        : null,
      v.harness
        ? h("div", { class: "pequeno-texto" }, v.harness.aplicado_em ? `Harness aplicado em ${dataCurta(v.harness.aplicado_em)}` : "Harness gerado, ainda não aplicado (aplique no PC).")
        : null,
    ),
  );
}
