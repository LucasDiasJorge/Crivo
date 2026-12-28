/**
 * Os comandos do Rust que a tela do PC e a do celular usam, com os tipos.
 *
 * Os nomes e os argumentos são os da tabela em `src-tauri/src/comandos/` (um teste de lá
 * confere os nomes). Quem leva o pedido muda: no PC é o `invoke` (api.ts); no celular, a
 * rede (mobile/src/api.ts). O tipo do retorno é uma promessa nossa ao compilador: o Rust
 * precisa de fato devolver esse formato (veja tipos/).
 */

import type {
  Acao,
  AjusteCriterio,
  DecisaoAchado,
  Etapa,
  ItemExterno,
  ItemMemoria,
  ItemWorkspace,
  Marca,
  ProvaDaMarca,
  RespostaPergunta,
  ResumoProjeto,
  TipoPendencia,
  VisaoAnalises,
  VisaoEntrada,
  VisaoTask,
} from "./tipos.js";

export type Chamar = <T>(comando: string, args?: Record<string, unknown>) => Promise<T>;

/** Os nomes dos argumentos, na ordem dos valores: `<[texto: string]>` pede um nome. */
type Nomes<A extends unknown[]> = { [I in keyof A]: string };

/** Um comando que muda a task e devolve como ela ficou. */
export function comandoDaTask(chamar: Chamar) {
  return <A extends unknown[] = []>(comando: string, ...nomes: Nomes<A>) =>
    (pasta: string, task_id: string, ...valores: A) =>
      chamar<VisaoTask>(comando, { pasta, task_id, ...Object.fromEntries(nomes.map((nome, i) => [nome, valores[i]])) });
}

export type Comandos = ReturnType<typeof comandos>;

export function comandos(chamar: Chamar) {
  const daTask = comandoDaTask(chamar);
  return {
    // Projeto
    projetosRecentes: () => chamar<string[]>("projetos_recentes"),
    listarWorkspaces: () => chamar<ItemWorkspace[]>("listar_workspaces"),
    /** Um workspace se abre com ele também. */
    abrirProjeto: (pasta: string) => chamar<ResumoProjeto>("abrir_projeto", { pasta }),
    lerAnalises: (pasta: string) => chamar<VisaoAnalises>("ler_analises", { pasta }),
    lerAparencia: () => chamar<Aparencia>("ler_aparencia"),
    /** Sem `pasta`: a do projeto aberto no PC. Com: a desse projeto. */
    lerEntrada: (pasta?: string) => chamar<VisaoEntrada>("ler_entrada", { pasta }),
    criarTaskDeItem: (pasta: string, item: ItemExterno) => chamar<VisaoTask>("criar_task_de_item", { pasta, item }),
    criarTask: (pasta: string, titulo: string) => chamar<VisaoTask>("criar_task", { pasta, titulo }),

    // A task e as etapas dela
    abrirTask: daTask("abrir_task"),
    /** Baixa os anexos da task do Jira ou da issue de onde ela veio. */
    carregarAnexos: daTask("carregar_anexos"),
    definirTags: daTask<[tags: string[]]>("definir_tags", "tags"),
    salvarSpec: daTask<[texto: string]>("salvar_spec", "texto"),
    aprovarPlano: daTask<[aprovado: boolean]>("aprovar_plano", "aprovado"),
    avancar: daTask<[justificativa: string]>("avancar", "justificativa"),
    voltar: daTask("voltar"),
    /** Recomeça a partir de uma etapa; desde `especificar`, a task inteira. */
    reiniciar: daTask<[etapa: Etapa, com_codigo: boolean, spec_do_zero: boolean]>("reiniciar", "etapa", "com_codigo", "spec_do_zero"),
    desfazerReinicio: daTask("desfazer_reinicio"),
    liberarTeto: daTask<[teto_usd: number]>("liberar_teto", "teto_usd"),
    esquecerInterrompida: daTask("esquecer_interrompida"),

    // Execuções. No PC, a promessa espera o fim; no celular, só o começo (progresso.ts).
    executar: daTask<[acao: Acao, instrucao: string]>("executar", "acao", "instrucao"),
    /** O piloto automático: segue enquanto os gates passam. */
    seguirSozinho: daTask("seguir_sozinho"),
    rodarVerificacao: daTask("rodar_verificacao"),
    /** Roda de novo os scripts do último QA, sem IA. Com `criterio_id`, só o dele. */
    rodarScriptsQa: daTask<[criterio_id?: string]>("rodar_scripts_qa", "criterio_id"),
    pararExecucao: () => chamar<boolean>("parar_execucao"),

    // O que você decide
    aplicarProposta: daTask("aplicar_proposta"),
    descartarProposta: daTask("descartar_proposta"),
    responderPerguntas: daTask<[respostas: RespostaPergunta[]]>("responder_perguntas", "respostas"),
    decidirAchado: daTask<[achado_id: string, decisao: DecisaoAchado, motivo: string, tipo?: TipoPendencia]>("decidir_achado", "achado_id", "decisao", "motivo", "tipo"),
    orientar: daTask<[item_id: string, texto: string]>("orientar", "item_id", "texto"),
    ajustarCriterio: daTask<[criterio_id: string, ajuste: AjusteCriterio, texto: string, tipo?: TipoPendencia]>("ajustar_criterio", "criterio_id", "ajuste", "texto", "tipo"),
    marcarCriterio: (pasta: string, task_id: string, criterio_id: string, marca: Marca, prova: ProvaDaMarca) =>
      chamar<VisaoTask>("marcar_criterio", { pasta, task_id, criterio_id, marca, ...prova }),
    registrarReject: daTask<[texto: string, criterio_id: string, esperado: string]>("registrar_reject", "texto", "criterio_id", "esperado"),
    adiarChecagem: daTask<[descricao: string, tipo: TipoPendencia, texto: string]>("adiar_checagem", "descricao", "tipo", "texto"),
    novaPendencia: daTask<[tipo: TipoPendencia, texto: string]>("nova_pendencia", "tipo", "texto"),
    resolverPendencia: daTask<[pendencia_id: string, resolucao: string]>("resolver_pendencia", "pendencia_id", "resolucao"),
    intervir: daTask<[texto: string, na_spec: boolean]>("intervir", "texto", "na_spec"),
    desativarNota: daTask<[nota_id: string]>("desativar_nota", "nota_id"),
    gravarMemoria: daTask<[itens: ItemMemoria[]]>("gravar_memoria", "itens"),
  };
}
