/**
 * Telas de conectar, de projetos e do projeto (tasks, Entrada e análises) do
 * celular. O desenho segue o do PC: cartões, listas e os mesmos selos.
 */

import { avisar, avisarErro } from "../../../src/componentes/avisos.js";
import { perguntar } from "../../../src/componentes/dialogo.js";
import { filtroDeTags } from "../../../src/componentes/tags.js";
import { dataCurta, h } from "../../../src/dom.js";
import type { ItemDaEntrada, ResumoProjeto, VisaoAnalises } from "../../../src/tipos.js";
import { nomeEtapa } from "../../../src/tipos.js";
import { avisosDoCelular, conectar, pc, type SituacaoAvisos } from "../api.js";
import { sincronizarAparencia } from "../aparencia.js";
import { definir, estado, pasta } from "../estado.js";
import { lerConviteQr, lerQr, temCamera } from "../qr.js";
import { t } from "../../../src/i18n.js";

// --- Conectar --------------------------------------------------------------------

/** "Manter conectado", marcado por padrão (o celular é seu). */
let manterConectado = true;

async function entrar(endereco: string, codigo: string): Promise<void> {
  try {
    await conectar(endereco, codigo, manterConectado);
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
      avisar(t("Esse QR code não é do Crivo. Use o de Celular › Ligar, no PC."), "erro");
      return;
    }
    await entrar(convite.endereco, convite.codigo);
  } catch (erro) {
    avisarErro(erro);
  }
}

export function telaConectar(): HTMLElement {
  const endereco = h("input", { type: "text", inputmode: "url", placeholder: "192.168.0.12", value: estado.endereco });
  const codigo = h("input", { type: "text", placeholder: t("XXXX-XXXX"), autocapitalize: "characters" });
  const camera = temCamera();
  return h(
    "div",
    { class: "coluna" },
    h(
      "section",
      { class: "cartao" },
      h("h2", null, t("Conectar ao PC")),
      h("p", { class: "suave-texto" }, t("No PC: Crivo › Celular (ícone na barra lateral) › Ligar. Os dois precisam estar no mesmo Wi-Fi.")),
      camera ? h("button", { class: "botao primario largo", onclick: conectarPorQr }, t("Ler QR code")) : null,
      h(
        "label",
        { class: "marcar" },
        h("input", {
          type: "checkbox",
          checked: manterConectado,
          onchange: (e: Event) => (manterConectado = (e.target as HTMLInputElement).checked),
        }),
        h(
          "span",
          null,
          h("strong", null, t("Manter conectado")),
          h("span", { class: "pequeno-texto" }, t("Continua valendo quando o PC gerar um código novo. Para tirar, desconecte este celular no PC, em Celular.")),
        ),
      ),
    ),
    h(
      camera ? "details" : "section",
      { class: "cartao" },
      camera ? h("summary", null, t("Ou digite o endereço e o código")) : h("span", { class: "rotulo" }, t("Digite o que aparece no PC")),
      h("label", { class: "campo" }, h("span", null, t("Endereço do PC")), endereco),
      h("label", { class: "campo" }, h("span", null, t("Código de pareamento")), codigo),
      h("button", { class: `botao ${camera ? "secundario" : "primario"} largo`, onclick: () => entrar(endereco.value, codigo.value) }, t("Conectar")),
    ),
  );
}

// --- Projetos -----------------------------------------------------------------------

export function telaProjetos(): HTMLElement {
  const lista = h("ul", { class: "lista lista-toque" }, h("li", { class: "vazio" }, t("Carregando…")));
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
          : [h("li", { class: "vazio" }, t("Nenhum projeto aberto no PC ainda. Abra um lá primeiro."))]),
      ),
    )
    .catch(avisarErro);
  const workspaces = h("div");
  void desenharWorkspaces(workspaces);
  const avisos = h("div");
  void avisosDoCelular("situacao").then((s) => mostrarAvisos(avisos, s));
  return h("div", { class: "coluna" }, workspaces, h("section", { class: "cartao" }, h("span", { class: "rotulo" }, t("Projetos abertos no PC")), lista), avisos);
}

/** Liga e desliga as notificações deste celular. Fora do app do Android, não aparece. */
function mostrarAvisos(alvo: HTMLElement, s: SituacaoAvisos | null): void {
  if (!s) return alvo.replaceChildren();
  const mudar = async (ligar: boolean) => {
    mostrarAvisos(alvo, await avisosDoCelular(ligar ? "ligar" : "desligar"));
    // A licença do Android abre por cima do app: na volta, confere a resposta.
    if (ligar) window.addEventListener("focus", () => void avisosDoCelular("situacao").then((nova) => mostrarAvisos(alvo, nova)), { once: true });
  };
  alvo.replaceChildren(
    h(
      "section",
      { class: "cartao" },
      h(
        "label",
        { class: "marcar" },
        h("input", { type: "checkbox", checked: s.ligado, onchange: (e: Event) => void mudar((e.target as HTMLInputElement).checked) }),
        h(
          "span",
          null,
          h("strong", null, t("Avisar neste celular")),
          h("span", { class: "pequeno-texto" }, t("Uma notificação quando um agente termina, falha ou pergunta algo. O que você pede por aqui avisa na hora; o que começou no PC pode levar uns 15 minutos. Só no Wi-Fi do PC.")),
          s.ligado && !s.permitido ? h("span", { class: "aviso-script" }, t("O Android está bloqueando as notificações do Crivo. Libere nas configurações do celular, em Apps › Crivo.")) : null,
        ),
      ),
    ),
  );
}

/** Os workspaces do PC (criar e mudar é lá; daqui, abrir e trabalhar neles). */
async function desenharWorkspaces(alvo: HTMLElement): Promise<void> {
  // Um PC com o Crivo de antes dos workspaces não conhece o comando: nada a mostrar.
  const itens = await pc.listarWorkspaces().catch(() => []);
  if (!itens.length) {
    alvo.remove();
    return;
  }
  alvo.replaceWith(
    h(
      "section",
      { class: "cartao" },
      h("span", { class: "rotulo" }, t("Workspaces")),
      h("ul", { class: "lista lista-toque" }, itens.map((w) => linhaDeAbrir(w.pasta, w.nome, w.projetos.join(" · ")))),
    ),
  );
}

/** Uma linha que abre um projeto ou um workspace. */
function linhaDeAbrir(caminho: string, nome: string, detalhe: string): HTMLElement {
  return h(
    "li",
    null,
    h(
      "button",
      { class: "item-toque", onclick: () => void abrirProjeto(caminho) },
      h("div", null, h("strong", null, nome), detalhe ? h("span", { class: "pequeno-texto" }, detalhe) : null),
      h("span", { class: "seta" }, "›"),
    ),
  );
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
    const titulo = await perguntar({ titulo: t("Nova task"), campo: t("Título"), confirmar: t("Criar") });
    if (!titulo) return;
    try {
      definir({ visao: await pc.criarTask(pasta(), titulo), tela: "task" });
    } catch (erro) {
      avisarErro(erro);
    }
  };
  const { fileira, tasks } = filtroDeTags(projeto.pasta, projeto.tasks, () => definir({}));
  const ativas = tasks.filter((item) => item.etapa !== "concluida");
  const concluidas = tasks.filter((item) => item.etapa === "concluida");
  const linha = (item: ResumoProjeto["tasks"][number]) =>
    h(
      "li",
      null,
      h(
        "button",
        { class: "item-toque", onclick: () => void abrirTask(item.id) },
        h("span", { class: "nome" }, item.titulo),
        item.perguntas ? h("span", { class: "conta-perguntas", title: t("{perguntas} pergunta(s) esperando você", { perguntas: item.perguntas }) }, String(item.perguntas)) : null,
        h("span", { class: "etapa-mini" }, nomeEtapa(item.etapa)),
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
      h("div", { class: "cartao-topo" }, h("span", { class: "rotulo" }, t("Tasks")), h("button", { class: "botao secundario pequeno", onclick: nova }, t("+ nova"))),
      fileira,
      h(
        "ul",
        { class: "lista lista-toque" },
        ativas.length ? ativas.map(linha) : h("li", { class: "vazio" }, t("Nenhuma task em andamento.")),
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
                t("{v} Concluídas ({length})", { v: verConcluidas ? "▾" : "▸", length: concluidas.length }),
              ),
            )
          : null,
        verConcluidas ? concluidas.map(linha) : null,
      ),
    ),
    entrada,
    cartaoEscopo(projeto),
    analises,
  );
}

/** Num workspace, os projetos dele; num projeto, os workspaces de que faz parte. */
function cartaoEscopo(projeto: ResumoProjeto): HTMLElement | null {
  const itens = projeto.workspace
    ? projeto.workspace.projetos.filter((m) => m.existe).map((m) => linhaDeAbrir(m.pasta, m.nome, m.papel))
    : (projeto.workspaces ?? []).map((w) => linhaDeAbrir(w.pasta, w.nome, ""));
  if (!itens.length) return null;
  return h(
    "section",
    { class: "cartao" },
    h("span", { class: "rotulo" }, projeto.workspace ? t("Projetos do workspace") : t("Workspaces deste projeto")),
    h("ul", { class: "lista lista-toque" }, itens),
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
            h("span", { class: `selo ${i.origem === "jira" ? "destaque" : ""}` }, i.origem === "jira" ? t("Jira") : t("GitHub")),
            h("strong", { class: "mono" }, i.chave),
            i.mudou ? h("span", { class: "selo aviso" }, t("mudou")) : null,
          ),
          h("div", null, i.titulo),
          h("div", { class: "pequeno-texto" }, [i.estado, i.responsavel].filter(Boolean).join(" · ")),
        ),
        i.task_id
          ? h("button", { class: "botao fantasma pequeno", onclick: () => void abrirTask(i.task_id!) }, t("Abrir"))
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
              t("Criar task"),
            ),
      );
    alvo.replaceWith(
      h(
        "section",
        { class: "cartao" },
        h("div", { class: "cartao-topo" }, h("span", { class: "rotulo" }, t("Entrada · Jira e GitHub")), v.atualizado_em ? h("span", { class: "pequeno-texto" }, dataCurta(v.atualizado_em)) : null),
        v.itens.length ? h("ul", { class: "lista" }, v.itens.map(item)) : h("p", { class: "vazio" }, t("Nada na Entrada.")),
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
      h("span", { class: "rotulo" }, t("Harness e regras de negócio")),
      v.regras
        ? h(
            "div",
            null,
            h("strong", null, v.regras.titulo),
            h("div", { class: "pequeno-texto" }, t("{fluxos} fluxos · {regras} regras · {atencao_alta} riscos altos · {v}", { fluxos: v.regras.fluxos, regras: v.regras.regras, atencao_alta: v.regras.atencao_alta, v: dataCurta(v.regras.em) })),
          )
        : null,
      v.harness
        ? h("div", { class: "pequeno-texto" }, v.harness.aplicado_em ? t("Harness aplicado em {v}", { v: dataCurta(v.harness.aplicado_em) }) : t("Harness gerado, ainda não aplicado (aplique no PC)."))
        : null,
    ),
  );
}
