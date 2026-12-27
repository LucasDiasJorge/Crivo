//! A branch e a cópia do código de uma task. Com o `sincronizar.rs`, é onde o app
//! escreve no Git, e só quando **você** clica. Os comandos são os de `ESCRITA`: criar
//! e trocar de branch, criar e tirar uma cópia. Nunca commit, push, merge, reset,
//! stash nem apagar branch.
//!
//! A cópia é um `git worktree`: outra pasta do mesmo repositório, com a branch da
//! task. Enquanto ela existe, os agentes, os testes, o diff e os gates **desta** task
//! usam a cópia (`Membro::pasta`), e a pasta do projeto fica livre para outra coisa.
//!
//! - Fica ao lado do repositório, em `<repositório>.copias/<id da task>`.
//! - A `.memoria` continua uma só: a cópia tem um atalho para ela, e os caminhos
//!   relativos que vão nos prompts e nos scripts valem nas duas pastas.
//! - O que o Git ignora (`node_modules`, `.env`) não vem junto: `comando_copia`, do
//!   projeto, prepara a pasta.
//! - Tirar a cópia não apaga a branch, e o Git recusa se houver algo sem commit.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::armazem;
use crate::erro::Resultado;
use crate::git;
use crate::modelo::{CopiaDoCodigo, Task};
use crate::multiprojeto::{normalizar, Membro};
use crate::processo::sem_janela;
use crate::regra;

/// Os únicos comandos que este módulo roda (o começo dos argumentos).
const ESCRITA: &[&[&str]] = &[&["switch"], &["worktree", "add"], &["worktree", "remove"], &["worktree", "prune"], &["check-ref-format"], &["check-ignore"]];

fn rodar(pasta: &Path, args: &[&str]) -> Resultado<String> {
    if !ESCRITA.iter().any(|permitido| args.starts_with(permitido)) {
        return Err(regra!("O app não roda `git {}` aqui.", args.first().copied().unwrap_or_default()));
    }
    let mut cmd = Command::new("git");
    cmd.args(["-c", "core.longpaths=true"]).args(args).current_dir(pasta).env("GIT_TERMINAL_PROMPT", "0").stdin(Stdio::null());
    let saida = sem_janela(&mut cmd).output().map_err(|e| regra!("Não consegui rodar o git: {e}"))?;
    if !saida.status.success() {
        let erro = String::from_utf8_lossy(&saida.stderr).trim().to_string();
        return Err(regra!("{}", if erro.is_empty() { format!("git {} falhou", args[0]) } else { erro }));
    }
    Ok(String::from_utf8_lossy(&saida.stdout).into_owned())
}

/// Onde está o código de um projeto nesta task: a cópia, se houver, ou a pasta dele.
pub fn pasta_do_codigo(projeto: &Path, task: &Task) -> PathBuf {
    let dele = task.copias.iter().find(|c| normalizar(Path::new(&c.projeto)) == normalizar(projeto));
    dele.map(|c| PathBuf::from(&c.pasta)).filter(|p| p.is_dir()).unwrap_or_else(|| projeto.to_path_buf())
}

/// A cópia sumiu (alguém apagou a pasta)? Sem isto, o agente trabalharia na pasta do
/// projeto sem você saber.
pub fn conferir(task: &Task) -> Resultado<()> {
    match task.copias.iter().find(|c| !Path::new(&c.pasta).is_dir()) {
        Some(c) => Err(regra!("A cópia do código desta task não está mais em {}. Tire a cópia da task e crie de novo, se precisar.", c.pasta)),
        None => Ok(()),
    }
}

/// `task/003-login-com-google`.
pub fn branch_sugerida(task: &Task) -> String {
    format!("task/{}", task.id)
}

fn conferir_nome(pasta: &Path, nome: &str) -> Resultado<()> {
    if nome.is_empty() {
        return Err(regra!("Dê um nome à branch."));
    }
    if nome.starts_with('-') || rodar(pasta, &["check-ref-format", "--branch", nome]).is_err() {
        return Err(regra!("\"{nome}\" não serve como nome de branch: use letras, números, `-` e `/`."));
    }
    Ok(())
}

/// Os repositórios da task, um de cada, com um projeto que está em cada um.
fn repositorios(membros: &[Membro]) -> Resultado<Vec<(PathBuf, &Membro)>> {
    let mut lista: Vec<(PathBuf, &Membro)> = Vec::new();
    for m in membros.iter().filter(|m| !m.so_memoria && git::eh_repositorio(&m.pasta)) {
        let raiz = raiz_do_repositorio(&m.pasta)?;
        if !lista.iter().any(|(r, _)| *r == raiz) {
            lista.push((raiz, m));
        }
    }
    if lista.is_empty() {
        return Err(regra!("Nenhum projeto da task é um repositório Git."));
    }
    Ok(lista)
}

fn raiz_do_repositorio(pasta: &Path) -> Resultado<PathBuf> {
    Ok(PathBuf::from(git::git(pasta, &["rev-parse", "--show-toplevel"])?.trim_end_matches(['\r', '\n'])))
}

/// De onde a branch nova sai: a principal local ou, sem ela, a do remoto.
fn principal(m: &Membro) -> Resultado<String> {
    let base = &m.config.branch_base;
    [base.clone(), format!("origin/{base}")]
        .into_iter()
        .find(|r| git::existe(&m.pasta, r))
        .ok_or_else(|| regra!("{} não tem a branch {base}: confira a branch base do projeto.", m.nome))
}

/// Cria a branch da task (ou volta para ela) em cada repositório. `da_principal`: sai
/// da branch base; senão, de onde o repositório está. O que não tem commit vai junto,
/// e se o Git não conseguir levar, ele recusa sem mudar nada.
pub fn criar_branch(membros: &[Membro], nome: &str, da_principal: bool) -> Resultado<Vec<String>> {
    let nome = nome.trim();
    let repos = repositorios(membros)?;
    conferir_nome(&repos[0].0, nome)?;
    let mut feitos: Vec<String> = Vec::new();
    for (raiz, m) in repos {
        let existe = git::existe(&raiz, &format!("refs/heads/{nome}"));
        let resultado = if git::branch_atual(&raiz).as_deref() == Some(nome) {
            Ok(String::new())
        } else if existe {
            rodar(&raiz, &["switch", nome])
        } else if da_principal {
            principal(m).and_then(|base| rodar(&raiz, &["switch", "--no-track", "-c", nome, &base]))
        } else {
            rodar(&raiz, &["switch", "-c", nome])
        };
        if let Err(e) = resultado {
            let ja = if feitos.is_empty() { String::new() } else { format!(" Já estão na branch: {}.", feitos.join(", ")) };
            return Err(regra!("{}: {e}.{ja}", m.nome));
        }
        feitos.push(m.nome.clone());
    }
    Ok(feitos)
}

/// Cria a cópia de cada repositório da task, na branch `nome`. Se um falhar, os que
/// já foram criados saem: ou a task tem a cópia inteira, ou nenhuma.
pub fn criar(membros: &[Membro], task: &Task, nome: &str) -> Resultado<Vec<CopiaDoCodigo>> {
    if !task.copias.is_empty() {
        return Err(regra!("A task já tem uma cópia do código."));
    }
    let nome = nome.trim();
    let repos = repositorios(membros)?;
    conferir_nome(&repos[0].0, nome)?;
    let mut copias: Vec<CopiaDoCodigo> = Vec::new();
    for (raiz, m) in &repos {
        if let Err(e) = copiar_um(raiz, m, membros, task, nome, &mut copias) {
            let _ = tirar(&copias);
            return Err(regra!("{}: {e}", m.nome));
        }
    }
    Ok(copias)
}

fn copiar_um(raiz: &Path, m: &Membro, membros: &[Membro], task: &Task, nome: &str, copias: &mut Vec<CopiaDoCodigo>) -> Resultado<()> {
    let pasta_do_repo = raiz.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "codigo".into());
    let destino = raiz.parent().unwrap_or(raiz).join(format!("{pasta_do_repo}.copias")).join(&task.id);
    if destino.exists() {
        return Err(regra!("A pasta {} já existe. Apague-a ou mude-a de lugar antes.", destino.display()));
    }
    // Sobras de uma cópia apagada à mão impediriam a nova.
    let _ = rodar(raiz, &["worktree", "prune"]);
    let alvo = destino.display().to_string();
    if git::existe(raiz, &format!("refs/heads/{nome}")) {
        rodar(raiz, &["worktree", "add", &alvo, nome])?;
    } else {
        rodar(raiz, &["worktree", "add", "--no-track", "-b", nome, &alvo, &principal(m)?])?;
    }
    // Vários projetos podem estar no mesmo repositório: cada um é uma subpasta.
    let raiz_real = raiz.canonicalize()?;
    for p in membros.iter().filter(|p| !p.so_memoria) {
        let real = p.casa.canonicalize()?;
        let Ok(dentro) = real.strip_prefix(&raiz_real) else { continue };
        let pasta = destino.join(dentro);
        copias.push(CopiaDoCodigo { projeto: p.casa.display().to_string(), pasta: pasta.display().to_string(), raiz: alvo.clone(), branch: nome.to_string() });
        if !pasta.is_dir() {
            return Err(regra!("A branch {nome} não tem a pasta {}.", dentro.display()));
        }
        // Os caminhos `.memoria/…` dos prompts e dos scripts são relativos à pasta do principal.
        if p.principal {
            ligar_memoria(&p.casa, &pasta)?;
        }
    }
    Ok(())
}

/// O atalho para a `.memoria` do projeto, dentro da cópia.
fn ligar_memoria(casa: &Path, copia: &Path) -> Resultado<()> {
    let atalho = armazem::pasta_memoria(copia);
    if std::fs::symlink_metadata(&atalho).is_ok() {
        return Err(regra!("A `.memoria` deste projeto está no Git: tire-a de lá antes de criar uma cópia."));
    }
    let memoria = armazem::pasta_memoria(casa).canonicalize()?;
    // No Windows, o atalho de pasta que não pede administrador é a junção.
    #[cfg(windows)]
    junction::create(&memoria, &atalho).map_err(|e| regra!("Não consegui ligar a `.memoria` à cópia: {e}"))?;
    #[cfg(not(windows))]
    std::os::unix::fs::symlink(&memoria, &atalho)?;
    esconder_do_git(copia);
    Ok(())
}

/// O `.gitignore` de dentro da `.memoria` não vale através de um atalho: sem isto, ele
/// apareceria no `git status` da cópia. Fica no `info/exclude`, que é só deste PC.
fn esconder_do_git(copia: &Path) {
    if rodar(copia, &["check-ignore", "-q", ".memoria"]).is_ok() {
        return;
    }
    let Ok(caminho) = git::git(copia, &["rev-parse", "--git-path", "info/exclude"]) else { return };
    let caminho = copia.join(caminho.trim_end_matches(['\r', '\n']));
    let atual = armazem::ler_ou_vazio(&caminho);
    if let Some(pasta) = caminho.parent() {
        let _ = std::fs::create_dir_all(pasta);
    }
    let quebra = if atual.is_empty() || atual.ends_with('\n') { "" } else { "\n" };
    // Se não der, só sobra um item a mais no `git status`.
    let _ = std::fs::write(&caminho, format!("{atual}{quebra}# Crivo: a memória é local\n.memoria\n"));
}

/// Tira as cópias. Com algo sem commit, o Git recusa, e a cópia continua inteira.
pub fn tirar(copias: &[CopiaDoCodigo]) -> Resultado<()> {
    let mut raizes: Vec<&str> = Vec::new();
    for c in copias {
        if !raizes.contains(&c.raiz.as_str()) {
            raizes.push(&c.raiz);
        }
    }
    for raiz in raizes {
        let caminho = Path::new(raiz);
        let dela: Vec<&CopiaDoCodigo> = copias.iter().filter(|c| c.raiz == raiz).collect();
        let Some(projeto) = dela.iter().map(|c| PathBuf::from(&c.projeto)).find(|p| p.is_dir()) else { continue };
        if !caminho.is_dir() {
            // A pasta já não existe: só falta o Git esquecer dela.
            let _ = rodar(&projeto, &["worktree", "prune"]);
            continue;
        }
        // O atalho sai primeiro, para nada seguir por ele até a `.memoria` de verdade.
        let atalhos: Vec<(PathBuf, &str)> = dela.iter().map(|c| (armazem::pasta_memoria(Path::new(&c.pasta)), c.projeto.as_str())).filter(|(a, _)| eh_atalho(a)).collect();
        for (atalho, _) in &atalhos {
            tirar_atalho(atalho)?;
        }
        if let Err(e) = rodar(&projeto, &["worktree", "remove", raiz]) {
            for (atalho, casa) in &atalhos {
                let _ = ligar_memoria(Path::new(casa), atalho.parent().unwrap_or(caminho));
            }
            return Err(regra!("A cópia continua onde estava. Se há mudanças sem commit nela, faça o commit (ou descarte-as) antes. O Git disse: {e}"));
        }
        // A pasta que junta as cópias, se esta era a última.
        if let Some(pai) = caminho.parent() {
            let _ = std::fs::remove_dir(pai);
        }
    }
    Ok(())
}

fn eh_atalho(caminho: &Path) -> bool {
    #[cfg(windows)]
    return junction::exists(caminho).unwrap_or(false);
    #[cfg(not(windows))]
    std::fs::symlink_metadata(caminho).is_ok_and(|m| m.file_type().is_symlink())
}

/// Tira só o atalho: a pasta para onde ele aponta não é tocada.
fn tirar_atalho(atalho: &Path) -> Resultado<()> {
    #[cfg(windows)]
    std::fs::remove_dir(atalho)?;
    #[cfg(not(windows))]
    std::fs::remove_file(atalho)?;
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::modelo::ConfigProjeto;

    struct Pasta(PathBuf);
    impl Drop for Pasta {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn git_do_dev(pasta: &Path, args: &[&str]) {
        let ok = Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(args).current_dir(pasta).output().unwrap();
        assert!(ok.status.success(), "{}", String::from_utf8_lossy(&ok.stderr));
    }

    /// Um repositório com um commit na `main` e a `.memoria` preparada.
    fn repo(nome: &str) -> (Pasta, PathBuf) {
        let raiz = std::env::temp_dir().join(format!("crivo-copia-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let app = raiz.join("app");
        std::fs::create_dir_all(&app).unwrap();
        git_do_dev(&app, &["init", "-q", "-b", "main"]);
        std::fs::write(app.join("a.txt"), "um\n").unwrap();
        git_do_dev(&app, &["add", "."]);
        git_do_dev(&app, &["commit", "-qm", "um"]);
        crate::projeto::preparar(&app, false).unwrap();
        (Pasta(raiz), app)
    }

    fn membro(app: &Path) -> Membro {
        Membro { pasta: app.into(), casa: app.into(), nome: "app".into(), papel: String::new(), principal: true, so_memoria: false, config: ConfigProjeto::default() }
    }

    #[test]
    fn so_roda_os_comandos_da_lista() {
        for proibido in [vec!["commit"], vec!["push"], vec!["reset", "--hard"], vec!["branch", "-D", "x"], vec!["worktree", "move"]] {
            assert!(rodar(Path::new("."), &proibido).is_err(), "{proibido:?}");
        }
    }

    #[test]
    fn cria_a_branch_levando_o_que_nao_tem_commit() {
        let (_g, app) = repo("branch");
        std::fs::write(app.join("a.txt"), "dois\n").unwrap();
        criar_branch(&[membro(&app)], "task/001-x", true).unwrap();
        assert_eq!(git::branch_atual(&app).as_deref(), Some("task/001-x"));
        assert_eq!(std::fs::read_to_string(app.join("a.txt")).unwrap(), "dois\n");
        // De novo: já está nela.
        criar_branch(&[membro(&app)], "task/001-x", true).unwrap();
        for ruim in ["", "-x", "a b", "a..b"] {
            assert!(criar_branch(&[membro(&app)], ruim, true).is_err(), "{ruim}");
        }
    }

    #[test]
    fn a_copia_tem_a_branch_da_task_e_a_mesma_memoria() {
        let (_g, app) = repo("copia");
        let mut task = Task { id: "001-x".into(), ..Default::default() };
        task.copias = criar(&[membro(&app)], &task, "task/001-x").unwrap();
        let copia = pasta_do_codigo(&app, &task);
        assert_ne!(copia, app);
        assert_eq!(git::branch_atual(&copia).as_deref(), Some("task/001-x"));
        assert_eq!(git::branch_atual(&app).as_deref(), Some("main"), "a pasta do projeto não muda de branch");
        assert!(copia.join(".memoria/projeto.json").is_file());
        assert_eq!(git::git(&copia, &["status", "--porcelain"]).unwrap(), "", "o atalho não aparece no Git");

        // Com algo sem commit, não sai; e o atalho volta.
        std::fs::write(copia.join("novo.txt"), "x").unwrap();
        assert!(tirar(&task.copias).unwrap_err().to_string().contains("sem commit"));
        assert!(copia.join(".memoria/projeto.json").is_file());

        std::fs::remove_file(copia.join("novo.txt")).unwrap();
        tirar(&task.copias).unwrap();
        assert!(!copia.exists());
        assert!(app.join(".memoria/projeto.json").is_file(), "a memória de verdade continua");
        assert!(git::existe(&app, "refs/heads/task/001-x"), "a branch fica");
        assert_eq!(pasta_do_codigo(&app, &task), app);
        assert!(conferir(&task).is_err());
    }

    #[test]
    fn projeto_numa_subpasta_do_repositorio() {
        let (_g, raiz) = repo("sub");
        let web = raiz.join("web");
        std::fs::create_dir_all(&web).unwrap();
        std::fs::write(web.join("b.txt"), "b").unwrap();
        git_do_dev(&raiz, &["add", "web"]);
        git_do_dev(&raiz, &["commit", "-qm", "web"]);
        crate::projeto::preparar(&web, false).unwrap();
        let mut task = Task { id: "001-x".into(), ..Default::default() };
        task.copias = criar(&[membro(&web)], &task, "task/001-x").unwrap();
        let copia = pasta_do_codigo(&web, &task);
        assert!(copia.ends_with("app.copias/001-x/web"), "{}", copia.display());
        assert!(copia.join("b.txt").is_file() && copia.join(".memoria/projeto.json").is_file());
        tirar(&task.copias).unwrap();
        assert!(web.join(".memoria/projeto.json").is_file());
    }
}
