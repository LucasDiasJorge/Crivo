/**
 * O aviso de versão nova, no pé da barra lateral (atualizacao.rs).
 *
 * É um elemento só, que a lateral reaproveita a cada redesenho. Quando a
 * resposta chega, só ele muda: redesenhar a tela apagaria o que está digitado e
 * ainda não foi salvo.
 */

import { api } from "../api.js";
import { h, trocar } from "../dom.js";
import { t } from "../i18n.js";
import type { NovaVersao } from "../tipos.js";
import { avisar, avisarErro } from "./avisos.js";
import { confirmar } from "./dialogo.js";
import { icone } from "./icones.js";

/** O app pode ficar aberto por dias: pergunta de novo de tempos em tempos. */
const INTERVALO = 60 * 60 * 1000;

export const avisoDeVersao = h("div", { class: "lateral-atualizacao", role: "status", hidden: true });

/** A versão instalada, na linha dos ícones; o clique procura atualização. Como o aviso, é um elemento só. */
export const versaoDoApp = h("button", { class: "lateral-versao", hidden: true, onclick: () => void procurarAgora() });

/** A versão que foi dispensada em "Depois" (só até fechar o app). */
let dispensada = "";

export function iniciarAtualizacao(): void {
  const verificar = async () => {
    try {
      const nova = await api.verificarAtualizacao();
      if (nova && nova.versao !== dispensada) mostrar(nova);
    } catch {
      // Sem internet ou GitHub fora: fica quieto e tenta na próxima.
    }
  };
  void api
    .versaoApp()
    .then((versao) => {
      const dica = t("Versão {versao} · Procurar atualização", { versao });
      versaoDoApp.textContent = `v${versao}`;
      versaoDoApp.title = dica;
      versaoDoApp.setAttribute("aria-label", dica);
      versaoDoApp.hidden = false;
    })
    .catch(() => {}); // Fora do app (navegador comum) não há versão para mostrar.
  void verificar();
  setInterval(() => void verificar(), INTERVALO);
}

/** O dev pediu: ao contrário da conferência automática, diz o resultado e o erro. */
async function procurarAgora(): Promise<void> {
  const versao = versaoDoApp.textContent;
  versaoDoApp.disabled = true;
  versaoDoApp.textContent = "…"; // Não há largura para uma palavra ao lado dos ícones.
  try {
    const nova = await api.verificarAtualizacao();
    if (nova) mostrar(nova);
    else avisar(t("O Crivo já está na última versão."));
  } catch (erro) {
    avisarErro(erro);
  } finally {
    versaoDoApp.disabled = false;
    versaoDoApp.textContent = versao;
  }
}

function mostrar(nova: NovaVersao): void {
  // Baixando: não troca o botão no meio do caminho.
  if (avisoDeVersao.getAttribute("aria-busy") === "true") return;

  const principal = h(
    "button",
    { class: "botao primario pequeno", onclick: () => void (nova.instala ? instalar() : abrirPagina()) },
    nova.instala ? t("Atualizar") : t("Baixar"),
  );

  const instalar = async () => {
    const sim = await confirmar(
      t("Atualizar para a versão {versao}?", { versao: nova.versao }),
      t("O Crivo baixa o instalador, confere o arquivo, fecha e abre a instalação. Antes, salve o que ainda não estiver salvo."),
      t("Atualizar"),
    );
    if (!sim) return;
    avisoDeVersao.setAttribute("aria-busy", "true");
    principal.disabled = true;
    principal.textContent = t("Baixando…");
    try {
      await api.instalarAtualizacao(); // deu certo: o app fecha sozinho
    } catch (erro) {
      avisarErro(erro);
      avisoDeVersao.removeAttribute("aria-busy");
      principal.disabled = false;
      principal.textContent = t("Atualizar");
    }
  };

  const depois = h(
    "button",
    {
      class: "icone-botao",
      title: t("Depois"),
      "aria-label": t("Depois"),
      onclick: () => {
        dispensada = nova.versao;
        avisoDeVersao.hidden = true;
      },
    },
    icone("fechar", 14),
  );
  trocar(
    avisoDeVersao,
    h("div", { class: "topo" }, h("strong", null, t("Nova versão {versao}", { versao: nova.versao })), depois),
    h("div", { class: "botoes" }, principal, h("button", { class: "link", onclick: () => void abrirPagina() }, t("Ver o que mudou"))),
  );
  avisoDeVersao.hidden = false;
}

async function abrirPagina(): Promise<void> {
  try {
    await api.abrirPaginaDaVersao();
  } catch (erro) {
    avisarErro(erro);
  }
}
