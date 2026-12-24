//! "Atualizar com a principal": traz a branch principal do remoto para a branch
//! em que cada projeto está. É o **único** lugar em que o app escreve no Git, e só
//! quando você clica no botão (o resto é `git.rs`, só leitura; os agentes de IA
//! continuam proibidos).
//!
//! O que faz em cada repositório:
//! 1. `git fetch` do remoto;
//! 2. nada novo na principal: fica como está;
//! 3. a branch não tem commits próprios (é o caso de quem está na principal): avança;
//! 4. tem commits próprios: `git merge` da principal nela. Deu conflito: desfaz com
//!    `git merge --abort` e conta quais arquivos.
//!
//! Nunca faz push, rebase, stash, reset nem troca de branch. Na dúvida (mudanças
//! não commitadas, merge pela metade, fora de uma branch), não mexe e diz por quê.

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Mutex;

use serde::Serialize;

use crate::armazem;
use crate::erro::Resultado;
use crate::git;
use crate::processo::sem_janela;
use crate::regra;
use crate::workspace;

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Situacao {
    /// Entraram commits da principal.
    Atualizado,
    /// Não havia nada novo.
    EmDia,
    /// Não mexeu: falta você resolver algo antes (`detalhe`).
    Pendente,
    /// Os dois lados mudaram os mesmos trechos: desfeito.
    Conflito,
    /// O Git não conseguiu (rede, acesso…).
    Falhou,
}

#[derive(Serialize, Clone, Debug)]
pub struct ProjetoAtualizado {
    pub nome: String,
    pub pasta: String,
    /// A branch em que o projeto está.
    pub branch: String,
    /// A principal usada, com o remoto (`origin/main`).
    pub principal: String,
    pub situacao: Situacao,
    /// Quantos commits entraram.
    pub commits: usize,
    pub detalhe: String,
    /// Os arquivos em conflito.
    pub arquivos: Vec<String>,
}

/// O resultado da última vez. Quem controla este PC de outro busca aqui, porque
/// pela rede o comando só começa (veja `remoto.rs`).
static ULTIMO: Mutex<Vec<ProjetoAtualizado>> = Mutex::new(Vec::new());

pub fn ultimo() -> Vec<ProjetoAtualizado> {
    ULTIMO.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Atualiza o projeto ou, se a pasta é de um workspace, todos os projetos dele.
/// Um que falha não impede os outros.
pub fn atualizar(pasta: &Path, ao_iniciar: impl Fn(u32), parar: impl Fn() -> bool, mut progresso: impl FnMut(String)) -> Resultado<Vec<ProjetoAtualizado>> {
    let pastas = match workspace::ler(pasta) {
        Some(w) => w.projetos.into_iter().map(|p| p.pasta.into()).collect(),
        None => vec![pasta.to_path_buf()],
    };
    ULTIMO.lock().unwrap_or_else(|e| e.into_inner()).clear();
    for p in &pastas {
        if parar() {
            return Err(regra!("Você parou a atualização. Os projetos que já tinham sido atualizados continuam atualizados."));
        }
        let nome = workspace::nome(p);
        progresso(format!("Atualizando {nome}"));
        let mut r = ProjetoAtualizado {
            nome,
            pasta: p.display().to_string(),
            branch: String::new(),
            principal: String::new(),
            situacao: Situacao::Pendente,
            commits: 0,
            detalhe: String::new(),
            arquivos: Vec::new(),
        };
        match um(p, &mut r, &ao_iniciar) {
            Ok(situacao) => r.situacao = situacao,
            Err((situacao, detalhe)) => (r.situacao, r.detalhe) = (situacao, detalhe),
        }
        ULTIMO.lock().unwrap_or_else(|e| e.into_inner()).push(r);
    }
    if parar() {
        return Err(regra!("Você parou a atualização. Os projetos que já tinham sido atualizados continuam atualizados."));
    }
    Ok(ultimo())
}

/// Por que não deu: o que mostrar e a mensagem.
type Motivo = (Situacao, String);

fn pendente(texto: impl Into<String>) -> Motivo {
    (Situacao::Pendente, texto.into())
}

fn um(pasta: &Path, r: &mut ProjetoAtualizado, ao_iniciar: &impl Fn(u32)) -> Result<Situacao, Motivo> {
    if !pasta.is_dir() {
        return Err(pendente("A pasta não existe mais neste PC."));
    }
    if !git::eh_repositorio(pasta) {
        return Err(pendente("A pasta não é um repositório Git."));
    }
    r.branch = git::branch_atual(pasta).ok_or_else(|| pendente("O repositório ainda não tem commits."))?;
    if r.branch == "HEAD" {
        return Err(pendente("O projeto não está em uma branch (HEAD solto). Troque para uma e tente de novo."));
    }
    // Um merge seu pela metade: mexer agora poderia desfazer o que você já resolveu.
    if git::existe(pasta, "MERGE_HEAD") {
        return Err(pendente("Há um merge pela metade neste projeto. Termine ou desfaça antes."));
    }

    let remotos = escrever(pasta, &["remote"], |_| {}).map_err(falhou)?;
    let remotos: Vec<&str> = remotos.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let remoto = *remotos.iter().find(|n| **n == "origin").or(remotos.first()).ok_or_else(|| pendente("O repositório não tem um remoto de onde buscar."))?;
    escrever(pasta, &["fetch", remoto], ao_iniciar).map_err(falhou)?;

    r.principal = principal(pasta, remoto).ok_or_else(|| pendente("Não achei a branch principal no remoto. Confira a branch base em Ajustes do projeto › Equipe."))?;
    let alvo = format!("refs/remotes/{}", r.principal);

    r.commits = git::commits_entre(pasta, "HEAD", &alvo);
    if r.commits == 0 {
        return Ok(Situacao::EmDia);
    }
    // Daqui em diante mexe na cópia de trabalho. Sem PID: o Parar espera o merge
    // acabar, para não largar um pela metade.
    if git::eh_ancestral(pasta, "HEAD", &alvo) {
        // Só avançar é seguro com mudanças locais: se alguma atrapalha, o Git recusa inteiro.
        return match escrever(pasta, &["merge", "--ff-only", &alvo], |_| {}) {
            Ok(_) => Ok(Situacao::Atualizado),
            Err(_) if git::tem_mudancas(pasta) => Err(pendente("Há mudanças suas, ainda sem commit, em arquivos que a principal também mudou. Faça o commit e tente de novo.")),
            Err(e) => Err(falhou(e)),
        };
    }
    // Com mudanças sem commit, desfazer um merge com conflito poderia perdê-las.
    if git::tem_mudancas(pasta) {
        return Err(pendente("Há mudanças suas ainda sem commit. Faça o commit e tente de novo."));
    }
    let Err(erro) = escrever(pasta, &["merge", "--ff", "--commit", "--no-squash", "--no-edit", &alvo], |_| {}) else {
        return Ok(Situacao::Atualizado);
    };
    r.arquivos = git::em_conflito(pasta);
    if git::existe(pasta, "MERGE_HEAD") {
        escrever(pasta, &["merge", "--abort"], |_| {})
            .map_err(|e| (Situacao::Falhou, format!("O merge parou no meio e não consegui desfazer. No terminal do projeto, rode git merge --abort. {e}")))?;
    }
    if r.arquivos.is_empty() {
        return Err(falhou(erro));
    }
    Err((Situacao::Conflito, "A sua branch e a principal mudaram os mesmos trechos. Desfiz a tentativa: o projeto está como antes. Faça este merge no seu editor.".into()))
}

fn falhou(erro: crate::erro::Erro) -> Motivo {
    (Situacao::Falhou, erro.to_string())
}

/// A principal no remoto (`origin/main`): a branch base dos ajustes do projeto. Sem
/// ajustes, ou se ela não existe lá, a que o remoto diz ser a padrão; por fim, os
/// nomes de costume.
fn principal(pasta: &Path, remoto: &str) -> Option<String> {
    let base = armazem::arquivo_config(pasta).is_file().then(|| format!("{remoto}/{}", armazem::ler_config(pasta).branch_base.trim()));
    base.into_iter()
        .chain(git::padrao_do_remoto(pasta, remoto))
        .chain(["main", "master", "develop"].map(|b| format!("{remoto}/{b}")))
        .find(|b| git::existe(pasta, &format!("refs/remotes/{b}")))
}

/// Os únicos subcomandos que esta parte pode rodar.
const PERMITIDOS: &[&str] = &["remote", "fetch", "merge"];

/// Roda o Git sem fazer perguntas no terminal (não há um): sem credencial salva,
/// falha em vez de ficar esperando.
fn escrever(pasta: &Path, args: &[&str], ao_iniciar: impl Fn(u32)) -> Resultado<String> {
    if !args.first().is_some_and(|s| PERMITIDOS.contains(s)) {
        return Err(regra!("O app não roda `git {}`.", args.join(" ")));
    }
    let mut cmd = Command::new("git");
    // O autostash guardaria as suas mudanças por conta própria: aqui, não.
    cmd.args(["-c", "merge.autoStash=false"]).args(args).current_dir(pasta).env("GIT_TERMINAL_PROMPT", "0").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let filho = sem_janela(&mut cmd).spawn().map_err(|e| regra!("Não consegui rodar o git: {e}"))?;
    ao_iniciar(filho.id());
    let saida = filho.wait_with_output()?;
    let texto = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_string();
    if !saida.status.success() {
        // Alguns erros do merge saem na saída normal.
        let (erro, normal) = (texto(&saida.stderr), texto(&saida.stdout));
        return Err(regra!("git {} falhou: {}", args[0], if erro.is_empty() { normal } else { erro }));
    }
    Ok(texto(&saida.stdout))
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::path::PathBuf;

    /// Um "servidor", o clone do colega e o seu clone, numa pasta temporária.
    struct Cenario(PathBuf);

    impl Cenario {
        fn novo(nome: &str) -> Self {
            let raiz = std::env::temp_dir().join(format!("tfl-sinc-{nome}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&raiz);
            std::fs::create_dir_all(&raiz).unwrap();
            let c = Cenario(raiz);
            c.git("", &["init", "-q", "--bare", "-b", "main", "servidor"]);
            c.git("", &["clone", "-q", "servidor", "colega"]);
            c.git("colega", &["checkout", "-q", "-b", "main"]);
            c.commit("colega", "a.txt", "1\n");
            c.git("colega", &["push", "-q", "-u", "origin", "main"]);
            c.git("", &["clone", "-q", "servidor", "meu"]);
            c.git("meu", &["config", "user.name", "Eu"]);
            c.git("meu", &["config", "user.email", "eu@exemplo.com"]);
            c
        }
        fn git(&self, dir: &str, args: &[&str]) -> String {
            let s = Command::new("git").args(["-c", "user.name=T", "-c", "user.email=t@exemplo.com"]).args(args).current_dir(self.0.join(dir)).output().expect("git instalado");
            assert!(s.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&s.stderr));
            String::from_utf8_lossy(&s.stdout).trim().to_string()
        }
        fn commit(&self, dir: &str, arquivo: &str, texto: &str) {
            std::fs::write(self.0.join(dir).join(arquivo), texto).unwrap();
            self.git(dir, &["add", arquivo]);
            self.git(dir, &["commit", "-q", "-m", arquivo]);
        }
        /// O colega publica uma mudança na principal.
        fn publicar(&self, arquivo: &str, texto: &str) {
            self.commit("colega", arquivo, texto);
            self.git("colega", &["push", "-q"]);
        }
        fn ler(&self, arquivo: &str) -> String {
            std::fs::read_to_string(self.0.join("meu").join(arquivo)).unwrap_or_default().replace("\r\n", "\n")
        }
        fn escrever(&self, arquivo: &str, texto: &str) {
            std::fs::write(self.0.join("meu").join(arquivo), texto).unwrap();
        }
        fn atualizar(&self) -> ProjetoAtualizado {
            let pasta = self.0.join("meu");
            let mut r = ProjetoAtualizado { nome: String::new(), pasta: String::new(), branch: String::new(), principal: String::new(), situacao: Situacao::Pendente, commits: 0, detalhe: String::new(), arquivos: vec![] };
            match um(&pasta, &mut r, &|_| {}) {
                Ok(s) => r.situacao = s,
                Err((s, d)) => (r.situacao, r.detalhe) = (s, d),
            }
            r
        }
    }

    impl Drop for Cenario {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn na_principal_avanca_e_respeita_o_que_nao_foi_commitado() {
        let c = Cenario::novo("avanca");
        assert_eq!(c.atualizar().situacao, Situacao::EmDia);

        c.publicar("b.txt", "novo\n");
        c.escrever("a.txt", "mexido por mim\n"); // não atrapalha: a principal mudou outro arquivo
        let r = c.atualizar();
        assert_eq!((r.situacao, r.commits, r.principal.as_str(), r.branch.as_str()), (Situacao::Atualizado, 1, "origin/main", "main"), "{r:?}");
        assert_eq!((c.ler("b.txt"), c.ler("a.txt")), ("novo\n".into(), "mexido por mim\n".into()));

        c.publicar("a.txt", "2\n"); // agora atrapalha: não mexe em nada
        let r = c.atualizar();
        assert_eq!(r.situacao, Situacao::Pendente, "{r:?}");
        assert_eq!(c.ler("a.txt"), "mexido por mim\n");
    }

    #[test]
    fn na_branch_da_task_junta_e_o_diff_continua_so_dela() {
        let c = Cenario::novo("junta");
        c.git("meu", &["checkout", "-q", "-b", "task"]);
        c.commit("meu", "meu.txt", "minha parte\n");
        c.publicar("b.txt", "do colega\n");

        c.escrever("meu.txt", "ainda sem commit\n");
        assert_eq!(c.atualizar().situacao, Situacao::Pendente);
        assert_eq!(c.ler("meu.txt"), "ainda sem commit\n");
        c.git("meu", &["checkout", "-q", "--", "meu.txt"]);

        let r = c.atualizar();
        assert_eq!((r.situacao, r.commits, r.branch.as_str()), (Situacao::Atualizado, 1, "task"), "{r:?}");
        assert_eq!((c.ler("b.txt"), c.ler("meu.txt")), ("do colega\n".into(), "minha parte\n".into()));
        // A `main` daqui ficou para trás, mas o Revisor não recebe o código do colega.
        assert_eq!(git::arquivos_alterados(&c.0.join("meu"), "main"), ["meu.txt"]);
        // Nada foi enviado.
        assert_eq!(c.git("servidor", &["branch", "--format=%(refname:short)"]), "main");
        assert_eq!(c.atualizar().situacao, Situacao::EmDia);
    }

    #[test]
    fn conflito_desfaz_tudo() {
        let c = Cenario::novo("conflito");
        c.git("meu", &["checkout", "-q", "-b", "task"]);
        c.commit("meu", "a.txt", "meu\n");
        c.publicar("a.txt", "do colega\n");
        let antes = c.git("meu", &["rev-parse", "HEAD"]);

        let r = c.atualizar();
        assert_eq!((r.situacao, r.arquivos), (Situacao::Conflito, vec!["a.txt".to_string()]));
        assert_eq!(c.ler("a.txt"), "meu\n");
        assert_eq!(c.git("meu", &["rev-parse", "HEAD"]), antes);
        assert_eq!(c.git("meu", &["status", "--porcelain"]), "");

        // Um merge que VOCÊ começou não é tocado.
        let _ = Command::new("git").args(["merge", "-q", "origin/main"]).current_dir(c.0.join("meu")).output();
        assert_eq!(c.atualizar().situacao, Situacao::Pendente);
        assert!(git::existe(&c.0.join("meu"), "MERGE_HEAD"));
    }

    #[test]
    fn diz_por_que_nao_deu() {
        let c = Cenario::novo("motivos");
        c.git("meu", &["checkout", "-q", "--detach"]);
        assert!(c.atualizar().detalhe.contains("HEAD solto"));
        c.git("meu", &["checkout", "-q", "main"]);
        c.git("meu", &["remote", "set-url", "origin", "../nao-existe"]);
        assert_eq!(c.atualizar().situacao, Situacao::Falhou);
        c.git("meu", &["remote", "remove", "origin"]);
        assert!(c.atualizar().detalhe.contains("remoto"));
        assert!(escrever(&c.0, &["push"], |_| {}).is_err());
    }

    #[test]
    fn a_principal_e_a_dos_ajustes_ou_a_do_remoto() {
        let c = Cenario::novo("principal");
        let meu = c.0.join("meu");
        c.git("colega", &["push", "-q", "origin", "main:develop"]);
        c.git("meu", &["fetch", "-q"]);
        assert_eq!(principal(&meu, "origin").as_deref(), Some("origin/main"));
        let mut config = armazem::ler_config(&meu);
        config.branch_base = "develop".into();
        armazem::gravar_config(&meu, &config).unwrap();
        assert_eq!(principal(&meu, "origin").as_deref(), Some("origin/develop"));
        config.branch_base = "nao-existe".into();
        armazem::gravar_config(&meu, &config).unwrap();
        assert_eq!(principal(&meu, "origin").as_deref(), Some("origin/main"));
    }

    #[test]
    fn workspace_atualiza_todos_e_um_problema_nao_para_os_outros() {
        let c = Cenario::novo("workspace");
        c.publicar("b.txt", "novo\n");
        let solta = c.0.join("solta");
        std::fs::create_dir_all(&solta).unwrap();
        let p = |dir: &Path| crate::modelo::ProjetoDaTask { pasta: dir.display().to_string(), papel: String::new() };
        let w = workspace::criar("sincronizar", &[p(&solta), p(&c.0.join("meu"))]).unwrap();
        let r = atualizar(&w, |_| {}, || false, |_| {}).unwrap();
        assert_eq!(r.iter().map(|x| (x.nome.as_str(), x.situacao)).collect::<Vec<_>>(), [("solta", Situacao::Pendente), ("meu", Situacao::Atualizado)]);
        assert_eq!(ultimo().len(), 2);
        assert!(atualizar(&w, |_| {}, || true, |_| {}).is_err());
        std::fs::remove_dir_all(&w).unwrap();
    }
}
