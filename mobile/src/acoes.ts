/**
 * O que você faz numa task pelo celular: o mesmo do PC (src/acoes/da-task.ts), com as
 * frases mais curtas. As execuções rodam no PC, e a folha de progresso acompanha.
 */

import { acoesDaTask } from "../../src/acoes/da-task.js";
import { tentar } from "../../src/componentes/avisos.js";
import { nomeDaAcao } from "../../src/componentes/historico.js";
import { avisoDosTestes } from "../../src/componentes/verificacao.js";
import { t } from "../../src/i18n.js";
import type { Acao, VisaoTask } from "../../src/tipos.js";
import { pc } from "./api.js";
import { definir, estado, pasta } from "./estado.js";
import { acompanhar } from "./progresso.js";

function visao(): VisaoTask {
  if (!estado.visao) throw new Error(t("Nenhuma task aberta."));
  return estado.visao;
}

/** O texto do botão de cada agente e o título da folha enquanto ele trabalha. */
export const TITULOS: Record<Acao, string> = {
  perguntar: t("Perguntar sobre o escopo"),
  especificar: t("Pedir ao Especificador"),
  planejar: t("Pedir plano ao Planejador"),
  atualizar: t("Atualizar pelo código"),
  implementar: t("Implementar"),
  corrigir_verificacao: t("Corrigindo a verificação"),
  revisar: t("Revisar"),
  corrigir_revisao: t("Corrigindo os achados"),
  qa: t("Testar os critérios"),
  retestar_qa: t("Testando de novo o que faltava"),
  corrigir_qa: t("Corrigindo os critérios"),
  memoria: t("Pedir sugestões ao Arquivista"),
  scripts: nomeDaAcao("scripts"),
};

/** Toda pendência criada por aqui diz a mesma coisa. */
const VIRA_PENDENCIA = t("Vira uma pendência: não trava o gate e segue na descrição do PR.");

export const acoes = acoesDaTask({
  comandos: pc,
  pasta,
  visao,
  aberta: () => estado.visao?.task.id,
  mostrar: (v) => definir({ visao: v }),
  guardar: (v) => {
    if (estado.visao?.task.id !== v.task.id) return;
    estado.visao = v;
    const item = estado.projeto?.tasks.find((x) => x.id === v.task.id);
    if (item) item.tags = v.task.tags;
  },
  executando: () => (estado.acompanhando ? "" : null),
  acompanhar: async (titulo, pedir, { aviso, agente } = {}) => {
    const antes = visao();
    // O PC só confirma que começou: no fim, relê a task e conta como foi.
    const recarregar = async () => {
      await acoes.mudar(pc.abrirTask);
      return aviso?.(visao()) ?? avisoDosTestes(antes, visao());
    };
    return (await tentar(() => acompanhar(titulo, pedir, recarregar, agente ? () => void acoes.intervir() : undefined))) ?? false;
  },
  ocupar: (_titulo, fazer) => fazer(),
  salvarSpec: async () => {}, // aqui a spec se salva no botão
  podeExecutar: async () => true,
  frases: {
    titulos: TITULOS,
    verificacao: () => t("Verificação"),
    seguirSozinho: t("O PC avança pelas etapas enquanto os gates passam e para quando precisa de você. Ele nunca conclui a task nem commita."),
    avancarSemGate: { texto: t("Fica registrado no histórico da task."), campo: t("Por quê?"), confirmar: t("Avançar") },
    adiarAchado: VIRA_PENDENCIA,
    adiarCriterio: VIRA_PENDENCIA,
    adiarChecagem: VIRA_PENDENCIA,
    novaPendencia: VIRA_PENDENCIA,
    intervir: {
      rodando: () => t("O agente é parado e roda de novo já com isto."),
      parado: t("Vale para todos os agentes daqui em diante, acima do plano."),
      naSpec: t("Mudança de negócio: registrar também na spec"),
    },
  },
});
