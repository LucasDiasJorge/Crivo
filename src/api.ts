/**
 * A ponte com o Rust. Toda chamada ao backend passa por aqui.
 *
 * Cada função chama um `#[tauri::command]` de `src-tauri/src/comandos.rs` com o
 * mesmo nome. Os argumentos vão num objeto com os nomes do Rust (snake_case).
 * O tipo de retorno (`chamar<VisaoTask>`) é uma promessa nossa ao compilador:
 * o Rust precisa de fato devolver esse formato (veja tipos.ts).
 */

import type {
  AparelhoConectado,
  ConteudoDiff,
  ListaDiff,
  Marca,
  ProvaDaMarca,
  Etapa,
  EstadoDiario,
  IndiceDaBusca,
  SituacaoOutroPc,
  ContextoAtual,
  ResumoPainel,
  SituacaoWidget,
  EsperaVsCode,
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
  SituacaoDoRepositorio,
  SituacaoRemoto,
  ItemMemoria,
  ItemWorkspace,
  Papel,
  ProjetoAtualizado,
  ProjetoDaTask,
  PromptMontado,
  RespostaPergunta,
  ResumoProjeto,
  VisaoAmbiente,
  VisaoBiblioteca,
  VisaoConstituicao,
  VisaoAgente,
  VisaoTask,
  WorkspaceImportado,
  NovaVersao,
  ConfigAvisos,
  ConfigCopia,
  CriterioEmCampos,
  Exportados,
  ParteDaTask,
  TipoDaTask,
  VisaoAvisos,
  VisaoCopias,
} from "./tipos.js";
import { t } from "./i18n.js";

/** Chama um comando do Rust daqui. Erros viram `Error` com a mensagem do backend. */
async function invocar<T>(comando: string, argumentos: Record<string, unknown> = {}): Promise<T> {
  const tauri = window.__TAURI__;
  if (!tauri) {
    throw new Error(
      t("Abra pelo app (npm run dev): o navegador comum não tem o backend em Rust."),
    );
  }
  try {
    return await tauri.core.invoke<T>(comando, argumentos);
  } catch (erro) {
    // O Rust manda o erro como texto (veja `impl Serialize for Erro`).
    throw new Error(String(erro));
  }
}

// --- Controlar outro PC (outro_pc.rs) ----------------------------------------
//
// Conectado a outro PC, os comandos vão para lá (o Rust daqui faz o HTTP) e o
// trabalho acontece lá. Ficam aqui só os que são desta máquina: a janela, a
// aparência, o widget, o acesso pelo celular deste PC e a própria conexão.

const LOCAIS = new Set([
  "janela_minimizar",
  "janela_alternar_maximizar",
  "janela_maximizada",
  "janela_fechar",
  "ler_aparencia",
  "definir_aparencia",
  "remoto_situacao",
  "remoto_ligar",
  "remoto_desligar",
  "aparelhos_listar",
  "aparelhos_esquecer",
  "widget_situacao",
  "widget_alternar",
  "widget_fixar",
  "widget_abrir_task",
  // O aviso aparece onde você está, mesmo com o trabalho no outro PC.
  "avisar_no_sistema",
  "contexto_atual",
  "definir_contexto",
  "escolher_pasta",
  "outro_pc_situacao",
  "outro_pc_conectar",
  "outro_pc_desconectar",
  // O app que se atualiza é o desta máquina.
  "verificar_atualizacao",
  "instalar_atualizacao",
  "abrir_pagina_da_versao",
  "versao_app",
  // Quem está na frente desta tela.
  "nome_usuario",
]);

let outroPc: Promise<SituacaoOutroPc | null> | null = null;

/** O outro PC conectado (perguntado uma vez; conectar/desconectar recarrega a página). */
export function outroPcAtual(): Promise<SituacaoOutroPc | null> {
  outroPc ??= window.__TAURI__ ? invocar<SituacaoOutroPc | null>("outro_pc_situacao").catch(() => null) : Promise.resolve(null);
  return outroPc;
}

/** Chama um comando: aqui, ou no outro PC quando conectado. */
async function chamar<T>(comando: string, argumentos: Record<string, unknown> = {}): Promise<T> {
  if (!LOCAIS.has(comando) && (await outroPcAtual())) {
    return invocar<T>("outro_pc_chamar", { comando, args: argumentos });
  }
  return invocar<T>(comando, argumentos);
}

/** Quem ouve as linhas de progresso (o painel). No outro PC, elas vêm do diário. */
const ouvintesProgresso: ((linha: string) => void)[] = [];

/**
 * Uma execução longa. Aqui, o comando devolve o resultado no fim (e o progresso
 * chega por evento). No outro PC, o comando só começa ("iniciado"): segue-se o
 * diário de lá até acabar e então busca o resultado com `depois`.
 */
async function executarLongo<T>(comando: string, argumentos: Record<string, unknown>, depois: () => Promise<T>): Promise<T> {
  if (!(await outroPcAtual())) return chamar<T>(comando, argumentos);
  const espera = (ms: number) => new Promise((r) => setTimeout(r, ms));
  const antes = await invocar<EstadoDiario>("outro_pc_progresso", { desde: 1_000_000 });
  await chamar(comando, argumentos);
  const inicio = Date.now();
  let desde = 0;
  for (;;) {
    await espera(1200);
    const d = await invocar<EstadoDiario>("outro_pc_progresso", { desde });
    if (d.geracao <= antes.geracao) {
      if (Date.now() - inicio > 20_000) throw new Error(t("O outro PC não começou a execução."));
      continue;
    }
    d.linhas.forEach((linha) => ouvintesProgresso.forEach((ouvir) => ouvir(linha)));
    desde += d.linhas.length;
    if (!d.executando) {
      if (d.erro) throw new Error(d.erro);
      return depois();
    }
  }
}

export const api = {
  // Versão nova do app (atualizacao.rs)
  verificarAtualizacao: () => chamar<NovaVersao | null>("verificar_atualizacao"),
  instalarAtualizacao: () => chamar<void>("instalar_atualizacao"),
  versaoApp: () => chamar<string>("versao_app"),
  nomeUsuario: () => chamar<string | null>("nome_usuario"),
  abrirPaginaDaVersao: () => chamar<void>("abrir_pagina_da_versao"),

  // Projeto
  escolherPasta: () => chamar<string | null>("escolher_pasta"),
  projetosRecentes: () => chamar<string[]>("projetos_recentes"),
  indiceDaBusca: () => chamar<IndiceDaBusca>("indice_da_busca"),
  abrirProjeto: (pasta: string) =>
    chamar<ResumoProjeto>("abrir_projeto", { pasta }),
  prepararProjeto: (pasta: string, criar_claude_md: boolean) =>
    chamar<ResumoProjeto>("preparar_projeto", { pasta, criar_claude_md }),
  salvarConfig: (pasta: string, config: ConfigProjeto) =>
    chamar<ConfigProjeto>("salvar_config", { pasta, config }),
  listarEquipe: (pasta: string) =>
    chamar<VisaoAgente[]>("listar_equipe", { pasta }),
  personalizarSkill: (pasta: string, papel: Papel) =>
    chamar<string>("personalizar_skill", { pasta, papel }),
  restaurarSkill: (pasta: string, papel: Papel) =>
    chamar<void>("restaurar_skill", { pasta, papel }),
  abrirArquivo: (pasta: string, relativo: string) =>
    chamar<void>("abrir_arquivo", { pasta, relativo }),

  // Workspaces (workspace.rs). Um workspace se abre com `abrirProjeto`.
  listarWorkspaces: () => chamar<ItemWorkspace[]>("listar_workspaces"),
  criarWorkspace: (nome: string, projetos: ProjetoDaTask[]) =>
    chamar<string>("criar_workspace", { nome, projetos }),
  salvarWorkspace: (pasta: string, nome: string, projetos: ProjetoDaTask[]) =>
    chamar<void>("salvar_workspace", { pasta, nome, projetos }),
  apagarWorkspace: (pasta: string) => chamar<void>("apagar_workspace", { pasta }),
  importarWorkspace: () => chamar<WorkspaceImportado | null>("importar_workspace"),
  abrirNoVsCode: (pasta: string) => chamar<void>("abrir_no_vscode", { pasta }),

  // O painel do diff (diff.rs). Sem task, vale o projeto (ou o workspace) aberto.
  listarDiff: (pasta: string, task_id: string | null) => chamar<ListaDiff>("listar_diff", { pasta, task_id }),
  lerDiff: (pasta: string, task_id: string | null, projeto: string, caminho: string) =>
    chamar<ConteudoDiff>("ler_diff", { pasta, task_id, projeto, caminho }),

  // Task
  criarTask: (pasta: string, titulo: string) =>
    chamar<VisaoTask>("criar_task", { pasta, titulo }),
  abrirTask: (pasta: string, task_id: string) =>
    chamar<VisaoTask>("abrir_task", { pasta, task_id }),
  apagarTask: (pasta: string, task_id: string) => chamar<void>("apagar_task", { pasta, task_id }),
  salvarSpec: (pasta: string, task_id: string, texto: string) =>
    chamar<VisaoTask>("salvar_spec", { pasta, task_id, texto }),
  aprovarPlano: (pasta: string, task_id: string, aprovado: boolean) =>
    chamar<VisaoTask>("aprovar_plano", { pasta, task_id, aprovado }),
  avancar: (pasta: string, task_id: string, justificativa: string) =>
    chamar<VisaoTask>("avancar", { pasta, task_id, justificativa }),
  voltar: (pasta: string, task_id: string) =>
    chamar<VisaoTask>("voltar", { pasta, task_id }),
  // O widget do desktop
  widgetSituacao: () => chamar<SituacaoWidget>("widget_situacao"),
  widgetAlternar: () => chamar<boolean>("widget_alternar"),
  widgetFixar: (sempre_na_frente: boolean) => chamar<void>("widget_fixar", { sempre_na_frente }),
  contextoAtual: () => chamar<ContextoAtual>("contexto_atual"),
  definirContexto: (pasta: string | null, task_id: string | null) => chamar<void>("definir_contexto", { pasta, task_id }),
  painelDoProjeto: (pasta: string) => chamar<ResumoPainel>("painel_do_projeto", { pasta }),
  // No outro PC, avança lá (a janela principal de cá recarrega pelo contexto).
  widgetAvancar: async (pasta: string, task_id: string, justificativa: string) =>
    (await outroPcAtual()) ? chamar<VisaoTask>("avancar", { pasta, task_id, justificativa }) : chamar<VisaoTask>("widget_avancar", { pasta, task_id, justificativa }),
  widgetAbrirTask: (pasta: string, task_id: string) => chamar<void>("widget_abrir_task", { pasta, task_id }),
  avisarNoSistema: (titulo: string, texto: string) => chamar<void>("avisar_no_sistema", { titulo, texto }),
  /** O pedido esperando o chat do VS Code, se houver. */
  vscodeSituacao: () => chamar<EsperaVsCode | null>("vscode_situacao"),
  vscodeReenviar: () => chamar<void>("vscode_reenviar"),
  vscodeAbrir: (pedido: boolean) => chamar<void>("vscode_abrir", { pedido }),
  vscodeColarResposta: (texto: string) => chamar<void>("vscode_colar_resposta", { texto }),
  /** Volta a task direto para uma etapa anterior. */
  voltarPara: (pasta: string, task_id: string, etapa: Etapa) =>
    chamar<VisaoTask>("voltar_para", { pasta, task_id, etapa }),
  /** A task vista numa etapa que já passou (nada é gravado). */
  verEtapa: (pasta: string, task_id: string, etapa: Etapa) =>
    chamar<VisaoTask>("ver_etapa", { pasta, task_id, etapa }),
  /** Desfaz (ou refaz) o que a última execução do Desenvolvedor mudou no código. */
  voltarAtras: (pasta: string, task_id: string, refazer: boolean) => chamar<VisaoTask>("voltar_atras", { pasta, task_id, refazer }),
  /** Recomeça a partir de uma etapa; desde `especificar`, a task inteira. */
  reiniciar: (pasta: string, task_id: string, etapa: Etapa, com_codigo: boolean, spec_do_zero: boolean) =>
    chamar<VisaoTask>("reiniciar", { pasta, task_id, etapa, com_codigo, spec_do_zero }),
  desfazerReinicio: (pasta: string, task_id: string) => chamar<VisaoTask>("desfazer_reinicio", { pasta, task_id }),
  definirTags: (pasta: string, task_id: string, tags: string[]) => chamar<VisaoTask>("definir_tags", { pasta, task_id, tags }),
  definirPequena: (pasta: string, task_id: string, pequena: boolean) => chamar<VisaoTask>("definir_pequena", { pasta, task_id, pequena }),
  definirTipo: (pasta: string, task_id: string, tipo: TipoDaTask) => chamar<VisaoTask>("definir_tipo", { pasta, task_id, tipo }),
  /** `texto`: a spec como está no editor. `criterio_id` vazio = um critério novo. */
  gravarCriterio: (pasta: string, task_id: string, texto: string, criterio_id: string, campos: CriterioEmCampos) =>
    chamar<VisaoTask>("gravar_criterio", { pasta, task_id, texto, criterio_id, campos }),
  dividirTask: (pasta: string, task_id: string, partes: ParteDaTask[]) => chamar<VisaoTask>("dividir_task", { pasta, task_id, partes }),
  liberarTeto: (pasta: string, task_id: string, teto_usd: number) => chamar<VisaoTask>("liberar_teto", { pasta, task_id, teto_usd }),
  esquecerInterrompida: (pasta: string, task_id: string) => chamar<VisaoTask>("esquecer_interrompida", { pasta, task_id }),
  // A branch e a cópia do código são do PC onde o código está (outro PC recusa).
  criarBranch: (pasta: string, task_id: string, nome: string, da_principal: boolean) => chamar<VisaoTask>("criar_branch", { pasta, task_id, nome, da_principal }),
  criarCopia: (pasta: string, task_id: string, nome: string) => chamar<VisaoTask>("criar_copia", { pasta, task_id, nome }),
  tirarCopia: (pasta: string, task_id: string) => chamar<VisaoTask>("tirar_copia", { pasta, task_id }),
  exportarScripts: (pasta: string, task_id: string, destino: string) => chamar<Exportados>("exportar_scripts", { pasta, task_id, destino }),
  definirProjetosDaTask: (
    pasta: string,
    task_id: string,
    projetos: ProjetoDaTask[],
  ) =>
    chamar<VisaoTask>("definir_projetos_da_task", { pasta, task_id, projetos }),

  // Agentes e verificação
  executar: (pasta: string, task_id: string, acao: Acao, instrucao: string) =>
    executarLongo("executar", { pasta, task_id, acao, instrucao }, () => chamar<VisaoTask>("abrir_task", { pasta, task_id })),
  /** O piloto automático: segue enquanto os gates passam. */
  seguirSozinho: (pasta: string, task_id: string) =>
    executarLongo("seguir_sozinho", { pasta, task_id }, () => chamar<VisaoTask>("abrir_task", { pasta, task_id })),
  pararExecucao: () => chamar<boolean>("parar_execucao"),
  rodarVerificacao: (pasta: string, task_id: string) =>
    executarLongo("rodar_verificacao", { pasta, task_id }, () => chamar<VisaoTask>("abrir_task", { pasta, task_id })),
  /** Como está cada repositório da pasta aberta. `buscar`: antes, pergunta ao remoto. */
  situacaoDasPrincipais: (pasta: string, buscar: boolean) => chamar<SituacaoDoRepositorio[]>("situacao_das_principais", { pasta, buscar }),
  /** Traz a branch principal do remoto para estes repositórios (as pastas). */
  atualizarComAPrincipal: (pasta: string, repositorios: string[]) =>
    executarLongo("atualizar_com_a_principal", { pasta, repositorios }, () => chamar<ProjetoAtualizado[]>("ultima_atualizacao")),
  /** Simula ou roda um script pedido na Concluída. */
  rodarScript: (pasta: string, task_id: string, nome: string, valores: Record<string, string>, simular: boolean) =>
    executarLongo("rodar_script", { pasta, task_id, nome, valores, simular }, () => chamar<VisaoTask>("abrir_task", { pasta, task_id })),
  apagarScript: (pasta: string, task_id: string, nome: string) => chamar<VisaoTask>("apagar_script", { pasta, task_id, nome }),
  /** Roda de novo os scripts do último QA (sem IA). */
  /** Com `criterio_id`, só o script dele. */
  rodarScriptsQa: (pasta: string, task_id: string, criterio_id = "") =>
    executarLongo("rodar_scripts_qa", { pasta, task_id, criterio_id }, () => chamar<VisaoTask>("abrir_task", { pasta, task_id })),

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
  marcarCriterio: (pasta: string, task_id: string, criterio_id: string, marca: Marca, prova: ProvaDaMarca) =>
    chamar<VisaoTask>("marcar_criterio", { pasta, task_id, criterio_id, marca, ...prova }),
  registrarReject: (pasta: string, task_id: string, texto: string, criterio_id: string, esperado: string) =>
    chamar<VisaoTask>("registrar_reject", { pasta, task_id, texto, criterio_id, esperado }),
  intervir: (pasta: string, task_id: string, texto: string, na_spec: boolean) =>
    chamar<VisaoTask>("intervir", { pasta, task_id, texto, na_spec }),
  /** Suas respostas às perguntas dos agentes sobre o escopo. */
  responderPerguntas: (pasta: string, task_id: string, respostas: RespostaPergunta[]) =>
    chamar<VisaoTask>("responder_perguntas", { pasta, task_id, respostas }),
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
  /** `conteudo`: o arquivo em base64. Mesmo nome = substitui. */
  /** `artigo` vazio = não é uma regra. */
  decidirErroRepetido: (pasta: string, tipo: string, artigo: string) => chamar<VisaoConstituicao>("decidir_erro_repetido", { pasta, tipo, artigo }),
  anexarNaConstituicao: (pasta: string, nome: string, conteudo: string) =>
    chamar<VisaoConstituicao>("anexar_na_constituicao", { pasta, nome, conteudo }),
  descreverAnexo: (pasta: string, nome: string, descricao: string) =>
    chamar<VisaoConstituicao>("descrever_anexo", { pasta, nome, descricao }),
  removerAnexo: (pasta: string, nome: string) =>
    chamar<VisaoConstituicao>("remover_anexo", { pasta, nome }),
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
    executarLongo("executar_analise", { pasta, analise, instrucao }, () => chamar<VisaoAnalises>("ler_analises", { pasta })),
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
  /** Sem `pasta`: a do projeto aberto aqui. Com: a desse projeto (usado no outro PC). */
  lerEntrada: (pasta?: string) => chamar<VisaoEntrada>("ler_entrada", pasta ? { pasta } : {}),
  // Avisos no Slack ou no Teams (deste PC)
  lerAvisos: () => chamar<VisaoAvisos>("ler_avisos"),
  salvarAvisos: (config: ConfigAvisos) => chamar<VisaoAvisos>("salvar_avisos", { config }),
  guardarWebhook: (endereco: string) => chamar<VisaoAvisos>("guardar_webhook", { endereco }),
  esquecerWebhook: () => chamar<VisaoAvisos>("esquecer_webhook"),
  testarAviso: () => chamar<VisaoAvisos>("testar_aviso"),
  // Cópia de segurança da .memoria (deste PC)
  lerCopias: (pasta: string) => chamar<VisaoCopias>("ler_copias", { pasta }),
  salvarCopias: (pasta: string, config: ConfigCopia) => chamar<VisaoCopias>("salvar_copias", { pasta, config }),
  copiarMemoria: (pasta: string) => chamar<VisaoCopias>("copiar_memoria", { pasta }),
  restaurarMemoria: (pasta: string, arquivo: string) => chamar<VisaoCopias>("restaurar_memoria", { pasta, arquivo }),
  outroPcConectar: (endereco: string, codigo: string) => chamar<SituacaoOutroPc>("outro_pc_conectar", { endereco, codigo }),
  outroPcDesconectar: () => chamar<void>("outro_pc_desconectar"),
  atualizarEntrada: () => chamar<void>("atualizar_entrada"),
  criarTaskDeItem: (pasta: string, item: ItemExterno) =>
    chamar<VisaoTask>("criar_task_de_item", { pasta, item }),

  // Ferramentas de IA (Claude Code, Copilot CLI, Copilot no VS Code)
  listarFerramentas: (pasta: string) =>
    chamar<InfoFerramenta[]>("listar_ferramentas", { pasta }),

  // Biblioteca de conceitos (pessoal) e o prompt de cada agente
  listarBiblioteca: () => chamar<VisaoBiblioteca>("listar_biblioteca"),
  salvarConceito: (conceito: Conceito) =>
    chamar<VisaoBiblioteca>("salvar_conceito", { conceito }),
  apagarConceito: (id: string) =>
    chamar<VisaoBiblioteca>("apagar_conceito", { id }),
  adicionarExemplo: (id: string) =>
    chamar<VisaoBiblioteca>("adicionar_exemplo", { id }),
  /** `pasta` nula = só a biblioteca; com ela, também dá os conceitos à equipe. */
  adicionarPacote: (pasta: string | null) =>
    chamar<VisaoBiblioteca>("adicionar_pacote", { pasta }),
  previaPrompt: (pasta: string, papel: Papel) =>
    chamar<PromptMontado>("previa_prompt", { pasta, papel }),

  // Acesso pelo celular
  remotoSituacao: () => chamar<SituacaoRemoto>("remoto_situacao"),
  remotoLigar: () => chamar<SituacaoRemoto>("remoto_ligar"),
  remotoDesligar: () => chamar<SituacaoRemoto>("remoto_desligar"),
  aparelhosListar: () => chamar<AparelhoConectado[]>("aparelhos_listar"),
  aparelhosEsquecer: (id: string) => chamar<AparelhoConectado[]>("aparelhos_esquecer", { id }),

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

/** Escuta um evento do Rust com o conteúdo (payload). Fora do app, não faz nada. */
export async function aoEventoCom<T>(nome: string, aoReceber: (payload: T) => void): Promise<void> {
  const tauri = window.__TAURI__;
  if (!tauri) return;
  await tauri.event.listen<T>(nome, (e) => aoReceber(e.payload));
}

/** Escuta as linhas de progresso que o Rust emite durante uma execução. */
export async function aoProgresso(
  aoReceber: (linha: string) => void,
): Promise<void> {
  ouvintesProgresso.push(aoReceber);
  const tauri = window.__TAURI__;
  if (!tauri) return;
  await tauri.event.listen<{ linha: string }>("progresso", (evento) =>
    aoReceber(evento.payload.linha),
  );
}
