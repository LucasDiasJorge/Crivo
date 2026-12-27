/** O que as partes da Biblioteca perguntam: quem usa cada conceito e o que o pacote inicial ainda tem a dar. */

import { estado } from "../../estado.js";
import { t, traduzir } from "../../i18n.js";
import type { Conceito, Papel, VisaoBiblioteca } from "../../tipos.js";

/** O item "Pacote inicial" da lista (o id de um conceito nunca tem "*"). */
export const PACOTE = "*pacote";

/** Os ids que o agente aplica no projeto aberto (projeto.json › equipe). */
export function conceitosDe(papel: Papel): string[] {
  return estado.projeto?.config.equipe[papel]?.conceitos ?? estado.equipe.find((f) => f.papel === papel)?.config.conceitos ?? [];
}

/** Os agentes do projeto aberto que aplicam o conceito. */
export function usadoPor(id: string): string[] {
  return estado.equipe.filter((f) => conceitosDe(f.papel).includes(id)).map((f) => traduzir(f.nome));
}

/** Os agentes que recebem o conceito no pacote inicial. */
export function sugeridoPara(b: VisaoBiblioteca, id: string): string[] {
  return b.pacote.filter((p) => p.conceitos.includes(id)).map((p) => traduzir(p.nome));
}

/** O que o pacote ainda tem a dar, ou `null` se não falta nada. */
export function pacotePendente(b: VisaoBiblioteca): { naBiblioteca: boolean; naEquipe: boolean } | null {
  const naBiblioteca = b.pacote.some((p) => p.conceitos.some((id) => !b.conceitos.some((c) => c.id === id)));
  // Só em projeto preparado: antes disso, a .memoria ainda não existe (nem o .gitignore dela).
  const naEquipe = !!estado.projeto?.preparado && b.pacote.some((p) => p.conceitos.some((id) => !conceitosDe(p.papel).includes(id)));
  return naBiblioteca || naEquipe ? { naBiblioteca, naEquipe } : null;
}

export function existe(b: VisaoBiblioteca, chave: string): boolean {
  return chave === PACOTE ? !!pacotePendente(b) : [...b.conceitos, ...b.exemplos].some((c) => c.id === chave);
}

/** O que está no editor: como era e como está. */
export interface Rascunho {
  original: Conceito;
  atual: Conceito;
}

export function mudou({ original, atual }: Rascunho): boolean {
  return original.titulo !== atual.titulo || original.fonte !== atual.fonte || original.texto !== atual.texto;
}

/** "~120 tokens", na conta de quatro caracteres por token. */
export function tamanhoEmTokens(...textos: string[]): string {
  return t("~{tokens} tokens", { tokens: textos.reduce((soma, texto) => soma + Math.ceil(texto.length / 4), 0) });
}
