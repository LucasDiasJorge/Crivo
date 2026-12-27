/** A tela de conectar ao PC: pelo QR code ou digitando o endereço e o código. */

import { avisar, tentar } from "../../../src/componentes/avisos.js";
import { caixa, campo } from "../../../src/componentes/campos.js";
import { h } from "../../../src/dom.js";
import { t } from "../../../src/i18n.js";
import { conectar } from "../api.js";
import { sincronizarAparencia } from "../aparencia.js";
import { definir, estado } from "../estado.js";
import { lerConviteQr, lerQr, temCamera } from "../qr.js";

/** "Manter conectado", marcado por padrão (o celular é seu). */
let manterConectado = true;

const entrar = (endereco: string, codigo: string) =>
  tentar(async () => {
    await conectar(endereco, codigo, manterConectado);
    await sincronizarAparencia();
    definir({ endereco, tela: "projetos" });
  });

/** Lê o QR code do PC (Celular › Ligar) e conecta. */
const conectarPorQr = () =>
  tentar(async () => {
    const convite = lerConviteQr(await lerQr());
    if (convite) await entrar(convite.endereco, convite.codigo);
    else avisar(t("Esse QR code não é do Crivo. Use o de Celular › Ligar, no PC."), "erro");
  });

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
      caixa(
        [
          h("strong", null, t("Manter conectado")),
          h("span", { class: "pequeno-texto" }, t("Continua valendo quando o PC gerar um código novo. Para tirar, desconecte este celular no PC, em Celular.")),
        ],
        manterConectado,
        (sim) => (manterConectado = sim),
        { class: "marcar" },
      ),
    ),
    h(
      camera ? "details" : "section",
      { class: "cartao" },
      camera ? h("summary", null, t("Ou digite o endereço e o código")) : h("span", { class: "rotulo" }, t("Digite o que aparece no PC")),
      campo(t("Endereço do PC"), endereco),
      campo(t("Código de pareamento"), codigo),
      h("button", { class: `botao ${camera ? "secundario" : "primario"} largo`, onclick: () => entrar(endereco.value, codigo.value) }, t("Conectar")),
    ),
  );
}
