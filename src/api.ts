/**
 * A ponte com o Rust. Toda chamada e todo evento do app de mesa passam por aqui.
 *
 * O Tauri tem um comando só, `chamar`, que procura o nome na tabela de
 * `src-tauri/src/comandos/`. Controlando outro PC, é o Rust que leva o pedido até lá: a
 * tela não percebe a diferença. Os comandos que o celular também usa estão em comandos.ts.
 */

import { comandoDaTask, comandos } from "./comandos.js";
import { t } from "./i18n.js";
import type {
  Achados,
  Analise,
  AparelhoConectado,
  Conceito,
  ConfigAvisos,
  ConfigCopia,
  ConfigIntegracoes,
  ConfigProjeto,
  ConteudoDiff,
  ContextoAtual,
  CriterioEmCampos,
  EsperaVsCode,
  Etapa,
  Exportados,
  IndiceDaBusca,
  InfoFerramenta,
  ListaDiff,
  NovaVersao,
  Papel,
  ParteDaTask,
  PartesHarness,
  ProjetoAtualizado,
  ProjetoDaTask,
  PromptMontado,
  ResumoPainel,
  ResumoProjeto,
  SituacaoDoRepositorio,
  SituacaoOutroPc,
  SituacaoRemoto,
  SituacaoWidget,
  TipoDaTask,
  VisaoAgente,
  VisaoAmbiente,
  VisaoAnalises,
  VisaoAvisos,
  VisaoBiblioteca,
  VisaoConstituicao,
  VisaoCopias,
  VisaoIntegracoes,
  WorkspaceImportado,
} from "./tipos.js";

async function chamar<T>(comando: string, args: Record<string, unknown> = {}): Promise<T> {
  const tauri = window.__TAURI__;
  if (!tauri) throw new Error(t("Abra pelo app (npm run dev): o navegador comum não tem o backend em Rust."));
  try {
    return await tauri.core.invoke<T>("chamar", { comando, args });
  } catch (erro) {
    // O Rust manda o erro como texto (veja `impl Serialize for Erro`).
    throw new Error(String(erro));
  }
}

const daTask = comandoDaTask(chamar);

export const api = {
  ...comandos(chamar),

  // O app e a janela dele (a barra de título é da tela)
  verificarAtualizacao: () => chamar<NovaVersao | null>("verificar_atualizacao"),
  instalarAtualizacao: () => chamar<void>("instalar_atualizacao"),
  versaoApp: () => chamar<string>("versao_app"),
  abrirPaginaDaVersao: () => chamar<void>("abrir_pagina_da_versao"),
  nomeUsuario: () => chamar<string | null>("nome_usuario"),
  janelaMinimizar: () => chamar<void>("janela_minimizar"),
  janelaAlternarMaximizar: () => chamar<boolean>("janela_alternar_maximizar"),
  janelaMaximizada: () => chamar<boolean>("janela_maximizada"),
  janelaFechar: () => chamar<void>("janela_fechar"),
  definirAparencia: (aparencia: Aparencia) => chamar<Aparencia>("definir_aparencia", { aparencia }),
  avisarNoSistema: (titulo: string, texto: string) => chamar<void>("avisar_no_sistema", { titulo, texto }),

  // Projeto
  escolherPasta: () => chamar<string | null>("escolher_pasta"),
  indiceDaBusca: () => chamar<IndiceDaBusca>("indice_da_busca"),
  prepararProjeto: (pasta: string, criar_claude_md: boolean) => chamar<ResumoProjeto>("preparar_projeto", { pasta, criar_claude_md }),
  salvarConfig: (pasta: string, config: ConfigProjeto) => chamar<ConfigProjeto>("salvar_config", { pasta, config }),
  abrirArquivo: (pasta: string, relativo: string) => chamar<void>("abrir_arquivo", { pasta, relativo }),
  abrirNoVsCode: (pasta: string) => chamar<void>("abrir_no_vscode", { pasta }),
  /** Como está cada repositório da pasta aberta. `buscar`: antes, pergunta ao remoto. */
  situacaoDasPrincipais: (pasta: string, buscar: boolean) => chamar<SituacaoDoRepositorio[]>("situacao_das_principais", { pasta, buscar }),
  /** Traz a branch principal do remoto para estes repositórios (as pastas). */
  atualizarComAPrincipal: (pasta: string, repositorios: string[]) => chamar<ProjetoAtualizado[]>("atualizar_com_a_principal", { pasta, repositorios }),

  // Workspaces
  criarWorkspace: (nome: string, projetos: ProjetoDaTask[]) => chamar<string>("criar_workspace", { nome, projetos }),
  salvarWorkspace: (pasta: string, nome: string, projetos: ProjetoDaTask[]) => chamar<void>("salvar_workspace", { pasta, nome, projetos }),
  apagarWorkspace: (pasta: string) => chamar<void>("apagar_workspace", { pasta }),
  importarWorkspace: () => chamar<WorkspaceImportado | null>("importar_workspace"),

  // O painel do diff. Sem task, vale o projeto (ou o workspace) aberto.
  listarDiff: (pasta: string, task_id: string | null) => chamar<ListaDiff>("listar_diff", { pasta, task_id }),
  lerDiff: (pasta: string, task_id: string | null, projeto: string, caminho: string) => chamar<ConteudoDiff>("ler_diff", { pasta, task_id, projeto, caminho }),

  // Task
  apagarTask: (pasta: string, task_id: string) => chamar<void>("apagar_task", { pasta, task_id }),
  /** Volta a task direto para uma etapa anterior. */
  voltarPara: daTask<[etapa: Etapa]>("voltar_para", "etapa"),
  /** A task vista numa etapa que já passou (nada é gravado). */
  verEtapa: daTask<[etapa: Etapa]>("ver_etapa", "etapa"),
  /** Desfaz (ou refaz) o que a última execução do Desenvolvedor mudou no código. */
  voltarAtras: daTask<[refazer: boolean]>("voltar_atras", "refazer"),
  definirPequena: daTask<[pequena: boolean]>("definir_pequena", "pequena"),
  definirTipo: daTask<[tipo: TipoDaTask]>("definir_tipo", "tipo"),
  /** `texto`: a spec como está no editor. `criterio_id` vazio = um critério novo. */
  gravarCriterio: daTask<[texto: string, criterio_id: string, campos: CriterioEmCampos]>("gravar_criterio", "texto", "criterio_id", "campos"),
  dividirTask: daTask<[partes: ParteDaTask[]]>("dividir_task", "partes"),
  definirProjetosDaTask: daTask<[projetos: ProjetoDaTask[]]>("definir_projetos_da_task", "projetos"),
  // A branch e a cópia do código são do PC onde o código está (outro PC recusa).
  criarBranch: daTask<[nome: string, da_principal: boolean]>("criar_branch", "nome", "da_principal"),
  criarCopia: daTask<[nome: string]>("criar_copia", "nome"),
  tirarCopia: daTask("tirar_copia"),
  /** Simula ou roda um script pedido na Concluída. */
  rodarScript: daTask<[nome: string, valores: Record<string, string>, simular: boolean]>("rodar_script", "nome", "valores", "simular"),
  apagarScript: daTask<[nome: string]>("apagar_script", "nome"),
  exportarScripts: (pasta: string, task_id: string, destino: string) => chamar<Exportados>("exportar_scripts", { pasta, task_id, destino }),
  tabelaEvidencias: (pasta: string, task_id: string) => chamar<string>("tabela_evidencias", { pasta, task_id }),

  // Constituição, ambiente e dados de teste (task_id null = do projeto)
  lerConstituicao: (pasta: string) => chamar<VisaoConstituicao>("ler_constituicao", { pasta }),
  salvarConstituicao: (pasta: string, texto: string) => chamar<VisaoConstituicao>("salvar_constituicao", { pasta, texto }),
  /** `artigo` vazio = não é uma regra. */
  decidirErroRepetido: (pasta: string, tipo: string, artigo: string) => chamar<VisaoConstituicao>("decidir_erro_repetido", { pasta, tipo, artigo }),
  /** `conteudo`: o arquivo em base64. Mesmo nome = substitui. */
  anexarNaConstituicao: (pasta: string, nome: string, conteudo: string) => chamar<VisaoConstituicao>("anexar_na_constituicao", { pasta, nome, conteudo }),
  descreverAnexo: (pasta: string, nome: string, descricao: string) => chamar<VisaoConstituicao>("descrever_anexo", { pasta, nome, descricao }),
  removerAnexo: (pasta: string, nome: string) => chamar<VisaoConstituicao>("remover_anexo", { pasta, nome }),
  lerAmbiente: (pasta: string, task_id: string | null) => chamar<VisaoAmbiente>("ler_ambiente", { pasta, task_id }),
  salvarAmbiente: (pasta: string, task_id: string | null, texto: string) => chamar<VisaoAmbiente>("salvar_ambiente", { pasta, task_id, texto }),
  abrirPastaDados: (pasta: string, task_id: string | null) => chamar<void>("abrir_pasta_dados", { pasta, task_id }),

  // Análises do projeto: harness e regras de negócio
  executarAnalise: (pasta: string, analise: Analise, instrucao: string) => chamar<VisaoAnalises>("executar_analise", { pasta, analise, instrucao }),
  aplicarHarness: (pasta: string, partes: PartesHarness) => chamar<string[]>("aplicar_harness", { pasta, partes }),
  abrirRelatorio: (pasta: string) => chamar<void>("abrir_relatorio", { pasta }),

  // A equipe, as ferramentas de IA e a biblioteca de conceitos (pessoal)
  listarEquipe: (pasta: string) => chamar<VisaoAgente[]>("listar_equipe", { pasta }),
  personalizarSkill: (pasta: string, papel: Papel) => chamar<string>("personalizar_skill", { pasta, papel }),
  restaurarSkill: (pasta: string, papel: Papel) => chamar<void>("restaurar_skill", { pasta, papel }),
  previaPrompt: (pasta: string, papel: Papel) => chamar<PromptMontado>("previa_prompt", { pasta, papel }),
  listarFerramentas: (pasta: string) => chamar<InfoFerramenta[]>("listar_ferramentas", { pasta }),
  listarBiblioteca: () => chamar<VisaoBiblioteca>("listar_biblioteca"),
  salvarConceito: (conceito: Conceito) => chamar<VisaoBiblioteca>("salvar_conceito", { conceito }),
  apagarConceito: (id: string) => chamar<VisaoBiblioteca>("apagar_conceito", { id }),
  adicionarExemplo: (id: string) => chamar<VisaoBiblioteca>("adicionar_exemplo", { id }),
  /** `pasta` nula = só a biblioteca; com ela, também dá os conceitos à equipe. */
  adicionarPacote: (pasta: string | null) => chamar<VisaoBiblioteca>("adicionar_pacote", { pasta }),

  /** O pedido esperando o chat do VS Code, se houver. */
  vscodeSituacao: () => chamar<EsperaVsCode | null>("vscode_situacao"),
  vscodeReenviar: () => chamar<void>("vscode_reenviar"),
  vscodeAbrir: (pedido: boolean) => chamar<void>("vscode_abrir", { pedido }),
  vscodeColarResposta: (texto: string) => chamar<void>("vscode_colar_resposta", { texto }),

  // Jira, GitHub, avisos no Slack ou no Teams e a cópia da .memoria
  lerIntegracoes: () => chamar<VisaoIntegracoes>("ler_integracoes"),
  salvarIntegracoes: (config: ConfigIntegracoes) => chamar<VisaoIntegracoes>("salvar_integracoes", { config }),
  guardarTokenJira: (token: string) => chamar<VisaoIntegracoes>("guardar_token_jira", { token }),
  esquecerTokenJira: () => chamar<VisaoIntegracoes>("esquecer_token_jira"),
  /** No Jira inteiro e em todas as issues do repositório, sem a JQL nem o filtro do projeto. */
  procurarItens: (pasta: string, texto: string) => chamar<Achados>("procurar_itens", { pasta, texto }),
  atualizarEntrada: () => chamar<void>("atualizar_entrada"),
  lerAvisos: () => chamar<VisaoAvisos>("ler_avisos"),
  salvarAvisos: (config: ConfigAvisos) => chamar<VisaoAvisos>("salvar_avisos", { config }),
  guardarWebhook: (endereco: string) => chamar<VisaoAvisos>("guardar_webhook", { endereco }),
  esquecerWebhook: () => chamar<VisaoAvisos>("esquecer_webhook"),
  testarAviso: () => chamar<VisaoAvisos>("testar_aviso"),
  lerCopias: (pasta: string) => chamar<VisaoCopias>("ler_copias", { pasta }),
  salvarCopias: (pasta: string, config: ConfigCopia) => chamar<VisaoCopias>("salvar_copias", { pasta, config }),
  copiarMemoria: (pasta: string) => chamar<VisaoCopias>("copiar_memoria", { pasta }),
  restaurarMemoria: (pasta: string, arquivo: string) => chamar<VisaoCopias>("restaurar_memoria", { pasta, arquivo }),

  // O widget
  widgetSituacao: () => chamar<SituacaoWidget>("widget_situacao"),
  widgetAlternar: () => chamar<boolean>("widget_alternar"),
  widgetFixar: (sempre_na_frente: boolean) => chamar<void>("widget_fixar", { sempre_na_frente }),
  widgetAbrirTask: (pasta: string, task_id: string) => chamar<void>("widget_abrir_task", { pasta, task_id }),
  contextoAtual: () => chamar<ContextoAtual>("contexto_atual"),
  definirContexto: (pasta: string | null, task_id: string | null) => chamar<void>("definir_contexto", { pasta, task_id }),
  painelDoProjeto: (pasta: string) => chamar<ResumoPainel>("painel_do_projeto", { pasta }),

  // Acesso pelo celular e o controle de outro PC
  remotoSituacao: () => chamar<SituacaoRemoto>("remoto_situacao"),
  remotoLigar: () => chamar<SituacaoRemoto>("remoto_ligar"),
  remotoDesligar: () => chamar<SituacaoRemoto>("remoto_desligar"),
  aparelhosListar: () => chamar<AparelhoConectado[]>("aparelhos_listar"),
  aparelhosEsquecer: (id: string) => chamar<AparelhoConectado[]>("aparelhos_esquecer", { id }),
  outroPcSituacao: () => chamar<SituacaoOutroPc | null>("outro_pc_situacao"),
  outroPcConectar: (endereco: string, codigo: string) => chamar<void>("outro_pc_conectar", { endereco, codigo }),
  outroPcDesconectar: () => chamar<void>("outro_pc_desconectar"),
};

/** Escuta um evento do Rust, ou do Tauri (ex.: "tauri://resize"). Fora do app, não faz nada. */
export async function ouvir<T>(evento: string, aoReceber: (conteudo: T) => void): Promise<void> {
  await window.__TAURI__?.event.listen<T>(evento, (e) => aoReceber(e.payload));
}
