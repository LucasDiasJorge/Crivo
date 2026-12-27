/** O que você digitou na spec e o editor ainda não gravou: ele espera você parar de digitar. */

let gravar: (() => Promise<void>) | null = null;

/** `null` = nada pendente. */
export function definirSpecPendente(aoGravar: (() => Promise<void>) | null): void {
  gravar = aoGravar;
}

/** Antes de algo mudar o spec.md por fora do editor: o que você digitou vai primeiro. */
export async function salvarSpecPendente(): Promise<void> {
  await gravar?.();
}
