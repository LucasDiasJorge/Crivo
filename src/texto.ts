/** Procurar em textos do jeito que se digita: sem acento, sem maiúscula e em qualquer ordem. */

export const semAcento = (s: string): string => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

/** As palavras da pesquisa, prontas para comparar. */
export const palavrasDe = (pesquisa: string): string[] => semAcento(pesquisa).split(/\s+/).filter(Boolean);

/** Os campos têm, juntos, todas as palavras da pesquisa? */
export function temTodasAsPalavras(campos: string[], pesquisa: string): boolean {
  const alvo = semAcento(campos.join(" "));
  return palavrasDe(pesquisa).every((palavra) => alvo.includes(palavra));
}
