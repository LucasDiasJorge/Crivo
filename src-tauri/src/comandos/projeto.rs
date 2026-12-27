//! Os comandos do projeto (ou do workspace) aberto e do que ele tem: equipe, Constituição,
//! ambiente, análises, diff, biblioteca de conceitos e cópia de segurança.

use std::path::Path;

use tauri::Manager;
use tauri_plugin_dialog::DialogExt;

use super::comando::{comando, demora, do_projeto, Comando, Pedido};
use super::execucao::Trabalho;
use crate::analises::{self, Analise};
use crate::entrada::Entrada;
use crate::erro::Resultado;
use crate::projeto::{self, ResumoProjeto};
use crate::{armazem, biblioteca, copia_da_memoria, copilot, diff, equipe, ferramentas, fluxo, multiprojeto, regra, sincronizar, workspace};

const WORKSPACES: &str = "Workspaces se criam e se mudam no próprio PC. Daqui dá para abrir e trabalhar neles.";
pub(super) const SEGREDOS: &str = "Por segurança, o ambiente de teste e o token do Jira só se mexem no próprio PC (a conexão na rede local é HTTP, sem criptografia).";
const ABRE_LA: &str = "Isso abre no PC de lá: faça no próprio PC.";
const COPIAS: &str = "A cópia de segurança se faz e se restaura no próprio PC.";

pub fn comandos() -> Vec<Comando> {
    let mut todos = projetos();
    todos.extend(workspaces());
    todos.extend(regras_e_equipe());
    todos.extend(conceitos());
    todos.extend(codigo_e_analises());
    todos.extend(copias());
    todos
}

fn projetos() -> Vec<Comando> {
    vec![
        // O diálogo espera o clique; aqui não é a thread da janela, então pode.
        comando("escolher_pasta", |p| Ok(p.app.dialog().file().set_title("Abrir projeto").blocking_pick_folder().and_then(|c| c.as_path().map(|c| c.display().to_string())))).desta_maquina(),
        comando("projetos_recentes", |p| Ok(armazem::ler_recentes(&p.dir))),
        // Os projetos, workspaces e tasks que o app conhece (o Ctrl+K procura aqui).
        comando("indice_da_busca", |p| Ok(projeto::indice(&p.dir))),
        do_projeto("abrir_projeto", abrir),
        do_projeto("preparar_projeto", |p, projeto| {
            projeto::preparar(projeto, p.arg("criar_claude_md")?)?;
            Ok(projeto::resumo(projeto))
        }),
        do_projeto("salvar_config", |p, projeto| {
            let salva = fluxo::salvar_config(projeto, p.arg("config")?)?;
            // As fontes (Jira/GitHub) podem ter mudado: a Entrada busca de novo.
            p.app.state::<Entrada>().atualizar_agora();
            Ok(salva)
        }),
        do_projeto("listar_ferramentas", |_, projeto| {
            let config = workspace::config_em_vigor(projeto);
            Ok(ferramentas::catalogo(&config.executavel_claude, &config.executavel_copilot))
        }),
        do_projeto("abrir_no_vscode", |_, projeto| copilot::abrir_pasta_no_vscode(projeto)).so_no_pc(ABRE_LA),
        // Só caminhos de dentro do projeto: a tela não abre um arquivo qualquer do disco.
        do_projeto("abrir_arquivo", |p, projeto| {
            let relativo: &str = p.arg("relativo")?;
            if relativo.contains("..") || Path::new(relativo).is_absolute() {
                return Err(regra!("Caminho fora do projeto: {relativo}"));
            }
            let alvo = projeto.join(relativo);
            if !alvo.exists() {
                return Err(regra!("{relativo} não existe."));
            }
            p.abrir(&alvo)
        })
        .so_no_pc(ABRE_LA),
    ]
}

/// Aberto na janela, o projeto passa a ser o que o app acompanha; pela rede, só se lê.
fn abrir(p: &Pedido, projeto: &Path) -> Resultado<ResumoProjeto> {
    let mut resumo = projeto::abrir(projeto);
    if p.da_rede() {
        return Ok(resumo);
    }
    // Os workspaces têm a lista deles (e ela não esquece os antigos).
    if !workspace::eh_workspace(projeto) {
        armazem::lembrar_recente(&p.dir, p.arg("pasta")?)?;
    }
    resumo.tasks_de_outros = multiprojeto::tasks_relacionadas(&p.dir, projeto);
    p.app.state::<Entrada>().acompanhar(projeto.to_path_buf());
    // A cópia de segurança do dia, sem segurar a tela. Se falhar, a Visão mostra que a
    // última é antiga.
    let (dir, projeto) = (p.dir.clone(), projeto.to_path_buf());
    std::thread::spawn(move || copia_da_memoria::copiar_se_for_a_hora(&dir, &projeto));
    Ok(resumo)
}

/// Criar e mudar workspaces dá acesso a pastas novas: só no próprio PC.
fn workspaces() -> Vec<Comando> {
    vec![
        comando("listar_workspaces", |_| Ok(workspace::listar())),
        comando("criar_workspace", |p| Ok(workspace::criar(p.arg("nome")?, &p.arg::<Vec<_>>("projetos")?)?.display().to_string())).so_no_pc(WORKSPACES),
        do_projeto("salvar_workspace", |p, pasta| workspace::salvar(pasta, p.arg("nome")?, &p.arg::<Vec<_>>("projetos")?)).so_no_pc(WORKSPACES),
        do_projeto("apagar_workspace", |_, pasta| workspace::apagar(pasta)).so_no_pc(WORKSPACES),
        // Nada é criado: a tela mostra o que veio e você confirma.
        comando("importar_workspace", |p| {
            let escolha = p.app.dialog().file().set_title("Importar workspace do VS Code").add_filter("VS Code", &["code-workspace"]).blocking_pick_file();
            escolha.and_then(|a| a.as_path().map(workspace::importar_vscode)).transpose()
        })
        .so_no_pc(WORKSPACES),
    ]
}

fn regras_e_equipe() -> Vec<Comando> {
    vec![
        do_projeto("ler_constituicao", |_, projeto| Ok(fluxo::ler_constituicao(projeto))),
        do_projeto("salvar_constituicao", |p, projeto| fluxo::salvar_constituicao(projeto, p.arg("texto")?)),
        do_projeto("decidir_erro_repetido", |p, projeto| fluxo::decidir_erro_repetido(projeto, p.arg("tipo")?, p.arg("artigo")?)),
        do_projeto("anexar_na_constituicao", |p, projeto| fluxo::anexar_na_constituicao(projeto, p.arg("nome")?, p.arg("conteudo")?)),
        do_projeto("descrever_anexo", |p, projeto| fluxo::descrever_anexo(projeto, p.arg("nome")?, p.arg("descricao")?)),
        do_projeto("remover_anexo", |p, projeto| fluxo::remover_anexo(projeto, p.arg("nome")?)),
        // O ambiente tem segredos: nunca pela rede. Sem `task_id`, é o comum do projeto.
        do_projeto("ler_ambiente", |p, projeto| fluxo::ler_ambiente(projeto, p.arg("task_id")?)).so_no_pc(SEGREDOS),
        do_projeto("salvar_ambiente", |p, projeto| fluxo::salvar_ambiente(projeto, p.arg("task_id")?, p.arg("texto")?)).so_no_pc(SEGREDOS),
        do_projeto("abrir_pasta_dados", |p, projeto| p.abrir(&fluxo::pasta_dados(projeto, p.arg("task_id")?)?)).so_no_pc(ABRE_LA),
        do_projeto("listar_equipe", |_, projeto| Ok(fluxo::listar_equipe(projeto))),
        do_projeto("personalizar_skill", |p, projeto| {
            let copia = fluxo::personalizar_skill(projeto, p.arg("papel")?)?;
            if !p.da_rede() {
                p.abrir(&copia)?;
            }
            Ok(copia.display().to_string())
        }),
        do_projeto("restaurar_skill", |p, projeto| fluxo::restaurar_skill(projeto, p.arg("papel")?)),
        do_projeto("previa_prompt", |p, projeto| Ok(fluxo::previa_prompt(projeto, &p.dir, p.arg("papel")?))),
    ]
}

/// A biblioteca de conceitos: toda mudança devolve a lista nova.
fn conceitos() -> Vec<Comando> {
    vec![
        comando("listar_biblioteca", |p| Ok(biblioteca::visao(&p.dir))),
        comando("salvar_conceito", |p| biblioteca::salvar(&p.dir, p.arg("conceito")?).map(|_| biblioteca::visao(&p.dir))),
        comando("apagar_conceito", |p| biblioteca::apagar(&p.dir, p.arg("id")?).map(|_| biblioteca::visao(&p.dir))),
        comando("adicionar_exemplo", |p| biblioteca::adicionar_exemplo(&p.dir, p.arg("id")?).map(|_| biblioteca::visao(&p.dir))),
        // Sem `pasta`, só enche a biblioteca; com ela, também dá os conceitos à equipe.
        comando("adicionar_pacote", |p| {
            let projeto = p.arg::<Option<&str>>("pasta")?.map(|_| p.projeto()).transpose()?;
            biblioteca::adicionar_pacote(&p.dir, projeto.as_deref())
        }),
    ]
}

fn codigo_e_analises() -> Vec<Comando> {
    vec![
        // Sem `task_id`, vale o projeto (ou o workspace) aberto.
        do_projeto("listar_diff", |p, projeto| diff::listar(projeto, p.arg("task_id")?)).so_no_pc(""),
        do_projeto("ler_diff", |p, projeto| diff::ler(projeto, p.arg("task_id")?, p.arg("projeto")?, p.arg("caminho")?)).so_no_pc(""),
        do_projeto("situacao_das_principais", |p, projeto| Ok(sincronizar::situacao(projeto, p.arg("buscar")?))),
        demora("atualizar_com_a_principal", |p| {
            let quais: Vec<String> = p.arg("repositorios")?;
            Trabalho::novo(p, "Atualização com a branch principal", move |o, a| sincronizar::atualizar(&o.projeto, &quais, a))
        }),
        do_projeto("ler_analises", |_, projeto| Ok(analises::ler(projeto))),
        demora("executar_analise", |p| {
            let (analise, instrucao): (Analise, String) = (p.arg("analise")?, p.arg("instrucao")?);
            Trabalho::novo(p, equipe::perfil(analise.papel()).nome, move |o, a| analises::executar(&o.projeto, &o.dir, analise, &instrucao, a))
        }),
        do_projeto("aplicar_harness", |p, projeto| analises::aplicar_harness(projeto, &p.arg("partes")?)),
        do_projeto("abrir_relatorio", |p, projeto| {
            let relatorio = analises::arquivo_regras_html(projeto);
            if !relatorio.exists() {
                return Err(regra!("Gere o relatório de regras de negócio primeiro."));
            }
            p.abrir(&relatorio)
        })
        .so_no_pc(ABRE_LA),
    ]
}

/// A cópia de segurança da `.memoria`.
fn copias() -> Vec<Comando> {
    vec![
        do_projeto("ler_copias", |p, projeto| Ok(copia_da_memoria::visao(&p.dir, projeto))).so_no_pc(COPIAS),
        do_projeto("salvar_copias", |p, projeto| copia_da_memoria::gravar_config(&p.dir, &p.arg("config")?).map(|_| copia_da_memoria::visao(&p.dir, projeto))).so_no_pc(COPIAS),
        do_projeto("copiar_memoria", |p, projeto| copia_da_memoria::copiar(&p.dir, projeto).map(|_| copia_da_memoria::visao(&p.dir, projeto))).so_no_pc(COPIAS),
        // Com nada rodando: um agente gravaria a task por cima.
        do_projeto("restaurar_memoria", |p, projeto| copia_da_memoria::restaurar(&p.dir, projeto, p.arg("arquivo")?).map(|_| copia_da_memoria::visao(&p.dir, projeto)))
            .ocupando("restaurando a memória")
            .so_no_pc(COPIAS),
    ]
}
