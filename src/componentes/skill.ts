/** A skill de um agente: editar a do projeto ou voltar à que vem com o app. */

import { recarregarProjeto } from "../acoes/projeto.js";
import { api } from "../api.js";
import { h } from "../dom.js";
import { pastaAtual } from "../estado.js";
import { t } from "../i18n.js";
import type { VisaoAgente } from "../tipos.js";
import { avisar, tentar } from "./avisos.js";
import { redesenhar } from "./nao-salvo.js";

export function botoesDaSkill(f: VisaoAgente): HTMLElement {
  const fazer = (acao: () => Promise<string>) => async () => {
    await tentar(async () => {
      avisar(await acao());
      await recarregarProjeto();
    });
    redesenhar();
  };
  const personalizar = fazer(async () => t("Abrindo {caminho}", { caminho: await api.personalizarSkill(pastaAtual(), f.papel) }));
  const restaurar = fazer(async () => (await api.restaurarSkill(pastaAtual(), f.papel), t("Skill padrão restaurada.")));
  return h(
    "div",
    { class: "botoes" },
    h("button", { class: "botao fantasma pequeno", onclick: personalizar }, f.skill_personalizada ? t("Editar skill") : t("Personalizar skill")),
    f.skill_personalizada ? h("button", { class: "botao fantasma pequeno", onclick: restaurar }, t("Voltar ao padrão")) : null,
  );
}
