/**
 * A ponte com o Rust. Toda chamada ao backend passa por aqui.
 *
 * Cada função chama um `#[tauri::command]` de `src-tauri/src/comandos.rs` com o
 * mesmo nome. Os argumentos vão num objeto com os nomes do Rust (snake_case).
 * O tipo de retorno (`chamar<VisaoTask>`) é uma promessa nossa ao compilador:
 * o Rust precisa de fato devolver esse formato (veja tipos.ts).
 */

import type {
  Acao,
  Conceito,
  ConfigProjeto,
  DecisaoAchado,
  AjusteCriterio,
  Analise,
  ConfigIntegracoes,
  PartesHarness,
  TipoPendencia,
  VisaoAnalises,
  EventoRemoto,
  ItemExterno,
  VisaoEntrada,
  VisaoIntegracoes,
  InfoFerramenta,
  SituacaoRemoto,
  ItemMemoria,
  Papel,
  ProjetoDaTask,
  PromptMontado,
  ResumoProjeto,
  VisaoAmbiente,
  VisaoBiblioteca,
  VisaoConstituicao,
  VisaoFuncionario,
  VisaoTask,
} from "./tipos.js";

/** Chama um comando do Rust. Erros viram `Error` com a mensagem do backend. */
async function chamar<T>(
  comando: string,
  argumentos: Record<string, unknown> = {},
): Promise<T> {
  const tauri = window.__TAURI__;
  if (!tauri) {
    throw new Error(
      "Abra pelo app (npm run dev): o navegador comum não tem o backend em Rust.",
    );
  }
  try {
    return await tauri.core.invoke<T>(comando, argumentos);
  } catch (erro) {
    // O Rust manda o erro como texto (veja `impl Serialize for Erro`).
    throw new Error(String(erro));
  }
}

export const api = {
  // Projeto
  escolherPasta: () => chamar<string | null>("escolher_pasta"),
  projetosRecentes: () => chamar<string[]>("projetos_recentes"),
  abrirProjeto: (pasta: string) =>
    chamar<ResumoProjeto>("abrir_projeto", { pasta }),
  prepararProjeto: (pasta: string, criar_claude_md: boolean) =>
    chamar<ResumoProjeto>("preparar_projeto", { pasta, criar_claude_md }),
  salvarConfig: (pasta: string, config: ConfigProjeto) =>
    chamar<ConfigProjeto>("salvar_config", { pasta, config }),
  listarEquipe: (pasta: string) =>
    chamar<VisaoFuncionario[]>("listar_equipe", { pasta }),
  personalizarSkill: (pasta: string, papel: Papel) =>
    chamar<string>("personalizar_skill", { pasta, papel }),
  restaurarSkill: (pasta: string, papel: Papel) =>
    chamar<void>("restaurar_skill", { pasta, papel }),
  abrirArquivo: (pasta: string, relativo: string) =>
    chamar<void>("abrir_arquivo", { pasta, relativo }),

  // Task
  criarTask: (pasta: string, titulo: string) =>
    chamar<VisaoTask>("criar_task", { pasta, titulo }),
  abrirTask: (pasta: string, task_id: string) =>
    chamar<VisaoTask>("abrir_task", { pasta, task_id }),
  salvarSpec: (pasta: string, task_id: string, texto: string) =>
    chamar<VisaoTask>("salvar_spec", { pasta, task_id, texto }),
  aprovarPlano: (pasta: string, task_id: string, aprovado: boolean) =>
    chamar<VisaoTask>("aprovar_plano", { pasta, task_id, aprovado }),
  avancar: (pasta: string, task_id: string, justificativa: string) =>
    chamar<VisaoTask>("avancar", { pasta, task_id, justificativa }),
  voltar: (pasta: string, task_id: string) =>
    chamar<VisaoTask>("voltar", { pasta, task_id }),
  definirProjetosDaTask: (
    pasta: string,
    task_id: string,
    projetos: ProjetoDaTask[],
  ) =>
    chamar<VisaoTask>("definir_projetos_da_task", { pasta, task_id, projetos }),

  // Funcionários e verificação
  executar: (pasta: string, task_id: string, acao: Acao, instrucao: string) =>
    chamar<VisaoTask>("executar", { pasta, task_id, acao, instrucao }),
  pararExecucao: () => chamar<boolean>("parar_execucao"),
  rodarVerificacao: (pasta: string, task_id: string) =>
    chamar<VisaoTask>("rodar_verificacao", { pasta, task_id }),

  // Propostas, revisão e memória
  aplicarProposta: (pasta: string, task_id: string) =>
    chamar<VisaoTask>("aplicar_proposta", { pasta, task_id }),
  descartarProposta: (pasta: string, task_id: string) =>
    chamar<VisaoTask>("descartar_proposta", { pasta, task_id }),
  decidirAchado: (
    pasta: string,
    task_id: string,
    achado_id: string,
    decisao: DecisaoAchado,
    motivo: string,
    tipo: TipoPendencia = "externa",
  ) =>
    chamar<VisaoTask>("decidir_achado", {
      pasta,
      task_id,
      achado_id,
      decisao,
      motivo,
      tipo,
    }),

  // Ajustes das rejeições, pendências e intervenções
  orientar: (pasta: string, task_id: string, item_id: string, texto: string) =>
    chamar<VisaoTask>("orientar", { pasta, task_id, item_id, texto }),
  ajustarCriterio: (pasta: string, task_id: string, criterio_id: string, ajuste: AjusteCriterio, texto: string, tipo: TipoPendencia = "externa") =>
    chamar<VisaoTask>("ajustar_criterio", { pasta, task_id, criterio_id, ajuste, texto, tipo }),
  adiarChecagem: (pasta: string, task_id: string, descricao: string, tipo: TipoPendencia, texto: string) =>
    chamar<VisaoTask>("adiar_checagem", { pasta, task_id, descricao, tipo, texto }),
  novaPendencia: (pasta: string, task_id: string, tipo: TipoPendencia, texto: string) =>
    chamar<VisaoTask>("nova_pendencia", { pasta, task_id, tipo, texto }),
  resolverPendencia: (pasta: string, task_id: string, pendencia_id: string, resolucao: string) =>
    chamar<VisaoTask>("resolver_pendencia", { pasta, task_id, pendencia_id, resolucao }),
  intervir: (pasta: string, task_id: string, texto: string, na_spec: boolean) =>
    chamar<VisaoTask>("intervir", { pasta, task_id, texto, na_spec }),
  desativarNota: (pasta: string, task_id: string, nota_id: string) =>
    chamar<VisaoTask>("desativar_nota", { pasta, task_id, nota_id }),
  gravarMemoria: (pasta: string, task_id: string, itens: ItemMemoria[]) =>
    chamar<VisaoTask>("gravar_memoria", { pasta, task_id, itens }),
  tabelaEvidencias: (pasta: string, task_id: string) =>
    chamar<string>("tabela_evidencias", { pasta, task_id }),

  // Constituição, ambiente e dados de teste (task_id null = do projeto)
  lerConstituicao: (pasta: string) =>
    chamar<VisaoConstituicao>("ler_constituicao", { pasta }),
  salvarConstituicao: (pasta: string, texto: string) =>
    chamar<VisaoConstituicao>("salvar_constituicao", { pasta, texto }),
  lerAmbiente: (pasta: string, task_id: string | null) =>
    chamar<VisaoAmbiente>("ler_ambiente", { pasta, task_id }),
  salvarAmbiente: (pasta: string, task_id: string | null, texto: string) =>
    chamar<VisaoAmbiente>("salvar_ambiente", { pasta, task_id, texto }),
  abrirPastaDados: (pasta: string, task_id: string | null) =>
    chamar<void>("abrir_pasta_dados", { pasta, task_id }),

  // Análises do projeto: harness e regras de negócio
  lerAnalises: (pasta: string) =>
    chamar<VisaoAnalises>("ler_analises", { pasta }),
  executarAnalise: (pasta: string, analise: Analise, instrucao: string) =>
    chamar<VisaoAnalises>("executar_analise", { pasta, analise, instrucao }),
  aplicarHarness: (pasta: string, partes: PartesHarness) =>
    chamar<string[]>("aplicar_harness", { pasta, partes }),
  abrirRelatorio: (pasta: string) => chamar<void>("abrir_relatorio", { pasta }),

  // Integrações (Jira, GitHub) e a Entrada ao vivo
  lerIntegracoes: () => chamar<VisaoIntegracoes>("ler_integracoes"),
  salvarIntegracoes: (config: ConfigIntegracoes) =>
    chamar<VisaoIntegracoes>("salvar_integracoes", { config }),
  guardarTokenJira: (token: string) =>
    chamar<VisaoIntegracoes>("guardar_token_jira", { token }),
  esquecerTokenJira: () => chamar<VisaoIntegracoes>("esquecer_token_jira"),
  lerEntrada: () => chamar<VisaoEntrada>("ler_entrada"),
  atualizarEntrada: () => chamar<void>("atualizar_entrada"),
  criarTaskDeItem: (pasta: string, item: ItemExterno) =>
    chamar<VisaoTask>("criar_task_de_item", { pasta, item }),

  // Ferramentas de IA (Claude Code, Copilot CLI, Copilot no VS Code)
  listarFerramentas: (pasta: string) =>
    chamar<InfoFerramenta[]>("listar_ferramentas", { pasta }),

  // Biblioteca de conceitos (pessoal) e o prompt de cada funcionário
  listarBiblioteca: () => chamar<VisaoBiblioteca>("listar_biblioteca"),
  salvarConceito: (conceito: Conceito) =>
    chamar<VisaoBiblioteca>("salvar_conceito", { conceito }),
  apagarConceito: (id: string) =>
    chamar<VisaoBiblioteca>("apagar_conceito", { id }),
  adicionarExemplo: (id: string) =>
    chamar<VisaoBiblioteca>("adicionar_exemplo", { id }),
  previaPrompt: (pasta: string, papel: Papel) =>
    chamar<PromptMontado>("previa_prompt", { pasta, papel }),

  // Acesso pelo celular
  remotoSituacao: () => chamar<SituacaoRemoto>("remoto_situacao"),
  remotoLigar: () => chamar<SituacaoRemoto>("remoto_ligar"),
  remotoDesligar: () => chamar<SituacaoRemoto>("remoto_desligar"),

  // Janela (a barra de título é da tela)
  janelaMinimizar: () => chamar<void>("janela_minimizar"),
  janelaAlternarMaximizar: () => chamar<boolean>("janela_alternar_maximizar"),
  janelaMaximizada: () => chamar<boolean>("janela_maximizada"),
  janelaFechar: () => chamar<void>("janela_fechar"),

  // Aparência (o tipo `Aparencia` é global: vem de tema-inicial.ts)
  lerAparencia: () => chamar<Aparencia>("ler_aparencia"),
  definirAparencia: (aparencia: Aparencia) =>
    chamar<Aparencia>("definir_aparencia", { aparencia }),
};

/** Escuta um evento qualquer do Tauri (ex.: "tauri://resize"). Fora do app, não faz nada. */
export async function aoEvento(
  nome: string,
  aoReceber: () => void,
): Promise<void> {
  const tauri = window.__TAURI__;
  if (!tauri) return;
  await tauri.event.listen(nome, () => aoReceber());
}

/** Escuta a Entrada (entrada.rs emite "entrada" a cada atualização). */
export async function aoEventoEntrada(
  aoReceber: (v: VisaoEntrada) => void,
): Promise<void> {
  const tauri = window.__TAURI__;
  if (!tauri) return;
  await tauri.event.listen<VisaoEntrada>("entrada", (e) =>
    aoReceber(e.payload),
  );
}

/** Escuta o que acontece pelo celular (remoto.rs emite o evento "remoto"). */
export async function aoEventoRemoto(
  aoReceber: (evento: EventoRemoto) => void,
): Promise<void> {
  const tauri = window.__TAURI__;
  if (!tauri) return;
  await tauri.event.listen<EventoRemoto>("remoto", (e) => aoReceber(e.payload));
}

/** Escuta as linhas de progresso que o Rust emite durante uma execução. */
export async function aoProgresso(
  aoReceber: (linha: string) => void,
): Promise<void> {
  const tauri = window.__TAURI__;
  if (!tauri) return;
  await tauri.event.listen<{ linha: string }>("progresso", (evento) =>
    aoReceber(evento.payload.linha),
  );
}
