//! A ponte com o front: cada função `#[tauri::command]` pode ser chamada do
//! TypeScript com `invoke("nome_da_funcao", { argumentos })` (veja `src/api.ts`).
//!
//! Regras desta camada:
//! - **fina**: valida a pasta, chama `fluxo` e devolve. Nenhuma regra de negócio aqui;
//! - os nomes dos argumentos no JS são os mesmos do Rust (`rename_all = "snake_case"`;
//!   sem isso, o Tauri esperaria `taskId` em vez de `task_id`);
//! - o valor de retorno vira JSON (precisa de `Serialize`); o `Err` vira a mensagem
//!   da promise rejeitada no front.
//!
//! Três tipos de comando, conforme o tempo que levam:
//! - **rápidos** (ler/gravar arquivos pequenos): `#[tauri::command(async, ...)]` numa
//!   função comum. O `async` faz rodar fora da thread da janela, então a tela não trava;
//! - **demorados** (Claude, testes, diálogo de pasta): `async fn` + `spawn_blocking`.
//!   O trabalho bloqueante vai para um pool de threads próprio para isso, e o
//!   `await` espera sem ocupar o runtime;
//! - `parar_execucao`: comum e síncrono, porque usa o estado global (`State`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::aparencia::{self, Aparencia};
use crate::armazem;
use crate::avisos::{self, Aviso, ConfigAvisos, TipoDeAviso, VisaoAvisos};
use crate::biblioteca::Conceito;
use crate::copia_da_memoria::{self, ConfigCopia, VisaoCopias};
use crate::diff;
use crate::equipe::VisaoAgente;
use crate::erro::{Erro, Resultado};
use crate::fluxo::{self, ParteDaTask, VisaoTask};
use crate::modelo::{AjusteCriterio, ConfigProjeto, DecisaoAchado, Etapa, ItemMemoria, Marca, Papel, ProjetoDaTask, RespostaPergunta, TipoDaTask, TipoPendencia};
use crate::processo::ProcessoAtual;
use crate::projeto::{self, ResumoProjeto};
use crate::prompts::Acao;
use crate::regra;
use crate::remoto::{self, Diario, Remoto, SituacaoRemoto};
use crate::sincronizar::{self, ProjetoAtualizado, SituacaoDoRepositorio};
use crate::spec::CriterioEmCampos;
use crate::workspace::{self, ItemWorkspace};

/// Evento emitido a cada passo de uma execução (o front escuta em `execucao.ts`).
const EVENTO_PROGRESSO: &str = "progresso";

#[derive(Serialize, Clone)]
struct Progresso {
    linha: String,
}

/// Pasta de dados do app (lista de projetos recentes).
fn dir_app(app: &AppHandle) -> Resultado<PathBuf> {
    Ok(app.path().app_config_dir()?)
}

// --- Projeto ---------------------------------------------------------------

/// Abre o diálogo nativo de escolher pasta. `None` se o dev cancelar.
#[tauri::command(rename_all = "snake_case")]
pub async fn escolher_pasta(app: AppHandle) -> Resultado<Option<String>> {
    // O diálogo "blocking" espera o clique: não pode rodar na thread da janela.
    let escolha = tauri::async_runtime::spawn_blocking(move || app.dialog().file().set_title("Abrir projeto").blocking_pick_folder())
        .await
        .map_err(|e| regra!("O diálogo falhou: {e}"))?;
    Ok(escolha.and_then(|p| p.as_path().map(|c| c.display().to_string())))
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn projetos_recentes(app: AppHandle) -> Resultado<Vec<String>> {
    Ok(armazem::ler_recentes(&dir_app(&app)?))
}

/// Os projetos, workspaces e tasks que o app conhece (o Ctrl+K procura aqui).
#[tauri::command(async)]
pub fn indice_da_busca(app: AppHandle) -> Resultado<projeto::Indice> {
    Ok(projeto::indice(&dir_app(&app)?))
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn abrir_projeto(app: AppHandle, pasta: String) -> Resultado<ResumoProjeto> {
    let p = armazem::validar_projeto(&pasta)?;
    let dir = dir_app(&app)?;
    // Os workspaces têm a lista deles (e ela não esquece os antigos).
    if !workspace::eh_workspace(&p) {
        armazem::lembrar_recente(&dir, &pasta)?;
    }
    let mut resumo = projeto::abrir(&p);
    // Tasks de outros projetos (recentes) que também mexem neste.
    resumo.tasks_de_outros = crate::multiprojeto::tasks_relacionadas(&dir, &p);
    // A Entrada passa a acompanhar este projeto (Jira e GitHub, ao vivo).
    app.state::<crate::entrada::Entrada>().acompanhar(p.clone());
    // A cópia de segurança do dia, sem segurar a tela. Se falhar, a Visão mostra que a
    // última é antiga.
    std::thread::spawn(move || copia_da_memoria::copiar_se_for_a_hora(&dir, &p));
    Ok(resumo)
}

// --- Workspaces ------------------------------------------------------------

#[tauri::command(async)]
pub fn listar_workspaces() -> Vec<ItemWorkspace> {
    workspace::listar()
}

/// Cria um workspace e devolve a pasta dele (para abrir em seguida).
#[tauri::command(async, rename_all = "snake_case")]
pub fn criar_workspace(nome: String, projetos: Vec<ProjetoDaTask>) -> Resultado<String> {
    Ok(workspace::criar(&nome, &projetos)?.display().to_string())
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn salvar_workspace(pasta: String, nome: String, projetos: Vec<ProjetoDaTask>) -> Resultado<()> {
    workspace::salvar(&armazem::validar_projeto(&pasta)?, &nome, &projetos)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn apagar_workspace(pasta: String) -> Resultado<()> {
    workspace::apagar(&armazem::validar_projeto(&pasta)?)
}

/// Escolhe um `.code-workspace` do VS Code e lê as pastas dele. `None` se cancelar.
/// Nada é criado: a tela mostra o que veio e você confirma.
#[tauri::command(rename_all = "snake_case")]
pub async fn importar_workspace(app: AppHandle) -> Resultado<Option<workspace::Importado>> {
    let escolha = tauri::async_runtime::spawn_blocking(move || {
        app.dialog().file().set_title("Importar workspace do VS Code").add_filter("VS Code", &["code-workspace"]).blocking_pick_file()
    })
    .await
    .map_err(|e| regra!("O diálogo falhou: {e}"))?;
    escolha.and_then(|a| a.as_path().map(|c| workspace::importar_vscode(c))).transpose()
}

/// Abre o projeto (ou o workspace, com todos os projetos dele) no VS Code.
#[tauri::command(async, rename_all = "snake_case")]
pub fn abrir_no_vscode(pasta: String) -> Resultado<()> {
    crate::copilot::abrir_pasta_no_vscode(&armazem::validar_projeto(&pasta)?)
}

// O painel do diff (diff.rs). Sem `task_id`, vale o projeto (ou o workspace) aberto.

#[tauri::command(async, rename_all = "snake_case")]
pub fn listar_diff(pasta: String, task_id: Option<String>) -> Resultado<diff::ListaDiff> {
    diff::listar(&armazem::validar_projeto(&pasta)?, task_id.as_deref())
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn ler_diff(pasta: String, task_id: Option<String>, projeto: String, caminho: String) -> Resultado<diff::ConteudoDiff> {
    diff::ler(&armazem::validar_projeto(&pasta)?, task_id.as_deref(), &projeto, &caminho)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn preparar_projeto(pasta: String, criar_claude_md: bool) -> Resultado<ResumoProjeto> {
    let p = armazem::validar_projeto(&pasta)?;
    projeto::preparar(&p, criar_claude_md)?;
    Ok(projeto::resumo(&p))
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn salvar_config(app: AppHandle, pasta: String, config: ConfigProjeto) -> Resultado<ConfigProjeto> {
    let salvo = fluxo::salvar_config(&armazem::validar_projeto(&pasta)?, config)?;
    // As fontes (Jira/GitHub) podem ter mudado: a Entrada busca de novo.
    app.state::<crate::entrada::Entrada>().atualizar_agora();
    Ok(salvo)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn listar_equipe(pasta: String) -> Resultado<Vec<VisaoAgente>> {
    Ok(fluxo::listar_equipe(&armazem::validar_projeto(&pasta)?))
}

/// Cria a cópia da skill no projeto e a abre no editor padrão.
#[tauri::command(async, rename_all = "snake_case")]
pub fn personalizar_skill(app: AppHandle, pasta: String, papel: Papel) -> Resultado<String> {
    let caminho = fluxo::personalizar_skill(&armazem::validar_projeto(&pasta)?, papel)?;
    let texto = caminho.display().to_string();
    app.opener().open_path(texto.clone(), None::<&str>).map_err(|e| Erro::Tauri(e.to_string()))?;
    Ok(texto)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn restaurar_skill(pasta: String, papel: Papel) -> Resultado<()> {
    fluxo::restaurar_skill(&armazem::validar_projeto(&pasta)?, papel)
}

/// Abre um arquivo do projeto no programa padrão. Só caminhos relativos e de
/// dentro do projeto: o front não consegue abrir um arquivo qualquer do disco.
#[tauri::command(async, rename_all = "snake_case")]
pub fn abrir_arquivo(app: AppHandle, pasta: String, relativo: String) -> Resultado<()> {
    let p = armazem::validar_projeto(&pasta)?;
    if relativo.contains("..") || PathBuf::from(&relativo).is_absolute() {
        return Err(regra!("Caminho fora do projeto: {relativo}"));
    }
    let alvo = p.join(&relativo);
    if !alvo.exists() {
        return Err(regra!("{relativo} não existe."));
    }
    app.opener().open_path(alvo.display().to_string(), None::<&str>).map_err(|e| Erro::Tauri(e.to_string()))
}

// --- Task ------------------------------------------------------------------

#[tauri::command(async, rename_all = "snake_case")]
pub fn criar_task(pasta: String, titulo: String) -> Resultado<VisaoTask> {
    fluxo::criar_task(&armazem::validar_projeto(&pasta)?, &titulo)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn definir_pequena(pasta: String, task_id: String, pequena: bool) -> Resultado<VisaoTask> {
    fluxo::definir_pequena(&armazem::validar_projeto(&pasta)?, &task_id, pequena)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn definir_tags(pasta: String, task_id: String, tags: Vec<String>) -> Resultado<VisaoTask> {
    fluxo::definir_tags(&armazem::validar_projeto(&pasta)?, &task_id, &tags)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn abrir_task(pasta: String, task_id: String) -> Resultado<VisaoTask> {
    fluxo::abrir_task(&armazem::validar_projeto(&pasta)?, &task_id)
}

/// Muda o tipo da task (bug, tela, endpoint, refatoração): o modelo da spec acompanha.
#[tauri::command(async, rename_all = "snake_case")]
pub fn definir_tipo(pasta: String, task_id: String, tipo: TipoDaTask) -> Resultado<VisaoTask> {
    fluxo::definir_tipo(&armazem::validar_projeto(&pasta)?, &task_id, tipo)
}

/// Grava um critério escrito nos campos dado, quando e então. `texto`: a spec do editor.
#[tauri::command(async, rename_all = "snake_case")]
pub fn gravar_criterio(pasta: String, task_id: String, texto: String, criterio_id: String, campos: CriterioEmCampos) -> Resultado<VisaoTask> {
    fluxo::gravar_criterio(&armazem::validar_projeto(&pasta)?, &task_id, &texto, &criterio_id, &campos)
}

/// Divide a task em partes, em ordem.
#[tauri::command(async, rename_all = "snake_case")]
pub fn dividir_task(app: AppHandle, pasta: String, task_id: String, partes: Vec<ParteDaTask>) -> Resultado<VisaoTask> {
    let processos = app.state::<ProcessoAtual>();
    let _reserva = processos.reservar("dividindo a task")?;
    fluxo::dividir_task(&armazem::validar_projeto(&pasta)?, &task_id, &partes)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn liberar_teto(pasta: String, task_id: String, teto_usd: f64) -> Resultado<VisaoTask> {
    fluxo::liberar_teto(&armazem::validar_projeto(&pasta)?, &task_id, teto_usd)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn esquecer_interrompida(pasta: String, task_id: String) -> Resultado<VisaoTask> {
    fluxo::esquecer_interrompida(&armazem::validar_projeto(&pasta)?, &task_id)
}

/// Cria a branch da task, com nada rodando: o código não muda embaixo de um agente.
#[tauri::command(async, rename_all = "snake_case")]
pub fn criar_branch(app: AppHandle, pasta: String, task_id: String, nome: String, da_principal: bool) -> Resultado<VisaoTask> {
    let processos = app.state::<ProcessoAtual>();
    let _reserva = processos.reservar("criando a branch")?;
    fluxo::criar_branch(&armazem::validar_projeto(&pasta)?, &task_id, &nome, da_principal)
}

/// Cria a cópia do código da task. Preparar a pasta (`npm ci`) pode demorar.
#[tauri::command(rename_all = "snake_case")]
pub async fn criar_copia(app: AppHandle, pasta: String, task_id: String, nome: String) -> Resultado<VisaoTask> {
    let projeto = armazem::validar_projeto(&pasta)?;
    tauri::async_runtime::spawn_blocking(move || {
        let processos = app.state::<ProcessoAtual>();
        let reserva = processos.reservar("cópia do código")?;
        comecar(&app, "Cópia do código", &task_id, "pc");
        let resultado = fluxo::criar_copia(&projeto, &task_id, &nome, |pid| reserva.definir_pid(pid), || reserva.cancelado(), |linha| {
            app.state::<Diario>().linha(&linha);
            let _ = app.emit(EVENTO_PROGRESSO, Progresso { linha });
        });
        terminar(&app, &task_id, "pc", &resultado);
        resultado
    })
    .await
    .map_err(|e| regra!("A cópia falhou: {e}"))?
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn tirar_copia(app: AppHandle, pasta: String, task_id: String) -> Resultado<VisaoTask> {
    let processos = app.state::<ProcessoAtual>();
    let _reserva = processos.reservar("tirando a cópia do código")?;
    fluxo::tirar_copia(&armazem::validar_projeto(&pasta)?, &task_id)
}

/// Leva os testes do QA para uma pasta do projeto.
#[tauri::command(async, rename_all = "snake_case")]
pub fn exportar_scripts(pasta: String, task_id: String, destino: String) -> Resultado<crate::exportar::Exportados> {
    fluxo::exportar_scripts(&armazem::validar_projeto(&pasta)?, &task_id, &destino)
}

// --- A cópia de segurança da .memoria ---------------------------------------

#[tauri::command(async, rename_all = "snake_case")]
pub fn ler_copias(app: AppHandle, pasta: String) -> Resultado<VisaoCopias> {
    Ok(copia_da_memoria::visao(&dir_app(&app)?, &armazem::validar_projeto(&pasta)?))
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn salvar_copias(app: AppHandle, pasta: String, config: ConfigCopia) -> Resultado<VisaoCopias> {
    let dir = dir_app(&app)?;
    copia_da_memoria::gravar_config(&dir, &config)?;
    Ok(copia_da_memoria::visao(&dir, &armazem::validar_projeto(&pasta)?))
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn copiar_memoria(app: AppHandle, pasta: String) -> Resultado<VisaoCopias> {
    let (dir, projeto) = (dir_app(&app)?, armazem::validar_projeto(&pasta)?);
    copia_da_memoria::copiar(&dir, &projeto)?;
    Ok(copia_da_memoria::visao(&dir, &projeto))
}

/// Volta uma cópia. Com nada rodando: um agente gravaria a task por cima.
#[tauri::command(async, rename_all = "snake_case")]
pub fn restaurar_memoria(app: AppHandle, pasta: String, arquivo: String) -> Resultado<VisaoCopias> {
    let (dir, projeto) = (dir_app(&app)?, armazem::validar_projeto(&pasta)?);
    let processos = app.state::<ProcessoAtual>();
    let _reserva = processos.reservar("restaurando a memória")?;
    copia_da_memoria::restaurar(&dir, &projeto, &arquivo)?;
    Ok(copia_da_memoria::visao(&dir, &projeto))
}

// --- Avisos no Slack ou no Teams --------------------------------------------

#[tauri::command(async, rename_all = "snake_case")]
pub fn ler_avisos(app: AppHandle) -> Resultado<VisaoAvisos> {
    Ok(avisos::visao(&dir_app(&app)?))
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn salvar_avisos(app: AppHandle, config: ConfigAvisos) -> Resultado<VisaoAvisos> {
    let dir = dir_app(&app)?;
    avisos::gravar_config(&dir, &config)?;
    Ok(avisos::visao(&dir))
}

/// O endereço vai direto para o Gerenciador de Credenciais do Windows.
#[tauri::command(async, rename_all = "snake_case")]
pub fn guardar_webhook(app: AppHandle, endereco: String) -> Resultado<VisaoAvisos> {
    avisos::guardar_webhook(&endereco)?;
    Ok(avisos::visao(&dir_app(&app)?))
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn esquecer_webhook(app: AppHandle) -> Resultado<VisaoAvisos> {
    avisos::esquecer_webhook();
    Ok(avisos::visao(&dir_app(&app)?))
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn testar_aviso(app: AppHandle) -> Resultado<VisaoAvisos> {
    avisos::testar()?;
    Ok(avisos::visao(&dir_app(&app)?))
}

/// Exclui uma task. Só com nada rodando: um agente no meio gravaria a task de volta.
#[tauri::command(async, rename_all = "snake_case")]
pub fn apagar_task(app: AppHandle, pasta: String, task_id: String) -> Resultado<()> {
    apagar_task_reservando(&app, &armazem::validar_projeto(&pasta)?, &task_id)
}

pub fn apagar_task_reservando(app: &AppHandle, projeto: &Path, task_id: &str) -> Resultado<()> {
    let processos = app.state::<ProcessoAtual>();
    let _reserva = processos.reservar("excluindo uma task")?;
    fluxo::apagar_task(projeto, task_id)?;
    // O item do Jira ou do GitHub de onde ela veio volta a ficar livre na Entrada.
    app.state::<crate::entrada::Entrada>().atualizar_agora();
    Ok(())
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn salvar_spec(pasta: String, task_id: String, texto: String) -> Resultado<VisaoTask> {
    fluxo::salvar_spec(&armazem::validar_projeto(&pasta)?, &task_id, &texto)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn aprovar_plano(pasta: String, task_id: String, aprovado: bool) -> Resultado<VisaoTask> {
    fluxo::aprovar_plano(&armazem::validar_projeto(&pasta)?, &task_id, aprovado)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn avancar(pasta: String, task_id: String, justificativa: String) -> Resultado<VisaoTask> {
    fluxo::avancar(&armazem::validar_projeto(&pasta)?, &task_id, &justificativa)
}

/// Define os outros projetos da task (task com mais de um projeto).
#[tauri::command(async, rename_all = "snake_case")]
pub fn definir_projetos_da_task(pasta: String, task_id: String, projetos: Vec<ProjetoDaTask>) -> Resultado<VisaoTask> {
    fluxo::definir_projetos_da_task(&armazem::validar_projeto(&pasta)?, &task_id, projetos)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn voltar(pasta: String, task_id: String) -> Resultado<VisaoTask> {
    fluxo::voltar(&armazem::validar_projeto(&pasta)?, &task_id)
}

// --- Copilot no VS Code (enquanto espera a resposta) -----------------------

/// O pedido esperando o chat do VS Code, se houver (o painel de progresso pergunta).
#[tauri::command]
pub fn vscode_situacao() -> Option<crate::copilot::EsperaVsCode> {
    crate::copilot::espera_atual()
}

/// Manda o mesmo pedido de novo ao chat do VS Code.
#[tauri::command(async)]
pub fn vscode_reenviar() -> Resultado<()> {
    crate::copilot::reenviar()
}

/// Traz o VS Code para a frente (com `pedido`, abre o arquivo do pedido).
#[tauri::command(async)]
pub fn vscode_abrir(pedido: bool) -> Resultado<()> {
    crate::copilot::abrir_no_vscode(pedido)
}

/// A resposta do Copilot colada à mão (termina a espera).
#[tauri::command(async)]
pub fn vscode_colar_resposta(texto: String) -> Resultado<()> {
    crate::copilot::colar_resposta(&texto)
}

/// Volta a task direto para uma etapa anterior (clique na barra de etapas).
#[tauri::command(async, rename_all = "snake_case")]
pub fn voltar_para(pasta: String, task_id: String, etapa: Etapa) -> Resultado<VisaoTask> {
    fluxo::voltar_para(&armazem::validar_projeto(&pasta)?, &task_id, etapa)
}

/// A task vista numa etapa que já passou (só leitura: nada é gravado).
#[tauri::command(async, rename_all = "snake_case")]
pub fn ver_etapa(pasta: String, task_id: String, etapa: Etapa) -> Resultado<VisaoTask> {
    fluxo::ver_etapa(&armazem::validar_projeto(&pasta)?, &task_id, etapa)
}

// --- Execuções demoradas ---------------------------------------------------

/// Roda um agente de IA. Pode levar minutos: vai para `spawn_blocking`.
#[tauri::command(rename_all = "snake_case")]
pub async fn executar(app: AppHandle, pasta: String, task_id: String, acao: Acao, instrucao: String) -> Resultado<VisaoTask> {
    let projeto = armazem::validar_projeto(&pasta)?;
    // `move` leva para a outra thread tudo o que a closure usa (app, projeto…).
    tauri::async_runtime::spawn_blocking(move || executar_bloqueando(&app, &projeto, &task_id, acao, &instrucao, "pc"))
        .await
        .map_err(|e| regra!("A execução falhou: {e}"))?
}

/// Roda o comando de teste do projeto.
#[tauri::command(rename_all = "snake_case")]
pub async fn rodar_verificacao(app: AppHandle, pasta: String, task_id: String) -> Resultado<VisaoTask> {
    let projeto = armazem::validar_projeto(&pasta)?;
    tauri::async_runtime::spawn_blocking(move || verificar_bloqueando(&app, &projeto, &task_id, "pc"))
        .await
        .map_err(|e| regra!("A verificação falhou: {e}"))?
}

/// O caminho único de uma execução de IA, pedida pelo PC ou pelo celular:
/// reserva a vaga, manda cada linha de progresso para a janela e para o diário
/// (que o celular lê) e avisa o fim. Bloqueia: nunca chame da thread da janela.
///
/// `origem` = `"pc"` ou `"celular"`. Quando vem do celular, a janela do PC é
/// avisada do começo e do fim (para abrir o painel e reler a task).
pub fn executar_bloqueando(app: &AppHandle, projeto: &Path, task_id: &str, acao: Acao, instrucao: &str, origem: &str) -> Resultado<VisaoTask> {
    let instrucao = instrucao.to_string();
    agente_bloqueando(app, projeto, task_id, &titulo_da_acao(acao), origem, |dir, ao_iniciar, deve_parar, ao_progresso| {
        fluxo::executar(projeto, dir, task_id, acao, &instrucao, ao_iniciar, deve_parar, ao_progresso)
    })
}

/// O piloto automático (piloto.rs), numa vaga só do começo ao fim.
pub fn piloto_bloqueando(app: &AppHandle, projeto: &Path, task_id: &str, origem: &str) -> Resultado<VisaoTask> {
    agente_bloqueando(app, projeto, task_id, "Piloto automático", origem, |dir, ao_iniciar, deve_parar, ao_progresso| {
        fluxo::seguir_sozinho(projeto, dir, task_id, ao_iniciar, deve_parar, ao_progresso)
    })
}

/// Segue sozinho enquanto os gates passam e para no primeiro que precisa de você.
#[tauri::command(rename_all = "snake_case")]
pub async fn seguir_sozinho(app: AppHandle, pasta: String, task_id: String) -> Resultado<VisaoTask> {
    let projeto = armazem::validar_projeto(&pasta)?;
    tauri::async_runtime::spawn_blocking(move || piloto_bloqueando(&app, &projeto, &task_id, "pc"))
        .await
        .map_err(|e| regra!("O piloto automático falhou: {e}"))?
}

fn titulo_da_acao(acao: Acao) -> String {
    format!("{} · {}", crate::equipe::perfil(acao.papel()).nome, acao.id().replace('_', " "))
}

/// Os ganchos de uma execução: o PID, se pediram para parar e o progresso.
type AoIniciar<'a> = &'a dyn Fn(u32);
type DeveParar<'a> = &'a dyn Fn() -> bool;
type AoProgresso<'a> = &'a mut dyn FnMut(String);

fn agente_bloqueando(
    app: &AppHandle,
    projeto: &Path,
    task_id: &str,
    titulo: &str,
    origem: &str,
    rodar: impl FnOnce(&Path, AoIniciar, DeveParar, AoProgresso) -> Resultado<VisaoTask>,
) -> Resultado<VisaoTask> {
    // O estado global é pego aqui: `State` não atravessa threads por referência,
    // mas o `AppHandle` (dono) sim.
    let processos = app.state::<ProcessoAtual>();
    let dir = dir_app(app)?;
    let reserva = processos.reservar(titulo)?;
    comecar(app, titulo, task_id, origem);
    let resultado = rodar(&dir, &|pid| reserva.definir_pid(pid), &|| reserva.cancelado(), &mut |linha| {
        app.state::<Diario>().linha(&linha);
        // Se a janela fechou, não há quem ouvir: ignora o erro.
        let _ = app.emit(EVENTO_PROGRESSO, Progresso { linha });
    });
    terminar(app, task_id, origem, &resultado);
    // Parar foi você: não há o que avisar.
    if !reserva.cancelado() {
        avisar_fora(app, &dir, projeto, task_id, &resultado);
    }
    resultado
    // `reserva` sai de escopo aqui: a vaga é liberada (Drop).
}

/// Avisa o canal e o celular (avisos.rs) de que a task espera você. Só a situação:
/// o texto do erro pode ter um pedaço do código.
fn avisar_fora(app: &AppHandle, dir: &Path, projeto: &Path, task_id: &str, resultado: &Resultado<VisaoTask>) {
    let (tipo, texto) = match resultado {
        Err(_) => (TipoDeAviso::Falhou, "O agente não terminou. Veja o motivo no Crivo.".to_string()),
        Ok(v) if v.task.perguntas_abertas() > 0 => (TipoDeAviso::Pergunta, "Um agente tem uma pergunta para você.".to_string()),
        Ok(v) if v.task.proposta.is_some() => (TipoDeAviso::Terminou, "Há uma proposta esperando você.".to_string()),
        Ok(v) if v.gate.passou => (TipoDeAviso::Terminou, format!("Terminou, e o gate de {} passou.", v.task.etapa.nome())),
        Ok(v) => (TipoDeAviso::Terminou, format!("Terminou, e o gate de {} ainda não passou.", v.task.etapa.nome())),
    };
    let titulo = match resultado {
        Ok(v) => v.task.titulo.clone(),
        Err(_) => armazem::ler_task(projeto, task_id).map(|t| t.titulo).unwrap_or_else(|_| task_id.to_string()),
    };
    let aviso = Aviso { projeto: workspace::nome(projeto), pasta: projeto.display().to_string(), task_id: task_id.to_string(), titulo, texto, ..Default::default() };
    let na_frente = app.get_webview_window("main").is_some_and(|j| j.is_focused().unwrap_or(false));
    avisos::avisar(dir, tipo, aviso, na_frente);
}

/// Igual a `executar_bloqueando`, para o comando de teste do projeto.
pub fn verificar_bloqueando(app: &AppHandle, projeto: &Path, task_id: &str, origem: &str) -> Resultado<VisaoTask> {
    let processos = app.state::<ProcessoAtual>();
    let reserva = processos.reservar("verificação")?;
    comecar(app, "Verificação", task_id, origem);
    let resultado = fluxo::rodar_verificacao(projeto, task_id, |pid| reserva.definir_pid(pid), || reserva.cancelado());
    terminar(app, task_id, origem, &resultado);
    resultado
}

/// Roda de novo os scripts do último QA (sem IA): todos, ou só o de um critério.
#[tauri::command(rename_all = "snake_case")]
pub async fn rodar_scripts_qa(app: AppHandle, pasta: String, task_id: String, criterio_id: Option<String>) -> Resultado<VisaoTask> {
    let projeto = armazem::validar_projeto(&pasta)?;
    tauri::async_runtime::spawn_blocking(move || scripts_bloqueando(&app, &projeto, &task_id, &criterio_id.unwrap_or_default(), "pc"))
        .await
        .map_err(|e| regra!("Os scripts do QA falharam: {e}"))?
}

/// Igual a `executar_bloqueando`, para os scripts do QA.
pub fn scripts_bloqueando(app: &AppHandle, projeto: &Path, task_id: &str, criterio_id: &str, origem: &str) -> Resultado<VisaoTask> {
    let processos = app.state::<ProcessoAtual>();
    let reserva = processos.reservar("scripts do QA")?;
    comecar(app, "Scripts do QA", task_id, origem);
    let resultado = fluxo::rodar_scripts_qa(projeto, task_id, criterio_id, |pid| reserva.definir_pid(pid), || reserva.cancelado(), |linha| {
        app.state::<Diario>().linha(&linha);
        let _ = app.emit(EVENTO_PROGRESSO, Progresso { linha });
    });
    terminar(app, task_id, origem, &resultado);
    resultado
}

/// Desfaz (ou refaz) a última execução do Desenvolvedor.
#[tauri::command(rename_all = "snake_case")]
pub async fn voltar_atras(app: AppHandle, pasta: String, task_id: String, refazer: bool) -> Resultado<VisaoTask> {
    let projeto = armazem::validar_projeto(&pasta)?;
    tauri::async_runtime::spawn_blocking(move || desfazer_bloqueando(&app, &projeto, &task_id, refazer))
        .await
        .map_err(|e| regra!("Não consegui desfazer: {e}"))?
}

/// Ocupa a vaga dos agentes: ninguém mexe no código enquanto ele volta.
pub fn desfazer_bloqueando(app: &AppHandle, projeto: &Path, task_id: &str, refazer: bool) -> Resultado<VisaoTask> {
    let processos = app.state::<ProcessoAtual>();
    let _reserva = processos.reservar("desfazer")?;
    fluxo::desfazer_execucao(projeto, task_id, refazer)
}

/// Reinicia a task a partir de uma etapa (desde Especificar, a task inteira).
#[tauri::command(rename_all = "snake_case")]
pub async fn reiniciar(app: AppHandle, pasta: String, task_id: String, etapa: Etapa, com_codigo: bool, spec_do_zero: bool) -> Resultado<VisaoTask> {
    let projeto = armazem::validar_projeto(&pasta)?;
    tauri::async_runtime::spawn_blocking(move || reiniciar_bloqueando(&app, &projeto, &task_id, etapa, com_codigo, spec_do_zero))
        .await
        .map_err(|e| regra!("Não consegui reiniciar: {e}"))?
}

/// Ocupa a vaga dos agentes, como `desfazer_bloqueando`.
pub fn reiniciar_bloqueando(app: &AppHandle, projeto: &Path, task_id: &str, etapa: Etapa, com_codigo: bool, spec_do_zero: bool) -> Resultado<VisaoTask> {
    let processos = app.state::<ProcessoAtual>();
    let _reserva = processos.reservar("reiniciar")?;
    fluxo::reiniciar(projeto, task_id, etapa, com_codigo, spec_do_zero)
}

/// Desfaz o último reinício, com o código que ele tirou.
#[tauri::command(rename_all = "snake_case")]
pub async fn desfazer_reinicio(app: AppHandle, pasta: String, task_id: String) -> Resultado<VisaoTask> {
    let projeto = armazem::validar_projeto(&pasta)?;
    tauri::async_runtime::spawn_blocking(move || desfazer_reinicio_bloqueando(&app, &projeto, &task_id))
        .await
        .map_err(|e| regra!("Não consegui desfazer: {e}"))?
}

pub fn desfazer_reinicio_bloqueando(app: &AppHandle, projeto: &Path, task_id: &str) -> Resultado<VisaoTask> {
    let processos = app.state::<ProcessoAtual>();
    let _reserva = processos.reservar("desfazer")?;
    fluxo::desfazer_reinicio(projeto, task_id)
}

/// Roda (ou simula) um script que você pediu no fim da task.
#[tauri::command(rename_all = "snake_case")]
pub async fn rodar_script(app: AppHandle, pasta: String, task_id: String, nome: String, valores: BTreeMap<String, String>, simular: bool) -> Resultado<VisaoTask> {
    let projeto = armazem::validar_projeto(&pasta)?;
    tauri::async_runtime::spawn_blocking(move || script_bloqueando(&app, &projeto, &task_id, &nome, &valores, simular, "pc"))
        .await
        .map_err(|e| regra!("O script falhou: {e}"))?
}

/// Igual a `executar_bloqueando`, para um script da task.
pub fn script_bloqueando(app: &AppHandle, projeto: &Path, task_id: &str, nome: &str, valores: &BTreeMap<String, String>, simular: bool, origem: &str) -> Resultado<VisaoTask> {
    let processos = app.state::<ProcessoAtual>();
    let reserva = processos.reservar("script da task")?;
    comecar(app, "Script da task", task_id, origem);
    let resultado = fluxo::rodar_script(projeto, task_id, nome, valores, simular, |pid| reserva.definir_pid(pid), || reserva.cancelado(), |linha| {
        app.state::<Diario>().linha(&linha);
        let _ = app.emit(EVENTO_PROGRESSO, Progresso { linha });
    });
    terminar(app, task_id, origem, &resultado);
    resultado
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn apagar_script(pasta: String, task_id: String, nome: String) -> Resultado<VisaoTask> {
    fluxo::apagar_script(&armazem::validar_projeto(&pasta)?, &task_id, &nome)
}

/// Como estão os repositórios da pasta aberta em relação à principal do remoto.
#[tauri::command(async, rename_all = "snake_case")]
pub fn situacao_das_principais(pasta: String, buscar: bool) -> Resultado<Vec<SituacaoDoRepositorio>> {
    Ok(sincronizar::situacao(&armazem::validar_projeto(&pasta)?, buscar))
}

/// Traz a branch principal do remoto para os repositórios pedidos (vazio: todos).
#[tauri::command(rename_all = "snake_case")]
pub async fn atualizar_com_a_principal(app: AppHandle, pasta: String, repositorios: Vec<String>) -> Resultado<Vec<ProjetoAtualizado>> {
    let projeto = armazem::validar_projeto(&pasta)?;
    tauri::async_runtime::spawn_blocking(move || sincronizar_bloqueando(&app, &projeto, &repositorios, "pc"))
        .await
        .map_err(|e| regra!("A atualização falhou: {e}"))?
}

/// Ocupa a mesma vaga dos agentes: o código não muda embaixo de quem está trabalhando nele.
pub fn sincronizar_bloqueando(app: &AppHandle, projeto: &Path, repositorios: &[String], origem: &str) -> Resultado<Vec<ProjetoAtualizado>> {
    let processos = app.state::<ProcessoAtual>();
    let reserva = processos.reservar("atualização com a branch principal")?;
    comecar(app, "Atualização com a branch principal", "", origem);
    let resultado = sincronizar::atualizar(projeto, repositorios, |pid| reserva.definir_pid(pid), || reserva.cancelado(), |linha| {
        app.state::<Diario>().linha(&linha);
        let _ = app.emit(EVENTO_PROGRESSO, Progresso { linha });
    });
    terminar(app, "", origem, &resultado);
    resultado
}

fn comecar(app: &AppHandle, titulo: &str, task_id: &str, origem: &str) {
    app.state::<Diario>().comecar(titulo, task_id);
    if origem == "celular" {
        let _ = app.emit(remoto::EVENTO_REMOTO, serde_json::json!({ "tipo": "inicio", "titulo": titulo, "task_id": task_id }));
    }
}

fn terminar<T>(app: &AppHandle, task_id: &str, origem: &str, resultado: &Resultado<T>) {
    app.state::<Diario>().terminar(resultado.as_ref().err().map(|e| e.to_string()));
    if origem == "celular" {
        let erro = resultado.as_ref().err().map(|e| e.to_string()).unwrap_or_default();
        let _ = app.emit(remoto::EVENTO_REMOTO, serde_json::json!({ "tipo": "fim", "task_id": task_id, "erro": erro }));
    }
}

/// Para a execução em andamento. `true` se havia algo rodando.
#[tauri::command]
pub fn parar_execucao(processos: State<'_, ProcessoAtual>) -> bool {
    processos.parar()
}

// --- Propostas, revisão, memória ------------------------------------------

#[tauri::command(async, rename_all = "snake_case")]
pub fn aplicar_proposta(pasta: String, task_id: String) -> Resultado<VisaoTask> {
    fluxo::aplicar_proposta(&armazem::validar_projeto(&pasta)?, &task_id)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn descartar_proposta(pasta: String, task_id: String) -> Resultado<VisaoTask> {
    fluxo::descartar_proposta(&armazem::validar_projeto(&pasta)?, &task_id)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn decidir_achado(pasta: String, task_id: String, achado_id: String, decisao: DecisaoAchado, motivo: String, tipo: Option<TipoPendencia>) -> Resultado<VisaoTask> {
    fluxo::decidir_achado(&armazem::validar_projeto(&pasta)?, &task_id, &achado_id, decisao, &motivo, tipo.unwrap_or_default())
}

// --- Ajustes das rejeições, pendências e intervenções ----------------------

#[tauri::command(async, rename_all = "snake_case")]
pub fn orientar(pasta: String, task_id: String, item_id: String, texto: String) -> Resultado<VisaoTask> {
    fluxo::orientar(&armazem::validar_projeto(&pasta)?, &task_id, &item_id, &texto)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn ajustar_criterio(pasta: String, task_id: String, criterio_id: String, ajuste: AjusteCriterio, texto: String, tipo: Option<TipoPendencia>) -> Resultado<VisaoTask> {
    fluxo::ajustar_criterio(&armazem::validar_projeto(&pasta)?, &task_id, &criterio_id, ajuste, &texto, tipo.unwrap_or_default())
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn adiar_checagem(pasta: String, task_id: String, descricao: String, tipo: Option<TipoPendencia>, texto: String) -> Resultado<VisaoTask> {
    fluxo::adiar_checagem(&armazem::validar_projeto(&pasta)?, &task_id, &descricao, tipo.unwrap_or_default(), &texto)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn nova_pendencia(pasta: String, task_id: String, tipo: Option<TipoPendencia>, texto: String) -> Resultado<VisaoTask> {
    fluxo::nova_pendencia(&armazem::validar_projeto(&pasta)?, &task_id, tipo.unwrap_or_default(), &texto)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn resolver_pendencia(pasta: String, task_id: String, pendencia_id: String, resolucao: String) -> Resultado<VisaoTask> {
    fluxo::resolver_pendencia(&armazem::validar_projeto(&pasta)?, &task_id, &pendencia_id, &resolucao)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn marcar_criterio(pasta: String, task_id: String, criterio_id: String, marca: Marca, evidencia: String, ressalva: String, como_rodar: Option<String>) -> Resultado<VisaoTask> {
    fluxo::marcar_criterio(&armazem::validar_projeto(&pasta)?, &task_id, &criterio_id, marca, &fluxo::ProvaDaMarca { evidencia, ressalva, como_rodar })
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn registrar_reject(pasta: String, task_id: String, texto: String, criterio_id: String, esperado: String) -> Resultado<VisaoTask> {
    fluxo::registrar_reject(&armazem::validar_projeto(&pasta)?, &task_id, &texto, &criterio_id, &esperado)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn intervir(pasta: String, task_id: String, texto: String, na_spec: bool) -> Resultado<VisaoTask> {
    fluxo::intervir(&armazem::validar_projeto(&pasta)?, &task_id, &texto, na_spec)
}

/// Suas respostas às perguntas dos agentes sobre o escopo.
#[tauri::command(async, rename_all = "snake_case")]
pub fn responder_perguntas(pasta: String, task_id: String, respostas: Vec<RespostaPergunta>) -> Resultado<VisaoTask> {
    fluxo::responder_perguntas(&armazem::validar_projeto(&pasta)?, &task_id, &respostas)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn desativar_nota(pasta: String, task_id: String, nota_id: String) -> Resultado<VisaoTask> {
    fluxo::desativar_nota(&armazem::validar_projeto(&pasta)?, &task_id, &nota_id)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn gravar_memoria(pasta: String, task_id: String, itens: Vec<ItemMemoria>) -> Resultado<VisaoTask> {
    fluxo::gravar_memoria(&armazem::validar_projeto(&pasta)?, &task_id, &itens)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn tabela_evidencias(pasta: String, task_id: String) -> Resultado<String> {
    fluxo::tabela_evidencias(&armazem::validar_projeto(&pasta)?, &task_id)
}

// --- Constituição, ambiente e dados de teste --------------------------------

#[tauri::command(async, rename_all = "snake_case")]
pub fn ler_constituicao(pasta: String) -> Resultado<fluxo::VisaoConstituicao> {
    Ok(fluxo::ler_constituicao(&armazem::validar_projeto(&pasta)?))
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn salvar_constituicao(pasta: String, texto: String) -> Resultado<fluxo::VisaoConstituicao> {
    fluxo::salvar_constituicao(&armazem::validar_projeto(&pasta)?, &texto)
}

/// `conteudo`: o arquivo em base64, lido pela tela.
#[tauri::command(async, rename_all = "snake_case")]
pub fn decidir_erro_repetido(pasta: String, tipo: String, artigo: String) -> Resultado<fluxo::VisaoConstituicao> {
    fluxo::decidir_erro_repetido(&armazem::validar_projeto(&pasta)?, &tipo, &artigo)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn anexar_na_constituicao(pasta: String, nome: String, conteudo: String) -> Resultado<fluxo::VisaoConstituicao> {
    fluxo::anexar_na_constituicao(&armazem::validar_projeto(&pasta)?, &nome, &conteudo)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn descrever_anexo(pasta: String, nome: String, descricao: String) -> Resultado<fluxo::VisaoConstituicao> {
    fluxo::descrever_anexo(&armazem::validar_projeto(&pasta)?, &nome, &descricao)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn remover_anexo(pasta: String, nome: String) -> Resultado<fluxo::VisaoConstituicao> {
    fluxo::remover_anexo(&armazem::validar_projeto(&pasta)?, &nome)
}

/// `task_id` nulo (do JS: `null`) = o ambiente comum do projeto.
#[tauri::command(async, rename_all = "snake_case")]
pub fn ler_ambiente(pasta: String, task_id: Option<String>) -> Resultado<fluxo::VisaoAmbiente> {
    fluxo::ler_ambiente(&armazem::validar_projeto(&pasta)?, task_id.as_deref())
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn salvar_ambiente(pasta: String, task_id: Option<String>, texto: String) -> Resultado<fluxo::VisaoAmbiente> {
    fluxo::salvar_ambiente(&armazem::validar_projeto(&pasta)?, task_id.as_deref(), &texto)
}

/// Abre a pasta de dados de teste no Explorer (criando-a, se faltar).
#[tauri::command(async, rename_all = "snake_case")]
pub fn abrir_pasta_dados(app: AppHandle, pasta: String, task_id: Option<String>) -> Resultado<()> {
    let dir = fluxo::pasta_dados(&armazem::validar_projeto(&pasta)?, task_id.as_deref())?;
    app.opener().open_path(dir.display().to_string(), None::<&str>).map_err(|e| Erro::Tauri(e.to_string()))
}

// --- Biblioteca de conceitos e prompt de cada agente -------------------

#[tauri::command(async, rename_all = "snake_case")]
pub fn listar_biblioteca(app: AppHandle) -> Resultado<fluxo::VisaoBiblioteca> {
    Ok(fluxo::listar_biblioteca(&dir_app(&app)?))
}

/// `conceito.id` vazio = conceito novo (o id sai do título).
#[tauri::command(async, rename_all = "snake_case")]
pub fn salvar_conceito(app: AppHandle, conceito: Conceito) -> Resultado<fluxo::VisaoBiblioteca> {
    fluxo::salvar_conceito(&dir_app(&app)?, conceito)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn apagar_conceito(app: AppHandle, id: String) -> Resultado<fluxo::VisaoBiblioteca> {
    fluxo::apagar_conceito(&dir_app(&app)?, &id)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn adicionar_exemplo(app: AppHandle, id: String) -> Resultado<fluxo::VisaoBiblioteca> {
    fluxo::adicionar_exemplo(&dir_app(&app)?, &id)
}

/// Sem `pasta`, só enche a biblioteca; com ela, também dá os conceitos à equipe.
#[tauri::command(async, rename_all = "snake_case")]
pub fn adicionar_pacote(app: AppHandle, pasta: Option<String>) -> Resultado<fluxo::VisaoBiblioteca> {
    let projeto = pasta.map(|p| armazem::validar_projeto(&p)).transpose()?;
    fluxo::adicionar_pacote(&dir_app(&app)?, projeto.as_deref())
}

/// O prompt de sistema que o agente vai receber, com o tamanho de cada parte.
#[tauri::command(async, rename_all = "snake_case")]
pub fn previa_prompt(app: AppHandle, pasta: String, papel: Papel) -> Resultado<fluxo::PromptMontado> {
    Ok(fluxo::previa_prompt(&armazem::validar_projeto(&pasta)?, &dir_app(&app)?, papel))
}

// --- Análises do projeto (harness, regras de negócio) ----------------------

#[tauri::command(async, rename_all = "snake_case")]
pub fn ler_analises(pasta: String) -> Resultado<crate::analises::VisaoAnalises> {
    Ok(crate::analises::ler(&armazem::validar_projeto(&pasta)?))
}

/// Roda o Engenheiro de harness ou o Analista de negócio. Usa a mesma vaga, o
/// mesmo painel de progresso e o mesmo "Parar" das execuções das tasks.
#[tauri::command(rename_all = "snake_case")]
pub async fn executar_analise(app: AppHandle, pasta: String, analise: crate::analises::Analise, instrucao: String) -> Resultado<crate::analises::VisaoAnalises> {
    let projeto = armazem::validar_projeto(&pasta)?;
    tauri::async_runtime::spawn_blocking(move || analise_bloqueando(&app, &projeto, analise, &instrucao, "pc"))
        .await
        .map_err(|e| regra!("A análise falhou: {e}"))?
}

/// O trabalho de `executar_analise`, sem o async (o acesso remoto chama numa thread).
pub fn analise_bloqueando(app: &AppHandle, projeto: &Path, analise: crate::analises::Analise, instrucao: &str, origem: &str) -> Resultado<crate::analises::VisaoAnalises> {
    let titulo = crate::equipe::perfil(analise.papel()).nome.to_string();
    let processos = app.state::<ProcessoAtual>();
    let reserva = processos.reservar(&titulo)?;
    comecar(app, &titulo, "", origem);
    let (emissor, dir) = (app.clone(), dir_app(app)?);
    let resultado = crate::analises::executar(projeto, &dir, analise, instrucao, |pid| reserva.definir_pid(pid), || reserva.cancelado(), move |linha| {
        emissor.state::<Diario>().linha(&linha);
        let _ = emissor.emit(EVENTO_PROGRESSO, Progresso { linha });
    });
    terminar(app, "", origem, &resultado);
    resultado
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn aplicar_harness(pasta: String, partes: crate::analises::PartesHarness) -> Resultado<Vec<String>> {
    crate::analises::aplicar_harness(&armazem::validar_projeto(&pasta)?, &partes)
}

/// Abre o relatório de regras de negócio no navegador padrão.
#[tauri::command(async, rename_all = "snake_case")]
pub fn abrir_relatorio(app: AppHandle, pasta: String) -> Resultado<()> {
    let alvo = crate::analises::arquivo_regras_html(&armazem::validar_projeto(&pasta)?);
    if !alvo.exists() {
        return Err(regra!("Gere o relatório de regras de negócio primeiro."));
    }
    app.opener().open_path(alvo.display().to_string(), None::<&str>).map_err(|e| Erro::Tauri(e.to_string()))
}

// --- Integrações (Jira, GitHub) e a Entrada ---------------------------------

#[tauri::command(async, rename_all = "snake_case")]
pub fn ler_integracoes(app: AppHandle) -> Resultado<crate::integracoes::VisaoIntegracoes> {
    Ok(crate::integracoes::visao(&dir_app(&app)?))
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn salvar_integracoes(app: AppHandle, config: crate::integracoes::ConfigIntegracoes) -> Resultado<crate::integracoes::VisaoIntegracoes> {
    let dir = dir_app(&app)?;
    crate::integracoes::gravar_config(&dir, &config)?;
    app.state::<crate::entrada::Entrada>().atualizar_agora();
    Ok(crate::integracoes::visao(&dir))
}

/// O token vai direto para o Gerenciador de Credenciais do Windows.
#[tauri::command(async, rename_all = "snake_case")]
pub fn guardar_token_jira(app: AppHandle, token: String) -> Resultado<crate::integracoes::VisaoIntegracoes> {
    let dir = dir_app(&app)?;
    crate::integracoes::guardar_token(&crate::integracoes::ler_config(&dir).jira_url, &token)?;
    app.state::<crate::entrada::Entrada>().atualizar_agora();
    Ok(crate::integracoes::visao(&dir))
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn esquecer_token_jira(app: AppHandle) -> Resultado<crate::integracoes::VisaoIntegracoes> {
    let dir = dir_app(&app)?;
    crate::integracoes::esquecer_token(&crate::integracoes::ler_config(&dir).jira_url);
    Ok(crate::integracoes::visao(&dir))
}

/// O que a Entrada tem agora (a tela recebe as próximas pelo evento "entrada").
#[tauri::command(async, rename_all = "snake_case")]
pub fn ler_entrada(app: AppHandle) -> crate::entrada::VisaoEntrada {
    app.state::<crate::entrada::Entrada>().ler()
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn atualizar_entrada(app: AppHandle) {
    app.state::<crate::entrada::Entrada>().atualizar_agora();
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn criar_task_de_item(app: AppHandle, pasta: String, item: crate::integracoes::ItemExterno) -> Resultado<VisaoTask> {
    let v = fluxo::criar_task_de_item(&armazem::validar_projeto(&pasta)?, &item)?;
    app.state::<crate::entrada::Entrada>().atualizar_agora();
    Ok(v)
}

// --- Ferramentas de IA -------------------------------------------------------

/// As ferramentas (Claude Code, Copilot CLI, Copilot no VS Code), os modelos
/// sugeridos de cada uma e se estão instaladas nesta máquina.
#[tauri::command(async, rename_all = "snake_case")]
pub fn listar_ferramentas(pasta: String) -> Resultado<Vec<crate::ferramentas::InfoFerramenta>> {
    let config = crate::workspace::config_em_vigor(&armazem::validar_projeto(&pasta)?);
    Ok(crate::ferramentas::catalogo(&config.executavel_claude, &config.executavel_copilot))
}

// --- Aparência -------------------------------------------------------------

#[tauri::command(async, rename_all = "snake_case")]
pub fn ler_aparencia(app: AppHandle) -> Resultado<Aparencia> {
    Ok(aparencia::ler(&dir_app(&app)?))
}

/// Grava a escolha e aplica na janela (tema da barra de título e efeito).
/// As cores, o front troca sozinho (atributos do `<html>`).
#[tauri::command(async, rename_all = "snake_case")]
pub fn definir_aparencia(app: AppHandle, aparencia: Aparencia) -> Resultado<Aparencia> {
    aparencia::gravar(&dir_app(&app)?, &aparencia)?;
    crate::i18n::definir(aparencia.idioma);
    if let Some(janela) = app.get_webview_window("main") {
        aparencia::aplicar(&janela, &aparencia)?;
    }
    // O widget (outra janela) troca de tema junto.
    let _ = app.emit(EVENTO_APARENCIA, &aparencia);
    Ok(aparencia)
}

// --- Controlar o Crivo de outro PC (outro_pc.rs) ----------------------------

/// O outro PC conectado, se houver (a tela pergunta ao abrir).
#[tauri::command(async)]
pub fn outro_pc_situacao(outro: State<'_, crate::outro_pc::OutroPc>) -> Option<crate::outro_pc::SituacaoOutroPc> {
    outro.atual().map(|c| crate::outro_pc::SituacaoOutroPc { endereco: c.endereco, versao: String::new() })
}

/// Conecta (o endereço pode ser o link do QR code). As janelas recarregam.
#[tauri::command(async)]
pub fn outro_pc_conectar(app: AppHandle, outro: State<'_, crate::outro_pc::OutroPc>, endereco: String, codigo: String) -> Resultado<crate::outro_pc::SituacaoOutroPc> {
    let situacao = outro.conectar(&dir_app(&app)?, crate::outro_pc::ler_convite(&endereco, &codigo))?;
    let _ = app.emit(EVENTO_OUTRO_PC, &situacao);
    Ok(situacao)
}

#[tauri::command(async)]
pub fn outro_pc_desconectar(app: AppHandle, outro: State<'_, crate::outro_pc::OutroPc>) -> Resultado<()> {
    outro.desconectar(&dir_app(&app)?);
    let _ = app.emit(EVENTO_OUTRO_PC, serde_json::Value::Null);
    Ok(())
}

/// Um comando no outro PC (o front decide o que vai para lá: api.ts).
#[tauri::command(async)]
pub fn outro_pc_chamar(outro: State<'_, crate::outro_pc::OutroPc>, comando: String, args: serde_json::Value) -> Resultado<serde_json::Value> {
    outro.chamar(&comando, &args)
}

/// O andamento da execução que roda no outro PC.
#[tauri::command(async)]
pub fn outro_pc_progresso(outro: State<'_, crate::outro_pc::OutroPc>, desde: usize) -> Resultado<serde_json::Value> {
    outro.progresso(desde)
}

/// Evento para todas as janelas quando este Crivo conecta ou desconecta de outro PC.
pub const EVENTO_OUTRO_PC: &str = "outro-pc";

/// Evento para a outra janela (o widget) quando a aparência muda.
pub const EVENTO_APARENCIA: &str = "aparencia";

// --- O widget do desktop (widget.rs) e o resumo que ele mostra (painel.rs) -----

#[tauri::command(async)]
pub fn widget_situacao(app: AppHandle) -> Resultado<crate::widget::EstadoWidget> {
    crate::widget::situacao(&app)
}

/// Abre ou fecha o widget. Devolve se ficou aberto.
#[tauri::command(async)]
pub fn widget_alternar(app: AppHandle) -> Resultado<bool> {
    crate::widget::alternar(&app)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn widget_fixar(app: AppHandle, sempre_na_frente: bool) -> Resultado<()> {
    crate::widget::fixar(&app, sempre_na_frente)
}

/// O projeto e a task abertos na janela principal.
#[tauri::command]
pub fn contexto_atual(contexto: State<'_, crate::widget::Contexto>) -> crate::widget::ContextoAtual {
    contexto.ler()
}

/// A janela principal avisa o que está aberto; o widget recebe o evento "contexto".
#[tauri::command(rename_all = "snake_case")]
pub fn definir_contexto(app: AppHandle, contexto: State<'_, crate::widget::Contexto>, pasta: Option<String>, task_id: Option<String>) {
    let novo = crate::widget::ContextoAtual { pasta, task_id };
    contexto.definir(novo.clone());
    let _ = app.emit(crate::widget::EVENTO_CONTEXTO, &novo);
}

/// O resumo do projeto para o widget (e os do Android), com o que está rodando agora.
#[tauri::command(async)]
pub fn painel_do_projeto(app: AppHandle, pasta: String) -> Resultado<crate::painel::ResumoPainel> {
    let mut resumo = crate::painel::resumo_dividido(&armazem::validar_projeto(&pasta)?)?;
    app.state::<Diario>().no_painel(&mut resumo);
    Ok(resumo)
}

/// Avança a task pelo widget. A janela principal recarrega (mesmo aviso do celular).
#[tauri::command(async, rename_all = "snake_case")]
pub fn widget_avancar(app: AppHandle, pasta: String, task_id: String, justificativa: String) -> Resultado<VisaoTask> {
    let visao = fluxo::avancar(&armazem::validar_projeto(&pasta)?, &task_id, &justificativa)?;
    let _ = app.emit(remoto::EVENTO_REMOTO, serde_json::json!({ "tipo": "mudou", "task_id": task_id }));
    Ok(visao)
}

/// "Abrir no Crivo": traz a janela principal para a frente, já na task.
#[tauri::command(rename_all = "snake_case")]
pub fn widget_abrir_task(app: AppHandle, pasta: String, task_id: String) -> Resultado<()> {
    crate::aviso_do_sistema::trazer_para_a_frente(&app);
    let _ = app.emit("widget-abrir", serde_json::json!({ "pasta": pasta, "task_id": task_id }));
    Ok(())
}

/// O aviso do Windows de que um agente terminou, falhou ou perguntou algo.
#[tauri::command(async)]
pub fn avisar_no_sistema(app: AppHandle, titulo: String, texto: String) -> Resultado<()> {
    crate::aviso_do_sistema::avisar(&app, &titulo, &texto)
}

// --- Janela (a barra de título é da tela) ----------------------------------
//
// A janela não tem a moldura do Windows (`decorations(false)` em main.rs), então
// os botões de minimizar, maximizar e fechar são da tela e chamam estes comandos.
// O Tauri injeta a janela que chamou (`WebviewWindow`) como argumento.
// Arrastar e o duplo clique para maximizar vêm do atributo `data-tauri-drag-region`.

#[tauri::command]
pub fn janela_minimizar(janela: WebviewWindow) -> Resultado<()> {
    Ok(janela.minimize()?)
}

/// Maximiza ou restaura. Devolve se ficou maximizada (para trocar o ícone).
#[tauri::command]
pub fn janela_alternar_maximizar(janela: WebviewWindow) -> Resultado<bool> {
    if janela.is_maximized()? {
        janela.unmaximize()?;
    } else {
        janela.maximize()?;
    }
    Ok(janela.is_maximized()?)
}

#[tauri::command]
pub fn janela_maximizada(janela: WebviewWindow) -> Resultado<bool> {
    Ok(janela.is_maximized()?)
}

/// Fecha a janela. O `on_window_event` de main.rs para o que estiver rodando.
#[tauri::command]
pub fn janela_fechar(janela: WebviewWindow) -> Resultado<()> {
    Ok(janela.close()?)
}

// --- Acesso pelo celular (remoto.rs) ---------------------------------------

#[tauri::command(async, rename_all = "snake_case")]
pub fn remoto_situacao(app: AppHandle) -> SituacaoRemoto {
    app.state::<Remoto>().situacao()
}

/// Liga o servidor do celular (ou gera um código novo, se já estava ligado).
#[tauri::command(async, rename_all = "snake_case")]
pub fn remoto_ligar(app: AppHandle) -> Resultado<SituacaoRemoto> {
    app.state::<Remoto>().ligar(&app)
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn remoto_desligar(app: AppHandle) -> SituacaoRemoto {
    let remoto = app.state::<Remoto>();
    remoto.desligar();
    remoto.situacao()
}

/// Os celulares com "Manter conectado" (aparelhos.rs).
#[tauri::command(async, rename_all = "snake_case")]
pub fn aparelhos_listar(app: AppHandle) -> Resultado<Vec<crate::aparelhos::AparelhoNaTela>> {
    Ok(crate::aparelhos::listar(&app.path().app_config_dir()?))
}

/// Desconecta um celular: o token dele deixa de valer na hora.
#[tauri::command(async, rename_all = "snake_case")]
pub fn aparelhos_esquecer(app: AppHandle, id: String) -> Resultado<Vec<crate::aparelhos::AparelhoNaTela>> {
    let dir = app.path().app_config_dir()?;
    crate::aparelhos::esquecer(&dir, &id)?;
    Ok(crate::aparelhos::listar(&dir))
}

// --- Atualização do app (atualizacao.rs) -------------------------------------

/// A versão deste app, para mostrar na tela.
#[tauri::command(async)]
pub fn versao_app() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// O primeiro nome de quem usa o PC, para a saudação do Início (`None` se não der para saber).
#[tauri::command(async)]
pub fn nome_usuario() -> Option<String> {
    crate::usuario::nome()
}

/// Há uma release mais nova que este app?
#[tauri::command(async, rename_all = "snake_case")]
pub fn verificar_atualizacao() -> Resultado<Option<crate::atualizacao::NovaVersao>> {
    Ok(crate::atualizacao::comparar(&crate::atualizacao::ultima()?, env!("CARGO_PKG_VERSION"), cfg!(windows)))
}

/// Abre no navegador a página da última release (novidades e arquivos).
#[tauri::command(async, rename_all = "snake_case")]
pub fn abrir_pagina_da_versao(app: AppHandle) -> Resultado<()> {
    app.opener().open_url(crate::atualizacao::PAGINA, None::<&str>).map_err(|e| Erro::Tauri(e.to_string()))
}

/// Baixa e abre o instalador da release nova, e fecha o app para ele poder
/// trocar os arquivos. Só no Windows.
#[tauri::command(async, rename_all = "snake_case")]
pub fn instalar_atualizacao(app: AppHandle) -> Resultado<()> {
    use crate::atualizacao;
    if !cfg!(windows) {
        return Err(regra!("A instalação automática só existe no Windows. Baixe pela página da release."));
    }
    // Segura a vaga até o app fechar: nada começa a rodar durante o download.
    let processo = app.state::<ProcessoAtual>();
    let _vaga = processo.reservar("Atualizando o Crivo")?;
    let pasta = std::env::temp_dir().join("crivo-atualizacao");
    let instalador = atualizacao::baixar(&atualizacao::ultima()?, env!("CARGO_PKG_VERSION"), &pasta, atualizacao::buscar)?;
    std::process::Command::new(&instalador).spawn()?;
    app.state::<Remoto>().desligar();
    app.exit(0);
    Ok(())
}
