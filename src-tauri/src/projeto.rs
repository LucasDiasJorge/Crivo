//! Abrir e preparar um projeto.
//!
//! "Preparar" cria a `.memoria/` (e, se você quiser, um `CLAUDE.md` enxuto). Nada
//! é criado sem você clicar: o app mostra a lista antes. E nada que já existe é
//! sobrescrito.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::armazem::{self, PASTA_MEMORIA};
use crate::erro::Resultado;
use crate::git;
use crate::modelo::{ConfigProjeto, Etapa};
use crate::multiprojeto::normalizar;
use crate::workspace;

const MODELO_CLAUDE_MD: &str = include_str!("../modelos/CLAUDE.md");
const MODELO_DECISOES: &str = include_str!("../modelos/decisoes.md");
const MODELO_README_MEMORIA: &str = include_str!("../modelos/memoria-README.md");
pub const MODELO_CONSTITUICAO: &str = include_str!("../modelos/constituicao.md");

/// Arquivos de instrução que os agentes leem. O app mostra quais existem.
const ARQUIVOS_DE_CONTEXTO: &[(&str, &str)] = &[
    ("CLAUDE.md", "Instruções do projeto para o Claude Code (lido em toda execução)"),
    ("CLAUDE.local.md", "Instruções suas, fora do Git"),
    ("AGENTS.md", "Instruções para agentes (padrão aberto)"),
    (".github/copilot-instructions.md", "Instruções do Copilot"),
    ("README.md", "Visão geral do projeto"),
    (".memoria/constituicao.md", "Constituição: regras de todo agente e arquivos protegidos"),
    (".memoria/decisoes.md", "Decisões do projeto"),
];

/// Num workspace não há código: só os arquivos que valem para todos os projetos.
const ARQUIVOS_DE_CONTEXTO_DO_WORKSPACE: &[(&str, &str)] = &[
    ("CLAUDE.md", "Aprendizados que valem para todos os projetos do workspace"),
    (".memoria/constituicao.md", "Constituição: regras de todo agente e arquivos protegidos, em todos os projetos"),
    (".memoria/decisoes.md", "Decisões que valem para todos os projetos"),
];

/// Um arquivo de contexto e se ele existe.
#[derive(Serialize, Clone, Debug)]
pub struct ArquivoContexto {
    pub caminho: String,
    pub descricao: String,
    pub existe: bool,
    pub linhas: usize,
}

/// Uma task na lista do projeto.
#[derive(Serialize, Clone, Debug)]
pub struct ItemTask {
    pub id: String,
    pub titulo: String,
    pub etapa: Etapa,
    pub criada_em: String,
    pub custo_usd: f64,
    /// Parte das execuções não disse quanto custou (Copilot).
    pub custo_incompleto: bool,
    /// Perguntas dos agentes esperando a sua resposta.
    pub perguntas: usize,
    /// Sem a etapa Planejar.
    pub pequena: bool,
    /// As categorias dela (veja `tags.rs`).
    pub tags: Vec<String>,
}

/// O que a tela do projeto mostra.
#[derive(Serialize, Clone, Debug)]
pub struct ResumoProjeto {
    pub nome: String,
    pub pasta: String,
    /// A `.memoria/` já existe?
    pub preparado: bool,
    pub repositorio_git: bool,
    pub branch: Option<String>,
    pub arquivos_contexto: Vec<ArquivoContexto>,
    pub tasks: Vec<ItemTask>,
    pub config: ConfigProjeto,
    /// O `projeto.json` tem um erro e não foi lido: a `config` acima é a padrão.
    pub config_ilegivel: Option<armazem::ConfigIlegivel>,
    /// Quantas decisões há em `decisoes.md`.
    pub decisoes: usize,
    /// O que "Preparar" criaria (para mostrar antes de criar).
    pub a_criar: Vec<String>,
    /// Tasks de outros projetos que também mexem neste (preenchido por quem
    /// conhece os recentes: comandos::abrir_projeto).
    pub tasks_de_outros: Vec<crate::multiprojeto::TaskDeOutroProjeto>,
    /// Preenchido quando o que está aberto é um workspace (workspace.rs).
    pub workspace: Option<ResumoWorkspace>,
    /// Os workspaces de que este projeto faz parte.
    pub workspaces: Vec<RefWorkspace>,
    /// Arquivos da `.memoria` que já estão no Git (commitados antes do
    /// `.gitignore`). O `.gitignore` não os tira: a tela avisa e mostra o comando.
    pub memoria_no_git: Vec<String>,
}

/// O que a tela mostra a mais num workspace: os projetos dele, com as tasks de cada um.
#[derive(Serialize, Clone, Debug)]
pub struct ResumoWorkspace {
    pub projetos: Vec<ProjetoDoWorkspace>,
    /// O `.code-workspace` gerado para o VS Code.
    pub arquivo_vscode: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct ProjetoDoWorkspace {
    pub pasta: String,
    pub nome: String,
    pub papel: String,
    /// A pasta ainda existe neste PC?
    pub existe: bool,
    pub preparado: bool,
    pub branch: Option<String>,
    pub tasks: Vec<ItemTask>,
}

/// Um workspace de que o projeto faz parte (o link para subir de escopo).
#[derive(Serialize, Clone, Debug)]
pub struct RefWorkspace {
    pub nome: String,
    pub pasta: String,
}

/// Um projeto ou workspace que o app conhece.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ProjetoConhecido {
    pub nome: String,
    pub pasta: String,
    pub workspace: bool,
    /// Os workspaces de que ele faz parte: a busca também o acha por eles.
    pub workspaces: Vec<NoWorkspace>,
}

/// O lugar de um projeto num workspace.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct NoWorkspace {
    pub nome: String,
    /// O papel dele lá ("API do backend"). Pode ser vazio.
    pub papel: String,
}

/// Uma task de qualquer projeto que o app conhece.
#[derive(Serialize, Clone, Debug)]
pub struct TaskConhecida {
    /// De que projeto ela é (a pasta, como em `ProjetoConhecido`).
    pub pasta: String,
    pub id: String,
    pub titulo: String,
    pub etapa: Etapa,
    pub tags: Vec<String>,
}

/// Tudo aonde o Ctrl+K leva (componentes/paleta.ts).
#[derive(Serialize, Clone, Debug)]
pub struct Indice {
    pub projetos: Vec<ProjetoConhecido>,
    pub tasks: Vec<TaskConhecida>,
}

/// Os projetos recentes, os workspaces e os projetos deles (cada pasta uma vez), com as tasks.
pub fn indice(dir_app: &Path) -> Indice {
    #[derive(Deserialize)]
    struct Linha {
        id: String,
        titulo: String,
        etapa: Etapa,
        #[serde(default)]
        tags: Vec<String>,
    }
    let recentes = armazem::ler_recentes(dir_app).into_iter().map(PathBuf::from);
    let workspaces: Vec<PathBuf> = workspace::listar().into_iter().map(|w| PathBuf::from(w.pasta)).collect();
    // Cada projeto de cada workspace, com o lugar dele lá.
    let ligacoes: Vec<(PathBuf, NoWorkspace)> = workspaces
        .iter()
        .filter_map(|w| workspace::ler(w))
        .flat_map(|w| w.projetos.into_iter().map(move |p| (PathBuf::from(p.pasta), NoWorkspace { nome: w.nome.clone(), papel: p.papel })))
        .collect();
    let mut vistas = std::collections::HashSet::new();
    let pastas: Vec<PathBuf> =
        recentes.chain(workspaces.iter().cloned()).chain(ligacoes.iter().map(|(p, _)| p.clone())).filter(|p| p.is_dir() && vistas.insert(normalizar(p))).collect();
    let tasks = pastas
        .iter()
        .flat_map(|p| armazem::listar_so::<Linha>(p).into_iter().map(|l| TaskConhecida { pasta: p.display().to_string(), id: l.id, titulo: l.titulo, etapa: l.etapa, tags: l.tags }))
        .collect();
    let projetos = pastas
        .iter()
        .map(|p| ProjetoConhecido {
            nome: workspace::nome(p),
            pasta: p.display().to_string(),
            workspace: workspaces.contains(p),
            workspaces: ligacoes.iter().filter(|(q, _)| normalizar(q) == normalizar(p)).map(|(_, onde)| onde.clone()).collect(),
        })
        .collect();
    Indice { projetos, tasks }
}

fn itens_das_tasks(pasta: &Path) -> Vec<ItemTask> {
    armazem::listar_tasks(pasta)
        .into_iter()
        .map(|t| ItemTask { custo_usd: t.custo_total(), custo_incompleto: t.custo_incompleto(), perguntas: t.perguntas_abertas(), pequena: t.pequena, tags: t.tags, id: t.id, titulo: t.titulo, etapa: t.etapa, criada_em: t.criada_em })
        .collect()
}

fn resumo_do_workspace(pasta: &Path) -> Option<ResumoWorkspace> {
    let w = workspace::ler(pasta)?;
    let projetos = w
        .projetos
        .into_iter()
        .map(|p| {
            let dir = Path::new(&p.pasta);
            ProjetoDoWorkspace {
                nome: workspace::nome(dir),
                existe: dir.is_dir(),
                preparado: armazem::pasta_memoria(dir).is_dir(),
                branch: git::branch_atual(dir),
                tasks: itens_das_tasks(dir),
                papel: p.papel,
                pasta: p.pasta,
            }
        })
        .collect();
    Some(ResumoWorkspace { projetos, arquivo_vscode: workspace::arquivo_vscode(pasta).display().to_string() })
}

/// Abre o projeto: garante a `.memoria` fora do Git e lê o resumo.
/// Usado pela janela (comandos::abrir_projeto) e pelo celular (remoto.rs).
pub fn abrir(pasta: &Path) -> ResumoProjeto {
    if let Err(e) = armazem::garantir_fora_do_git(&armazem::pasta_memoria(pasta)) {
        eprintln!("Não consegui gravar o .memoria/.gitignore: {e}");
    }
    resumo(pasta)
}

/// Lê tudo o que a tela do projeto precisa.
pub fn resumo(pasta: &Path) -> ResumoProjeto {
    git::sem_repetir(|| montar_resumo(pasta))
}

fn montar_resumo(pasta: &Path) -> ResumoProjeto {
    let preparado = armazem::pasta_memoria(pasta).is_dir();
    let decisoes = armazem::ler_ou_vazio(&armazem::arquivo_decisoes(pasta)).lines().filter(|l| l.starts_with("## ")).count();
    let tasks = itens_das_tasks(pasta);
    let mut config = armazem::ler_config(pasta);
    if !preparado && config.comando_teste.is_empty() {
        config.comando_teste = detectar_comando_teste(pasta);
    }
    ResumoProjeto {
        nome: workspace::nome(pasta),
        workspace: resumo_do_workspace(pasta),
        workspaces: workspace::do_projeto(pasta).iter().map(|w| RefWorkspace { nome: workspace::nome(w), pasta: w.display().to_string() }).collect(),
        pasta: pasta.display().to_string(),
        preparado,
        repositorio_git: git::eh_repositorio(pasta),
        branch: git::branch_atual(pasta),
        arquivos_contexto: arquivos_contexto(pasta),
        tasks,
        config,
        config_ilegivel: armazem::config_ilegivel(pasta),
        decisoes,
        a_criar: a_criar(pasta),
        tasks_de_outros: Vec::new(),
        memoria_no_git: git::arquivos_da_memoria(pasta),
    }
}

/// O que `preparar` criaria nesta pasta (o que já existe fica de fora).
fn a_criar(pasta: &Path) -> Vec<String> {
    let candidatos = [
        format!("{PASTA_MEMORIA}/.gitignore"),
        format!("{PASTA_MEMORIA}/README.md"),
        format!("{PASTA_MEMORIA}/projeto.json"),
        format!("{PASTA_MEMORIA}/decisoes.md"),
        format!("{PASTA_MEMORIA}/constituicao.md"),
        "CLAUDE.md".to_string(),
    ];
    candidatos.into_iter().filter(|c| !pasta.join(c).exists()).collect()
}

/// Cria a `.memoria/` e, se pedido, o `CLAUDE.md`. Devolve o que foi criado.
pub fn preparar(pasta: &Path, criar_claude_md: bool) -> Resultado<Vec<String>> {
    let mut criados = Vec::new();
    let memoria = armazem::pasta_memoria(pasta);
    std::fs::create_dir_all(armazem::pasta_tasks(pasta))?;
    // Primeiro de tudo: a .memoria nasce fora do Git.
    if armazem::garantir_fora_do_git(&memoria)? {
        criados.push(format!("{PASTA_MEMORIA}/.gitignore"));
    }

    let readme = memoria.join("README.md");
    if !readme.exists() {
        armazem::gravar(&readme, MODELO_README_MEMORIA)?;
        criados.push(format!("{PASTA_MEMORIA}/README.md"));
    }
    if !armazem::arquivo_config(pasta).exists() {
        let config = ConfigProjeto {
            comando_teste: detectar_comando_teste(pasta),
            branch_base: detectar_branch_base(pasta),
            ..Default::default()
        };
        armazem::gravar_config(pasta, &config)?;
        criados.push(format!("{PASTA_MEMORIA}/projeto.json"));
    }
    let decisoes = armazem::arquivo_decisoes(pasta);
    if !decisoes.exists() {
        armazem::gravar(&decisoes, MODELO_DECISOES)?;
        criados.push(format!("{PASTA_MEMORIA}/decisoes.md"));
    }
    let constituicao = armazem::arquivo_constituicao(pasta);
    if !constituicao.exists() {
        armazem::gravar(&constituicao, MODELO_CONSTITUICAO)?;
        criados.push(format!("{PASTA_MEMORIA}/constituicao.md"));
    }
    let claude_md = pasta.join("CLAUDE.md");
    if criar_claude_md && !claude_md.exists() {
        let comando = armazem::ler_config(pasta).comando_teste;
        let texto = MODELO_CLAUDE_MD.replace("{{comando_teste}}", if comando.is_empty() { "(defina)" } else { &comando });
        armazem::gravar(&claude_md, &texto)?;
        criados.push("CLAUDE.md".into());
    }
    Ok(criados)
}

/// Os arquivos de instrução conhecidos, com o tamanho de cada um.
pub fn arquivos_contexto(pasta: &Path) -> Vec<ArquivoContexto> {
    let lista = if workspace::eh_workspace(pasta) { ARQUIVOS_DE_CONTEXTO_DO_WORKSPACE } else { ARQUIVOS_DE_CONTEXTO };
    lista
        .iter()
        .map(|(caminho, descricao)| {
            let texto = std::fs::read_to_string(pasta.join(caminho));
            ArquivoContexto {
                caminho: caminho.to_string(),
                descricao: descricao.to_string(),
                existe: texto.is_ok(),
                linhas: texto.map(|t| t.lines().count()).unwrap_or(0),
            }
        })
        .collect()
}

/// Adivinha o comando de teste pelo tipo de projeto. O dev pode trocar depois.
pub fn detectar_comando_teste(pasta: &Path) -> String {
    let tem = |nome: &str| pasta.join(nome).exists();
    if tem("Cargo.toml") {
        return "cargo test".into();
    }
    if tem("package.json") {
        let pacote = armazem::ler_ou_vazio(&pasta.join("package.json"));
        if pacote.contains("\"test\"") {
            return "npm test".into();
        }
    }
    if tem("go.mod") {
        return "go test ./...".into();
    }
    if tem("pyproject.toml") || tem("pytest.ini") {
        return "pytest".into();
    }
    // .NET: qualquer .sln ou .csproj na raiz.
    let tem_dotnet = std::fs::read_dir(pasta)
        .map(|it| it.filter_map(|e| e.ok()).any(|e| e.path().extension().map(|x| x == "sln" || x == "csproj").unwrap_or(false)))
        .unwrap_or(false);
    if tem_dotnet {
        return "dotnet test".into();
    }
    String::new()
}

/// A branch base: a atual, se for `main`/`master`/`develop`; senão `main`.
fn detectar_branch_base(pasta: &Path) -> String {
    match git::branch_atual(pasta).as_deref() {
        Some(b @ ("main" | "master" | "develop")) => b.to_string(),
        _ => "main".into(),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn preparar_cria_so_o_que_falta_e_nao_sobrescreve() {
        let dir = std::env::temp_dir().join(format!("tfl-projeto-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Cargo.toml"), "[package]").unwrap();
        std::fs::write(dir.join("CLAUDE.md"), "meu").unwrap();

        let criados = preparar(&dir, true).unwrap();
        assert!(criados.contains(&".memoria/decisoes.md".to_string()));
        assert!(!criados.contains(&"CLAUDE.md".to_string()), "CLAUDE.md já existia");
        assert_eq!(std::fs::read_to_string(dir.join("CLAUDE.md")).unwrap(), "meu");
        assert_eq!(armazem::ler_config(&dir).comando_teste, "cargo test");

        assert!(preparar(&dir, true).unwrap().is_empty(), "segunda vez não cria nada");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn o_indice_junta_as_tasks_de_todos_os_projetos_sem_repetir_pasta() {
        let base = std::env::temp_dir().join(format!("tfl-indice-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (dir_app, loja, api) = (base.join("app"), base.join("loja"), base.join("api"));
        for d in [&dir_app, &loja, &api] {
            std::fs::create_dir_all(d).unwrap();
        }
        preparar(&loja, false).unwrap();
        preparar(&api, false).unwrap();
        crate::fluxo::criar_task(&loja, "Frete grátis").unwrap();
        crate::fluxo::criar_task(&loja, "Cupom").unwrap();
        crate::fluxo::criar_task(&api, "Preço único").unwrap();
        // `api` só é conhecida pelo workspace; `loja` está nos recentes e nele.
        armazem::lembrar_recente(&dir_app, &loja.display().to_string()).unwrap();
        let membro = |p: &Path, papel: &str| crate::modelo::ProjetoDaTask { pasta: p.display().to_string(), papel: papel.into() };
        let w = workspace::criar("indice", &[membro(&loja, "Site"), membro(&api, "")]).unwrap();

        // Outros testes criam workspaces na mesma raiz: só interessam as pastas daqui.
        let i = indice(&dir_app);
        let nossas: Vec<&ProjetoConhecido> = i.projetos.iter().filter(|p| Path::new(&p.pasta).starts_with(&base) || Path::new(&p.pasta) == w).collect();
        assert_eq!(nossas.iter().map(|p| (p.nome.as_str(), p.workspace)).collect::<Vec<_>>(), [("loja", false), ("indice", true), ("api", false)]);
        // Cada projeto diz em que workspace está: dá para achá-lo pelo nome dele e pelo papel.
        let onde = |papel: &str| vec![NoWorkspace { nome: "indice".into(), papel: papel.into() }];
        assert_eq!(nossas.iter().map(|p| p.workspaces.clone()).collect::<Vec<_>>(), [onde("Site"), vec![], onde("")]);
        let tasks: Vec<(&str, Etapa)> = i.tasks.iter().filter(|t| Path::new(&t.pasta).starts_with(&base)).map(|t| (t.titulo.as_str(), t.etapa)).collect();
        assert_eq!(tasks, [("Cupom", Etapa::Especificar), ("Frete grátis", Etapa::Especificar), ("Preço único", Etapa::Especificar)]);
        workspace::apagar(&w).unwrap();
        std::fs::remove_dir_all(&base).unwrap();
    }

    /// Roda `git` no teste (o app só lê o Git; aqui o teste monta o cenário).
    fn git_teste(dir: &Path, args: &[&str]) -> String {
        let saida = std::process::Command::new("git").args(args).current_dir(dir).output().expect("git instalado");
        String::from_utf8_lossy(&saida.stdout).into_owned()
    }

    #[test]
    fn memoria_fica_fora_do_git_de_verdade() {
        let dir = std::env::temp_dir().join(format!("tfl-memoria-git-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        git_teste(&dir, &["init", "-q"]);
        std::fs::write(dir.join("app.py"), "print(1)").unwrap();

        // Projeto preparado agora: a .memoria nem aparece no `git status`.
        let criados = preparar(&dir, false).unwrap();
        assert_eq!(criados.first().map(String::as_str), Some(".memoria/.gitignore"));
        armazem::gravar(&armazem::pasta_tasks(&dir).join("001-a").join("spec.md"), "# A").unwrap();
        let status = git_teste(&dir, &["status", "--porcelain", "--untracked-files=all"]);
        assert!(status.contains("app.py"), "{status}");
        assert!(!status.contains(".memoria"), "{status}");

        // Projeto de antes da regra: sem o .gitignore e com a .memoria já no Git.
        std::fs::remove_file(armazem::pasta_memoria(&dir).join(".gitignore")).unwrap();
        git_teste(&dir, &["add", ".memoria/decisoes.md"]);
        let resumo = abrir(&dir);
        assert!(armazem::pasta_memoria(&dir).join(".gitignore").exists(), "abrir recria o .gitignore");
        assert_eq!(resumo.memoria_no_git, vec![".memoria/decisoes.md".to_string()], "e avisa o que já está no Git");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
