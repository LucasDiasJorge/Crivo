/** Liberar mais gasto numa task que chegou ao teto: o mesmo diálogo no PC e no celular. */

import { custo } from "../dom.js";
import type { VisaoTask } from "../tipos.js";
import { avisar } from "./avisos.js";
import { perguntar } from "./dialogo.js";
import { t } from "../i18n.js";

/** Pergunta o teto novo desta task, em dólares. `null` se você cancelou. */
export async function perguntarTeto(v: VisaoTask): Promise<number | null> {
  const teto = v.teto_usd ?? 0;
  // Sugere o teto de novo em cima do que já foi: quem não quiser pensar só confirma.
  const sugestao = Math.ceil(v.custo_usd + teto);
  const r = await perguntar({
    titulo: t("Liberar mais gasto"),
    texto: t("A task já gastou {custo}. O teto novo vale só para ela.", { custo: custo(v.custo_usd) }),
    campo: t("Teto novo, em dólares"),
    valorInicial: String(sugestao),
    confirmar: t("Liberar"),
  });
  if (r === null) return null;
  const valor = Number(r.replace(",", "."));
  if (Number.isFinite(valor) && valor > v.custo_usd) return valor;
  avisar(t("Escreva um número maior que o que a task já gastou."), "erro");
  return null;
}
