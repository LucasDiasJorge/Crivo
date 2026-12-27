/**
 * Tela de início, enxuta de propósito: uma saudação e abrir um projeto (pasta) ou um workspace,
 * ou voltar a um projeto recente. O que é raro (controlar outro PC) abre em um
 * diálogo; a apresentação do app fica no guia (componentes/onboard.ts).
 */

import { abrirProjeto, escolherProjeto } from "../acoes/projeto.js";
import { api } from "../api.js";
import { avisarErro } from "../componentes/avisos.js";
import { linhaAbrir, nomeDaPasta } from "../componentes/lista-projetos.js";
import { saudacao } from "../componentes/saudacao.js";
import { abrirListaDeWorkspaces } from "../componentes/workspaces.js";
import { h, porId, trocar } from "../dom.js";
import { estado } from "../estado.js";
import { t } from "../i18n.js";

/** Quantos recentes aparecem antes do "Mostrar todos". */
const RECENTES_A_VISTA = 5;

export function desenharInicio(): HTMLElement {
  const outroPc = estado.outroPc;
  return h(
    "div",
    { class: "inicio" },
    h(
      "div",
      { class: "inicio-caixa" },
      saudacao(),
      outroPc
        ? h("p", { class: "aviso-outro-pc" }, t("Controlando o Crivo de {endereco}: os projetos e o trabalho são de lá.", { endereco: outroPc.endereco }))
        : null,
      h(
        "div",
        { class: "botoes" },
        // O diálogo de pastas é o deste PC: controlando outro, só os recentes de lá.
        outroPc ? null : h("button", { class: "botao primario", onclick: escolherProjeto }, t("Abrir projeto…")),
        h("button", { class: "botao secundario", onclick: abrirListaDeWorkspaces }, t("Abrir workspace…")),
      ),
      h("section", { class: "inicio-recentes" }, h("span", { class: "rotulo" }, outroPc ? t("Projetos abertos no outro PC") : t("Recentes")), listaDeRecentes()),
      h(
        "div",
        { class: "inicio-pe" },
        outroPc
          ? h("button", { class: "botao fantasma pequeno", onclick: () => void api.outroPcDesconectar().catch(avisarErro) }, t("Desconectar do outro PC"))
          : h("button", { class: "botao fantasma pequeno", onclick: abrirDialogoOutroPc }, t("Controlar outro PC…")),
      ),
    ),
  );
}

/** Os projetos recentes. Chegam depois de desenhar (a tela aparece na hora). */
function listaDeRecentes(): HTMLElement {
  const corpo = h("div", null);
  const mostrar = (pastas: string[], quantos: number) =>
    trocar(
      corpo,
      h(
        "ul",
        { class: "lista-abrir" },
        pastas.slice(0, quantos).map((pasta) => linhaAbrir({ icone: "pasta", nome: nomeDaPasta(pasta), detalhe: pasta, caminho: true, abrir: () => void abrirProjeto(pasta) })),
      ),
      pastas.length > quantos
        ? h("button", { class: "botao fantasma pequeno", onclick: () => mostrar(pastas, pastas.length) }, t("Mostrar todos ({n})", { n: pastas.length }))
        : null,
    );
  api
    .projetosRecentes()
    .then((pastas) => (pastas.length ? mostrar(pastas, RECENTES_A_VISTA) : trocar(corpo, h("p", { class: "vazio" }, t("Nenhum projeto aberto ainda.")))))
    .catch(() => trocar(corpo, h("p", { class: "vazio" }, t("Abra pelo app para ver os projetos recentes."))));
  return corpo;
}

/**
 * Controlar o Crivo de outro PC (como o celular faz): lá, Celular › Ligar mostra
 * o endereço, o código e o QR code; aqui, digite os dois ou cole o link do QR.
 */
function abrirDialogoOutroPc(): void {
  const dialogo = porId<HTMLDialogElement>("dialogo");
  const endereco = h("input", { type: "text", placeholder: t("192.168.0.12 ou o link crivo://conectar?…") });
  const codigo = h("input", { type: "text", placeholder: t("XXXX-XXXX") });
  const conectar = async () => {
    try {
      await api.outroPcConectar(endereco.value, codigo.value);
      // A página recarrega pelo evento "outro-pc" (main.ts).
    } catch (erro) {
      avisarErro(erro);
    }
  };
  trocar(
    dialogo,
    h(
      "form",
      { method: "dialog", onsubmit: (e: Event) => (e.preventDefault(), void conectar()) },
      h("h2", null, t("Controlar outro PC")),
      h(
        "p",
        { class: "suave-texto" },
        t("Use este Crivo como controle remoto de outro, na mesma rede: no outro PC, Celular › Ligar. O Claude e os projetos ficam lá; daqui você conduz as tasks. Variáveis de ambiente e o token do Jira não passam pela rede."),
      ),
      h("label", { class: "campo" }, h("span", null, t("Endereço (ou link do QR code)")), endereco),
      h("label", { class: "campo" }, h("span", null, t("Código de pareamento")), codigo),
      h(
        "div",
        { class: "botoes", style: "justify-content:flex-end" },
        h("button", { type: "button", class: "botao secundario", onclick: () => dialogo.close() }, t("Cancelar")),
        h("button", { type: "submit", class: "botao primario" }, t("Conectar")),
      ),
    ),
  );
  dialogo.showModal();
  endereco.focus();
}
