/** O que só esta janela lembra (localStorage). Sem ele, vale só até fechar. */

export function lembrado(chave: string): string | null {
  try {
    return localStorage.getItem(chave);
  } catch {
    return null;
  }
}

export function lembrar(chave: string, valor: string): void {
  try {
    localStorage.setItem(chave, valor);
  } catch {
    // Sem localStorage: fica só na memória de quem chamou.
  }
}
