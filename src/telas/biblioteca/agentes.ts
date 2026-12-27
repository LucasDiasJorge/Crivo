/** Dar um conceito a um agente do projeto aberto, ou tirar. */

import { recarregarProjeto } from "../../acoes/projeto.js";
import { api } from "../../api.js";
import { avisarErro } from "../../componentes/avisos.js";
import { definir, estado } from "../../estado.js";
import type { Papel } from "../../tipos.js";
import { conceitosDe } from "./consultas.js";

/** As gravações do projeto.json, uma de cada vez e na ordem dos cliques. */
let fila: Promise<unknown> = Promise.resolve();

export const esperarGravacoes = (): Promise<unknown> => fila;

/** Dá o conceito ao agente, ou tira. A tela muda na hora; se não gravar, volta ao que está no disco. */
export function alternarNoAgente(papel: Papel, id: string): void {
  const projeto = estado.projeto;
  const agente = estado.equipe.find((f) => f.papel === papel);
  if (!projeto || !agente) return;
  const atuais = conceitosDe(papel);
  const ajustes = { ...agente.config, conceitos: atuais.includes(id) ? atuais.filter((x) => x !== id) : [...atuais, id] };
  const config = { ...projeto.config, equipe: { ...projeto.config.equipe, [papel]: ajustes } };
  definir({ projeto: { ...projeto, config }, equipe: estado.equipe.map((f) => (f === agente ? { ...f, config: ajustes } : f)) }, false);
  fila = fila
    .then(() => api.salvarConfig(projeto.pasta, config))
    .catch(async (erro) => {
      avisarErro(erro);
      if (estado.projeto?.pasta === projeto.pasta) await recarregarProjeto();
    });
}
