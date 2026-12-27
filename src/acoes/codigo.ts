/** O código da task: branch, cópia, desfazer, scripts e o que vai para o PR. */

import { api } from "../api.js";
import { avisar, avisarErro, tentar } from "../componentes/avisos.js";
import { confirmar } from "../componentes/dialogo.js";
import { definir, estado, pastaAtual, visaoAtual } from "../estado.js";
import { t } from "../i18n.js";
import type { Exportados, ProjetoAtualizado, ScriptDaTask } from "../tipos.js";
import { acompanhar, comPainel } from "./execucao.js";
import { recarregarProjeto } from "./projeto.js";
import { abrirTask, intervir, mudar, mudarCodigo } from "./task.js";

export async function criarBranch(nome: string, daPrincipal: boolean): Promise<void> {
  if (await mudar(api.criarBranch, nome, daPrincipal)) avisar(t("Você está na branch {nome}.", { nome }));
}

export async function criarCopia(nome: string): Promise<void> {
  const { id } = visaoAtual().task;
  await acompanhar(t("Criando a cópia do código"), () => api.criarCopia(pastaAtual(), id, nome), () => ({ texto: t("A task agora trabalha na cópia do código."), erro: false }), intervir);
}

export async function tirarCopia(): Promise<void> {
  if (await mudar(api.tirarCopia)) avisar(t("A cópia saiu. A branch continua."));
}

/** Desfaz a última execução do Desenvolvedor, depois de confirmar; se ela já foi desfeita, refaz. */
export async function voltarAtras(): Promise<void> {
  const ultima = visaoAtual().voltar_atras;
  if (!ultima) return;
  const { desfeito: refazer, arquivos, total } = ultima;
  if (!refazer) {
    const nomes = arquivos.join(", ") + (total > arquivos.length ? "…" : "");
    const ok = await confirmar(
      t("Desfazer a última execução?"),
      t("{n} arquivo(s) voltam ao que eram antes dela ({nomes}), inclusive o que você tiver mudado neles enquanto ela rodava. Dá para refazer depois.", { n: total, nomes }),
      t("Desfazer"),
    );
    if (!ok) return;
  }
  await mudarCodigo(refazer ? t("Refazendo") : t("Desfazendo"), refazer ? t("Execução refeita.") : t("Execução desfeita."), api.voltarAtras, refazer);
}

/** Traz a branch principal do remoto para estes repositórios da pasta aberta. */
export async function atualizarComAPrincipal(repositorios: string[]): Promise<ProjetoAtualizado[]> {
  const titulo = t("Atualizando com a branch principal");
  let feitos: ProjetoAtualizado[] = [];
  try {
    feitos = await comPainel(titulo, estado.projeto?.nome ?? "Crivo", () => api.atualizarComAPrincipal(pastaAtual(), repositorios), () => t("{nome}: pronto.", { nome: titulo }), estado.visao ? intervir : undefined);
    definir({});
  } catch (erro) {
    avisarErro(erro);
  }
  await recarregarProjeto();
  // O código mudou embaixo da task aberta: o gate dela mostra o que rodar de novo.
  if (estado.tela === "task" && estado.visao) await abrirTask(estado.visao.task.id);
  return feitos;
}

// --- Os scripts da Concluída e os testes do QA ----------------------------------------------

/** Simula ou roda um script pedido na Concluída. Rodar de verdade pede confirmação. */
export async function rodarScript(s: ScriptDaTask, valores: Record<string, string>, simular: boolean): Promise<void> {
  if (!simular && !(await confirmar(t("Rodar {titulo} de verdade?", { titulo: s.titulo }), avisoDeRodar(s, valores), t("Rodar")))) return;
  const { id } = visaoAtual().task;
  const titulo = simular ? t("Simulando {arquivo}", { arquivo: s.arquivo }) : t("Rodando {arquivo}", { arquivo: s.arquivo });
  await acompanhar(
    titulo,
    () => api.rodarScript(pastaAtual(), id, s.nome, valores, simular),
    (v) => {
      const u = v.task.scripts.find((x) => x.nome === s.nome)?.ultima;
      if (u?.parada) return { texto: t("Script parado no meio."), erro: true };
      if (u?.ok) return { texto: simular ? t("Simulado: nada mudou.") : t("O script rodou."), erro: false };
      return { texto: t("O script falhou: veja a saída."), erro: true };
    },
    intervir,
  );
}

/** O que você precisa saber antes de rodar de verdade: não tem volta, com que valores e sem ter simulado. */
function avisoDeRodar(s: ScriptDaTask, valores: Record<string, string>): string {
  const u = s.ultima;
  const simulou = u?.simulacao && u.ok && s.argumentos.every((a) => (u.valores[a.nome] ?? "") === (valores[a.nome] ?? ""));
  const argumentos = s.argumentos.filter((a) => valores[a.nome]).map((a) => `${a.nome} = ${valores[a.nome]}`).join(", ");
  return [
    t("Ele muda dados de verdade, e o Crivo não tem como desfazer."),
    argumentos && t("Argumentos: {argumentos}.", { argumentos }),
    s.simula && !simulou && t("Você ainda não simulou com estes valores."),
  ]
    .filter(Boolean)
    .join(" ");
}

export async function apagarScript(s: ScriptDaTask): Promise<void> {
  const sim = await confirmar(t("Apagar {titulo}?", { titulo: s.titulo }), t("O arquivo {arquivo} sai da task. O que ele já fez continua feito.", { arquivo: s.arquivo }), t("Apagar"));
  if (sim) await mudar(api.apagarScript, s.nome);
}

/** Leva os testes do QA para uma pasta do projeto. */
export async function exportarScripts(destino: string): Promise<Exportados | undefined> {
  const feito = await tentar(() => api.exportarScripts(pastaAtual(), visaoAtual().task.id, destino));
  if (feito) avisar(t("{n} teste(s) em {pasta}.", { n: feito.arquivos.length, pasta: feito.pasta }));
  return feito;
}

// --- Copiar -----------------------------------------------------------------------------------

export async function copiarComando(comando: string): Promise<void> {
  await tentar(async () => {
    await navigator.clipboard.writeText(comando);
    avisar(t("Comando copiado."));
  });
}

export async function copiarEvidencias(): Promise<void> {
  await tentar(async () => {
    await navigator.clipboard.writeText(await api.tabelaEvidencias(pastaAtual(), visaoAtual().task.id));
    avisar(t("Tabela copiada em Markdown. Cole no PR."));
  });
}
