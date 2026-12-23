/**
 * Tela de início: abrir um projeto (pasta) ou um workspace, ou voltar a um recente.
 */

import { abrirProjeto, escolherProjeto } from "../acoes.js";
import { api } from "../api.js";
import { avisarErro } from "../componentes/avisos.js";
import { nomeDaPasta } from "../componentes/lista-projetos.js";
import { cartaoWorkspaces } from "../componentes/workspaces.js";
import { h } from "../dom.js";
import { estado } from "../estado.js";
import { t } from "../i18n.js";

export function desenharInicio(): HTMLElement {
  const recentes = h("ul", { class: "lista" });

  // Busca os recentes depois de desenhar (a tela aparece na hora).
  api
    .projetosRecentes()
    .then((pastas) => {
      if (!pastas.length) {
        recentes.replaceWith(h("p", { class: "vazio" }, t("Nenhum projeto aberto ainda.")));
        return;
      }
      recentes.replaceChildren(
        ...pastas.map((pasta) =>
          h(
            "li",
            null,
            h("div", null, h("strong", null, nomeDaPasta(pasta)), h("div", { class: "pequeno-texto mono" }, pasta)),
            h("button", { class: "botao secundario pequeno", onclick: () => abrirProjeto(pasta) }, t("Abrir")),
          ),
        ),
      );
    })
    .catch(() => recentes.replaceWith(h("p", { class: "vazio" }, t("Abra pelo app para ver os projetos recentes."))));

  return h(
    "div",
    { class: "inicio" },
    h(
      "div",
      { class: "inicio-caixa" },
      h("span", { class: "rotulo" }, t("Crivo")),
      h("h1", null, t("Entregas padronizadas, sem ruído.")),
      h(
        "p",
        { class: "suave-texto" },
        t("Spec primeiro, gates em cada etapa, QA com evidência e code review contra as regras do seu projeto. A IA trabalha em papéis fechados; quem decide é você."),
      ),
      estado.outroPc
        ? h("p", { class: "aviso-outro-pc" }, t("Controlando o Crivo de {endereco}: os projetos e o trabalho são de lá.", { endereco: estado.outroPc.endereco }))
        : h("div", { class: "botoes" }, h("button", { class: "botao primario", onclick: escolherProjeto }, t("Abrir projeto…"))),
      h(
        "div",
        { class: "principios" },
        h("div", null, h("strong", null, t("SDD com gates")), t("Cada etapa só termina quando o gate passa. Checagens locais: não gastam token.")),
        h("div", null, h("strong", null, t("Evidência, não promessa")), t("O QA testa cada critério e devolve uma tabela pronta para o PR.")),
        h("div", null, h("strong", null, t("Memória sob controle")), t("Decisões vão para .memoria/ só no fim da task, se você pedir.")),
      ),
      cartaoWorkspaces(),
      h("section", { class: "cartao" }, h("span", { class: "rotulo" }, estado.outroPc ? t("Projetos abertos no outro PC") : t("Recentes")), recentes),
      cartaoOutroPc(),
    ),
  );
}

/**
 * Controlar o Crivo de outro PC (como o celular faz): lá, Celular › Ligar mostra
 * o endereço, o código e o QR code; aqui, digite os dois ou cole o link do QR.
 */
function cartaoOutroPc(): HTMLElement {
  if (estado.outroPc) {
    return h(
      "section",
      { class: "cartao suave" },
      h("span", { class: "rotulo" }, t("Outro PC")),
      h("p", { class: "suave-texto" }, t("Conectado a {endereco}. Desconecte para voltar aos projetos deste PC.", { endereco: estado.outroPc.endereco })),
      h("div", { class: "botoes" }, h("button", { class: "botao secundario", onclick: () => void api.outroPcDesconectar().catch(avisarErro) }, t("Desconectar"))),
    );
  }
  const endereco = h("input", { type: "text", placeholder: t("192.168.0.12 ou o link crivo://conectar?…") }) as HTMLInputElement;
  const codigo = h("input", { type: "text", placeholder: t("XXXX-XXXX") }) as HTMLInputElement;
  const conectar = async () => {
    try {
      await api.outroPcConectar(endereco.value, codigo.value);
      // A página recarrega pelo evento "outro-pc" (main.ts).
    } catch (erro) {
      avisarErro(erro);
    }
  };
  return h(
    "section",
    { class: "cartao suave" },
    h("span", { class: "rotulo" }, t("Controlar outro PC")),
    h(
      "p",
      { class: "suave-texto" },
      t("Use este Crivo como controle remoto de outro, na mesma rede: no outro PC, Celular › Ligar. O Claude e os projetos ficam lá; daqui você conduz as tasks. Variáveis de ambiente e o token do Jira não passam pela rede."),
    ),
    h("div", { class: "campos" }, h("label", { class: "campo" }, h("span", null, t("Endereço (ou link do QR code)")), endereco), h("label", { class: "campo" }, h("span", null, t("Código de pareamento")), codigo)),
    h("div", { class: "botoes" }, h("button", { class: "botao secundario", onclick: conectar }, t("Conectar"))),
  );
}
