/** Abrir, preparar e reler o projeto, e trocar de tela. */

import { api } from "../api.js";
import { avisar, tentar } from "../componentes/avisos.js";
import { definir, estado, pastaAtual, type Tela } from "../estado.js";
import { t } from "../i18n.js";
import type { Papel } from "../tipos.js";

export async function abrirProjeto(pasta: string): Promise<void> {
  await tentar(async () => {
    const projeto = await api.abrirProjeto(pasta);
    const equipe = projeto.preparado ? await api.listarEquipe(pasta) : [];
    // No outro PC a Entrada não chega por evento: lê a deste projeto agora.
    const entrada = estado.outroPc ? await api.lerEntrada(pasta).catch(() => null) : estado.entrada;
    definir({ projeto, equipe, entrada, visao: null, etapaVista: null, tela: "projeto" });
  });
}

export async function escolherProjeto(): Promise<void> {
  const pasta = await tentar(() => api.escolherPasta());
  if (pasta) await abrirProjeto(pasta);
}

/** Relê o projeto (lista de tasks, contexto) sem mudar de tela. */
export async function recarregarProjeto(): Promise<void> {
  if (!estado.projeto) return;
  await tentar(async () => {
    const pasta = pastaAtual();
    definir({ projeto: await api.abrirProjeto(pasta), equipe: await api.listarEquipe(pasta) });
  });
}

export async function prepararProjeto(criarClaudeMd: boolean): Promise<void> {
  await tentar(async () => {
    const projeto = await api.prepararProjeto(pastaAtual(), criarClaudeMd);
    definir({ projeto, equipe: await api.listarEquipe(projeto.pasta) });
    avisar(t("Projeto preparado. A memória fica em .memoria/"));
  });
}

export function irPara(tela: Exclude<Tela, "task" | "agente">): void {
  definir({ tela, visao: null, etapaVista: null });
}

export function abrirAgente(papel: Papel): void {
  definir({ tela: "agente", agente: papel, visao: null, etapaVista: null });
}

export async function abrirArquivo(relativo: string): Promise<void> {
  await tentar(() => api.abrirArquivo(pastaAtual(), relativo));
}
