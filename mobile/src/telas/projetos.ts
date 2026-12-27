/** Os workspaces e os projetos abertos no PC, e as notificações deste celular. */

import { avisarErro, tentar } from "../../../src/componentes/avisos.js";
import { caixa } from "../../../src/componentes/campos.js";
import { h, trocar } from "../../../src/dom.js";
import { t } from "../../../src/i18n.js";
import { avisosDoCelular, pc, type SituacaoAvisos } from "../api.js";
import { definir } from "../estado.js";

const cartaoDeLista = (rotulo: string, ...itens: HTMLElement[]) => h("section", { class: "cartao" }, h("span", { class: "rotulo" }, rotulo), h("ul", { class: "lista lista-toque" }, itens));

export function telaProjetos(): HTMLElement {
  const nome = (pasta: string) => pasta.split(/[\\/]/).pop() ?? pasta;
  // Criar e mudar um workspace é no PC; daqui, abrir e trabalhar nele.
  const workspaces = h("div");
  pc.listarWorkspaces()
    .then((itens) => (itens.length ? workspaces.replaceWith(cartaoDeLista(t("Workspaces"), ...itens.map((w) => linhaDeAbrir(w.pasta, w.nome, w.projetos.join(" · "))))) : workspaces.remove()))
    .catch(() => workspaces.remove());
  const projetos = cartaoDeLista(t("Projetos abertos no PC"), h("li", { class: "vazio" }, t("Carregando…")));
  pc.projetosRecentes()
    .then((pastas) => trocar(projetos.querySelector("ul")!, pastas.length ? pastas.map((p) => linhaDeAbrir(p, nome(p), p, "mono")) : h("li", { class: "vazio" }, t("Nenhum projeto aberto no PC ainda. Abra um lá primeiro."))))
    .catch(avisarErro);
  const avisos = h("div");
  void avisosDoCelular("situacao").then((s) => mostrarAvisos(avisos, s));
  return h("div", { class: "coluna" }, workspaces, projetos, avisos);
}

/** Uma linha que abre um projeto ou um workspace. */
export function linhaDeAbrir(pasta: string, nome: string, detalhe: string, fonte = ""): HTMLElement {
  const abrir = () => tentar(async () => definir({ projeto: await pc.abrirProjeto(pasta), tela: "tasks" }));
  return h(
    "li",
    null,
    h(
      "button",
      { class: "item-toque", onclick: abrir },
      h("div", null, h("strong", null, nome), detalhe ? h("span", { class: `pequeno-texto ${fonte}` }, detalhe) : null),
      h("span", { class: "seta" }, "›"),
    ),
  );
}

/** Liga e desliga as notificações deste celular. Fora do app do Android, não aparece. */
function mostrarAvisos(alvo: HTMLElement, s: SituacaoAvisos | null): void {
  if (!s) return trocar(alvo);
  const mudar = async (ligar: boolean) => {
    mostrarAvisos(alvo, await avisosDoCelular(ligar ? "ligar" : "desligar"));
    // A licença do Android abre por cima do app: na volta, confere a resposta.
    if (ligar) window.addEventListener("focus", () => void avisosDoCelular("situacao").then((nova) => mostrarAvisos(alvo, nova)), { once: true });
  };
  const texto = [
    h("strong", null, t("Avisar neste celular")),
    h("span", { class: "pequeno-texto" }, t("Uma notificação quando um agente termina, falha ou pergunta algo. O que você pede por aqui avisa na hora; o que começou no PC pode levar uns 15 minutos. Só no Wi-Fi do PC.")),
    s.ligado && !s.permitido ? h("span", { class: "aviso-script" }, t("O Android está bloqueando as notificações do Crivo. Libere nas configurações do celular, em Apps › Crivo.")) : null,
  ];
  trocar(alvo, h("section", { class: "cartao" }, caixa(texto, s.ligado, mudar, { class: "marcar" })));
}
