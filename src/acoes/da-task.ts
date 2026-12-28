/**
 * O que você faz numa task, igual no PC e no celular: perguntar o que falta, mandar o
 * comando ao Rust e mostrar como a task ficou.
 *
 * O que muda entre os dois chega pela `TelaDaTask`: quem leva o comando, onde a task
 * aparece, como se acompanha uma execução e as frases (no celular, mais curtas).
 */

import type { Comandos } from "../comandos.js";
import { type Aviso, avisar, tentar } from "../componentes/avisos.js";
import { confirmar, perguntar, perguntarMais } from "../componentes/dialogo.js";
import { abrirReiniciar } from "../componentes/reiniciar.js";
import { abrirReject } from "../componentes/reject.js";
import { perguntarTeto } from "../componentes/teto.js";
import { t, traduzir } from "../i18n.js";
import type { Acao, AjusteCriterio, AnexosDaTask, DecisaoAchado, ItemMemoria, Marca, ProvaDaMarca, RespostaPergunta, TipoPendencia, VisaoTask } from "../tipos.js";

export interface TelaDaTask {
  comandos: Comandos;
  pasta: () => string;
  /** A task aberta. */
  visao: () => VisaoTask;
  /** O id dela, ou `undefined` se nenhuma está aberta. */
  aberta: () => string | undefined;
  mostrar: (visao: VisaoTask) => void;
  /** Se a task ainda é a aberta, guarda sem redesenhar: o que você está escrevendo não perde o foco. */
  guardar: (visao: VisaoTask, pasta: string) => void;
  /** O que está rodando agora, ou `null`. */
  executando: () => string | null;
  /** Roda algo demorado com o progresso à mostra e, no fim, mostra a task. Devolve se deu certo. */
  acompanhar: (titulo: string, pedir: () => Promise<VisaoTask>, opcoes?: { aviso?: (v: VisaoTask) => Aviso | null; agente?: boolean }) => Promise<boolean>;
  /** Roda algo que mexe no código: enquanto dura, nada mais roda. */
  ocupar: <T>(titulo: string, fazer: () => Promise<T>) => Promise<T>;
  /** O que você digitou na spec e ainda não foi gravado vai primeiro. */
  salvarSpec: () => Promise<void>;
  /** A última pergunta antes de chamar um agente. */
  podeExecutar: (acao: Acao) => Promise<boolean>;
  frases: Frases;
}

export interface Frases {
  /** O título da execução de cada ação. */
  titulos: Record<Acao, string>;
  verificacao: (v: VisaoTask) => string;
  seguirSozinho: string;
  avancarSemGate: { texto: string; campo: string; confirmar: string };
  descartarAchado?: string;
  adiarAchado: string;
  adiarCriterio: string;
  adiarChecagem: string;
  novaPendencia: string;
  resolverPendencia?: string;
  intervir: { rodando: (executando: string) => string; parado: string; naSpec: string };
}

/** As duas origens de uma pendência, para o diálogo. */
const TIPOS_PENDENCIA = [
  { valor: "externa", texto: t("Depende de fora") },
  { valor: "negocio", texto: t("Decisão de negócio") },
];

/** Pergunta o que falta e de onde vem. */
async function perguntarPendencia(titulo: string, texto: string): Promise<{ texto: string; tipo: TipoPendencia } | null> {
  const r = await perguntarMais({ titulo, texto, campo: t("Do que depende"), escolha: { rotulo: t("Origem"), opcoes: TIPOS_PENDENCIA }, confirmar: t("Virar pendência") });
  return r && { texto: r.texto, tipo: r.escolha as TipoPendencia };
}

type DaTask<A extends unknown[]> = (pasta: string, taskId: string, ...args: A) => Promise<VisaoTask>;

export function acoesDaTask(tela: TelaDaTask) {
  const { comandos: c, frases } = tela;

  /** Prende um comando à task aberta agora. */
  const pedido = <A extends unknown[]>(comando: DaTask<A>, args: A) => {
    const [pasta, id] = [tela.pasta(), tela.visao().task.id];
    return () => comando(pasta, id, ...args);
  };

  /** Manda um comando da task e mostra como ela ficou. Devolve se deu certo. */
  const mudar = async <A extends unknown[]>(comando: DaTask<A>, ...args: A): Promise<boolean> => {
    const v = await tentar(pedido(comando, args));
    if (v) tela.mostrar(v);
    return v !== undefined;
  };

  /** Como `mudar`, para o que mexe no código e trava a tela enquanto dura. */
  const mudarCodigo = async <A extends unknown[]>(titulo: string, aviso: string, comando: DaTask<A>, ...args: A): Promise<boolean> => {
    const v = await tentar(() => tela.ocupar(titulo, pedido(comando, args)));
    if (!v) return false;
    tela.mostrar(v);
    avisar(aviso);
    return true;
  };

  /** A última execução de IA pedida (para "Intervir" rodar de novo a mesma coisa). */
  let ultima: { acao: Acao; instrucao: string } | null = null;

  /** Pede o trabalho a um agente. Devolve se ele entregou. */
  const executar = async (acao: Acao, instrucao = ""): Promise<boolean> => {
    if (!(await tela.podeExecutar(acao))) return false;
    ultima = { acao, instrucao };
    return tela.acompanhar(frases.titulos[acao], pedido(c.executar, [acao, instrucao]), { agente: true });
  };

  return {
    mudar,
    mudarCodigo,
    executar,

    // --- As etapas ---------------------------------------------------------------

    async avancar(): Promise<void> {
      const motivo = tela.visao().gate.passou ? "" : await perguntar({ titulo: t("Avançar sem passar no gate?"), ...frases.avancarSemGate, multilinha: true });
      if (motivo === null) return;
      // O código pode ter mudado com a tela aberta: relê, e o gate mostra o que falta.
      if (!(await mudar(c.avancar, motivo))) await mudar(c.abrirTask);
    },
    voltar: () => mudar(c.voltar),
    aprovarPlano: (aprovado: boolean) => mudar(c.aprovarPlano, aprovado),

    /** Recomeça uma etapa ou a task inteira, depois de você escolher o que sai. */
    reiniciar(): void {
      abrirReiniciar(tela.visao(), (p) => mudarCodigo(t("Reiniciando"), t("Reiniciada. Dá para desfazer no alto da task."), c.reiniciar, p.etapa, p.comCodigo, p.specDoZero));
    },
    desfazerReinicio: () => mudarCodigo(t("Desfazendo"), t("Reinício desfeito."), c.desfazerReinicio),

    // --- Execuções sem agente, ou com vários -------------------------------------------

    /** O piloto automático: segue enquanto os gates passam e para no que precisa de você. */
    async seguirSozinho(): Promise<void> {
      if (!(await confirmar(t("Seguir sozinho?"), frases.seguirSozinho, t("Seguir sozinho")))) return;
      await tela.salvarSpec();
      await tela.acompanhar(t("Seguindo sozinho"), pedido(c.seguirSozinho, []), {
        aviso: (v) => {
          const motivo = v.task.historico.at(-1)?.texto;
          return motivo ? { texto: traduzir(motivo), erro: false } : null;
        },
      });
    },
    rodarVerificacao: () => tela.acompanhar(frases.verificacao(tela.visao()), pedido(c.rodarVerificacao, [])),
    /** Roda de novo os scripts do último QA, ou só o de um critério: sem IA e sem custo. */
    rodarScriptsQa: (criterioId?: string) =>
      tela.acompanhar(criterioId ? t("Rodando o script de {id}", { id: criterioId }) : t("Rodando os scripts do QA"), pedido(c.rodarScriptsQa, [criterioId])),
    /** A próxima execução começa do zero, sem saber da que parou no meio. */
    esquecerInterrompida: () => mudar(c.esquecerInterrompida),
    /** Um teto maior, só para esta task. */
    async liberarTeto(): Promise<void> {
      const valor = await perguntarTeto(tela.visao());
      if (valor !== null && (await mudar(c.liberarTeto, valor))) avisar(t("Liberado. Peça de novo o que faltou."));
    },

    // --- Propostas, perguntas e memória --------------------------------------------------

    async aplicarProposta(): Promise<void> {
      if (await mudar(c.aplicarProposta)) avisar(t("Aplicado no spec.md."));
    },
    descartarProposta: () => mudar(c.descartarProposta),
    /** Salva as respostas às perguntas dos agentes; com `continuar`, roda o agente da etapa já com elas. */
    async responderPerguntas(respostas: RespostaPergunta[], continuar: boolean): Promise<void> {
      await tela.salvarSpec(); // as respostas também vão para o spec.md
      if (!(await mudar(c.responderPerguntas, respostas))) return;
      const { etapa } = tela.visao().task;
      if (continuar && etapa !== "concluida") await executar(etapa);
      else avisar(t("Respostas salvas na spec."));
    },
    async gravarMemoria(itens: ItemMemoria[]): Promise<boolean> {
      const gravou = await mudar(c.gravarMemoria, itens);
      if (gravou) avisar(t("Gravado na memória do projeto."));
      return gravou;
    },
    /** Troca as tags sem redesenhar a tela: a fileira delas se redesenha sozinha. */
    async definirTags(tags: string[]): Promise<string[] | null> {
      const v = await tentar(pedido(c.definirTags, [tags]));
      if (v) tela.guardar(v, tela.pasta());
      return v?.task.tags ?? null;
    },

    /** Traz os anexos do Jira ou do GitHub, sem redesenhar a tela: o cartão deles se redesenha sozinho. */
    async carregarAnexos(): Promise<AnexosDaTask | null> {
      const [pasta, id] = [tela.pasta(), tela.visao().task.id];
      const v = await tentar(() => c.carregarAnexos(pasta, id));
      // Baixar demora: só os anexos entram, porque o resto da tela pode ter mudado.
      if (v && tela.pasta() === pasta && tela.aberta() === id) tela.guardar({ ...tela.visao(), anexos: v.anexos }, pasta);
      return v?.anexos ?? null;
    },

    // --- Revisão e QA ----------------------------------------------------------------------

    async decidirAchado(id: string, decisao: DecisaoAchado): Promise<void> {
      if (decisao === "descartado") {
        const motivo = await perguntar({ titulo: t("{id} não procede?", { id }), texto: frases.descartarAchado, campo: t("Por quê"), confirmar: t("Descartar") });
        if (motivo) await mudar(c.decidirAchado, id, decisao, motivo);
      } else if (decisao === "adiado") {
        const p = await perguntarPendencia(t("Adiar {id}", { id }), frases.adiarAchado);
        if (p) await mudar(c.decidirAchado, id, decisao, p.texto, p.tipo);
      } else {
        await mudar(c.decidirAchado, id, decisao, "");
      }
    },
    /** Deixa para depois um critério que não passou, ou desfaz isso. */
    async ajustarCriterio(id: string, ajuste: AjusteCriterio): Promise<void> {
      const p = ajuste === "adiado" ? await perguntarPendencia(t("Adiar {id}", { id }), frases.adiarCriterio) : { texto: "", tipo: undefined };
      if (p) await mudar(c.ajustarCriterio, id, ajuste, p.texto, p.tipo);
    },
    /** A sua marca na tabela do QA (a prova já veio do diálogo). */
    marcarCriterio: (id: string, marca: Marca, prova: ProvaDaMarca) => mudar(c.marcarCriterio, id, marca, prova),
    /** O QA do time devolveu a entrega: registra e, se você pedir, já manda corrigir. */
    registrarReject(): void {
      abrirReject(tela.visao(), async (r, corrigir) => {
        if (!(await mudar(c.registrarReject, r.texto, r.criterio, r.esperado))) return false;
        if (corrigir) void executar("corrigir_qa");
        else avisar(t("Reject registrado. A task está no QA, com o critério para corrigir."));
        return true;
      });
    },
    /**
     * A sua dica para a correção de um achado ou critério. Presa à task de agora: ao
     * gravar, a aberta já pode ser outra.
     */
    dicaPara(itemId: string): { chave: string; gravar: (texto: string) => Promise<boolean> } {
      const [pasta, id] = [tela.pasta(), tela.visao().task.id];
      const gravar = async (texto: string) => {
        const v = await tentar(() => c.orientar(pasta, id, itemId, texto));
        if (v) tela.guardar(v, pasta);
        return v !== undefined;
      };
      return { chave: `${pasta}/${id}/${itemId}`, gravar };
    },

    // --- Pendências e intervenções -----------------------------------------------------------

    /** Deixa uma checagem do gate como pendência (ela deixa de travar esta etapa). */
    async adiarChecagem(descricao: string): Promise<void> {
      const p = await perguntarPendencia(t("Não travar \"{descricao}\"", { descricao }), frases.adiarChecagem);
      if (p) await mudar(c.adiarChecagem, descricao, p.tipo, p.texto);
    },
    async novaPendencia(): Promise<void> {
      const p = await perguntarPendencia(t("Nova pendência"), frases.novaPendencia);
      if (p) await mudar(c.novaPendencia, p.tipo, p.texto);
    },
    async resolverPendencia(id: string): Promise<void> {
      const como = await perguntar({ titulo: t("Resolver {id}", { id }), texto: frases.resolverPendencia, campo: t("Como resolveu (opcional)"), opcional: true, confirmar: t("Resolver") });
      if (como !== null) await mudar(c.resolverPendencia, id, como);
    },
    desativarNota: (id: string) => mudar(c.desativarNota, id),
    /**
     * Uma mudança de rumo ou de negócio no meio da etapa. Vira uma nota que vai no prompt
     * de todos (e, se marcar, uma linha na spec). Com um agente rodando, ele é parado e
     * roda de novo já com a intervenção.
     */
    async intervir(): Promise<void> {
      const rodando = tela.executando();
      const agente = rodando === null ? null : ultima;
      const r = await perguntarMais({
        titulo: t("Intervir na task"),
        texto: agente && rodando ? frases.intervir.rodando(rodando) : frases.intervir.parado,
        campo: t("O que mudou"),
        multilinha: true,
        marcar: [{ texto: frases.intervir.naSpec }, ...(agente ? [{ texto: t("Rodar de novo com isto"), inicial: true }] : [])],
        confirmar: t("Intervir"),
      });
      if (!r) return;
      if (agente) {
        await c.pararExecucao();
        // Espera a execução parada fechar.
        for (let i = 0; i < 200 && tela.executando() !== null; i++) await new Promise((ok) => setTimeout(ok, 100));
      }
      if (!(await mudar(c.intervir, r.texto, r.marcados[0]))) return;
      avisar(t("Intervenção registrada."));
      if (agente && r.marcados[1]) await executar(agente.acao, agente.instrucao);
    },
  };
}
