/** As telas chegam quando precisam: o app abre sem esperar pelo código de todas. */

export type Desenho = () => HTMLElement;

export class TelasSobDemanda<Nome extends string> {
  private readonly pedidas = new Map<Nome, Promise<unknown>>();
  private readonly prontas = new Map<Nome, Desenho>();

  constructor(private readonly buscar: Record<Nome, () => Promise<Desenho>>) {}

  /** O desenho da tela, ou `undefined` se ela ainda não chegou (`trazer`). */
  pronta(nome: Nome): Desenho | undefined {
    return this.prontas.get(nome);
  }

  /** Busca a tela, uma vez só. */
  trazer(nome: Nome): Promise<unknown> {
    let pedida = this.pedidas.get(nome);
    if (!pedida) this.pedidas.set(nome, (pedida = this.buscar[nome]().then((desenho) => this.prontas.set(nome, desenho))));
    return pedida;
  }

  /** Assim que a primeira tela aparece, busca as outras: o primeiro clique não espera. */
  trazerTodas(): void {
    const buscar = () => (Object.keys(this.buscar) as Nome[]).forEach((nome) => void this.trazer(nome));
    requestAnimationFrame(() => setTimeout(buscar));
  }
}
