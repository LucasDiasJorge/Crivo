/**
 * A folha que sobe do pé da tela enquanto o PC roda um agente (ou os testes).
 *
 * O celular não espera a resposta da execução (pode levar minutos e o celular
 * pode dormir): pede para começar, e então pergunta ao PC a cada 1,5 s o que
 * mudou (`GET /api/progresso`). Quando o PC diz que terminou, recarrega a task.
 *
 * `geracao` conta as execuções no PC: só consideramos terminada a execução
 * cuja geração é maior que a de antes do pedido (e não uma anterior).
 */

import { avisar } from "../../src/componentes/avisos.js";
import { linhaDaExecucao } from "../../src/componentes/pensamento.js";
import { h, porId, trocar } from "../../src/dom.js";
import { avisosDoCelular, pc, progresso } from "./api.js";
import { definir } from "./estado.js";
import { t, traduzir } from "../../src/i18n.js";

const INTERVALO_MS = 1500;
/** Se a execução não começar em 10 s, desistimos de esperar (o PC recusou ou caiu). */
const ESPERA_INICIO_MS = 10_000;

/**
 * Pede uma execução e acompanha até o fim.
 * `pedir` faz a chamada que começa (executar / rodar_verificacao).
 * `aoTerminar` recarrega a task e, se houver o que contar, troca o aviso de "Pronto".
 */
export async function acompanhar(titulo: string, pedir: () => Promise<unknown>, aoTerminar: () => Promise<{ texto: string; erro: boolean } | null>, aoIntervir?: () => void): Promise<void> {
  const antes = (await progresso(0)).geracao;
  await pedir(); // erro aqui (ex.: já há execução) sobe para quem chamou
  definir({ acompanhando: true });
  // O celular pode dormir ou você pode sair do app: a notificação avisa no fim.
  void avisosDoCelular("acompanhar");

  const folha = porId("progresso");
  const log = h("ol", { class: "execucao-log" });
  const tempo = h("span", { class: "pequeno-texto" }, t("0s"));
  trocar(
    folha,
    h(
      "div",
      { class: "execucao-topo" },
      h("div", { class: "botoes" }, h("span", { class: "giro" }), h("strong", null, titulo), tempo),
      h(
        "div",
        { class: "botoes" },
        aoIntervir ? h("button", { class: "botao secundario pequeno", onclick: aoIntervir }, t("Intervir")) : null,
        h("button", { class: "botao perigo pequeno", onclick: () => void pc.pararExecucao().then(() => avisar(t("Pedido de parar enviado."))) }, t("Parar")),
      ),
    ),
    log,
  );
  folha.hidden = false;

  const inicio = Date.now();
  let linhas = 0;
  let comecou = false;
  let fim: { erro: string | null } | null = null;
  try {
    for (;;) {
      await new Promise((r) => setTimeout(r, INTERVALO_MS));
      tempo.textContent = `${Math.round((Date.now() - inicio) / 1000)}s`;
      const d = await progresso(comecou ? linhas : 0);
      if (d.geracao <= antes) {
        if (Date.now() - inicio > ESPERA_INICIO_MS) throw new Error(t("A execução não começou no PC."));
        continue;
      }
      if (!comecou) {
        comecou = true;
        linhas = 0;
      }
      log.append(...d.linhas.map(linhaDaExecucao));
      linhas += d.linhas.length;
      log.scrollTop = log.scrollHeight;
      if (d.executando === null) {
        fim = d;
        break;
      }
    }
  } finally {
    folha.hidden = true;
    definir({ acompanhando: false });
    const aviso = await aoTerminar();
    if (fim?.erro) avisar(traduzir(fim.erro), "erro");
    else if (fim) avisar(aviso?.texto ?? t("Pronto."), aviso?.erro ? "erro" : "info");
  }
}
