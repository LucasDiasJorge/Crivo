//! As branches principais: como está cada repositório em relação à principal do
//! remoto (`situacao`) e "Atualizar", que a traz para a branch em que ele está.
//! Com o `copia.rs` (a branch e a cópia do código de uma task), é onde o app escreve
//! no Git (o resto é `git.rs`, só leitura; os agentes de IA continuam proibidos). Conferir só faz `git fetch`, que não toca
//! em branch nem em arquivo seu; juntar, só quando você clica.
//!
//! Os repositórios (`repositorios`) são a pasta aberta e os que estão **dentro**
//! dela: há quem abra como projeto uma pasta com vários clones. Num workspace,
//! isso vale para cada projeto dele.
//!
//! O que "Atualizar" faz em cada repositório:
//! 1. `git fetch` do remoto;
//! 2. nada novo na principal: fica como está;
//! 3. a branch não tem commits próprios (é o caso de quem está na principal): avança;
//! 4. tem commits próprios: `git merge` da principal nela. Deu conflito: desfaz com
//!    `git merge --abort` e conta quais arquivos.
//!
//! Nunca faz push, rebase, stash, reset nem troca de branch. Na dúvida (mudanças
//! não commitadas, merge pela metade, fora de uma branch), não mexe e diz por quê.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::armazem;
use crate::erro::Resultado;
use crate::git;
use crate::processo::{matar_arvore, sem_janela};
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

/// A cor do repositório no traço da barra de título e no painel.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Cor {
    /// Tem tudo o que há na principal.
    Verde,
    /// Há commits da principal para trazer, e dá para trazer por aqui.
    Amarelo,
    /// Falta você resolver algo (`detalhe`).
    Vermelho,
    /// Nada a comparar: fora do Git ou sem remoto.
    Cinza,
}

/// Um repositório em relação à principal do remoto.
#[derive(Serialize, Clone, Debug)]
pub struct SituacaoDoRepositorio {
    pub nome: String,
    pub pasta: String,
    /// O caminho a partir da pasta aberta, se ele está dentro dela (`""` se é ela).
    pub dentro: String,
    pub branch: String,
    pub principal: String,
    pub cor: Cor,
    /// Quantos commits da principal faltam aqui.
    pub atras: usize,
    pub detalhe: String,
}

/// Até que profundidade procurar repositórios dentro da pasta.
const NIVEIS: usize = 4;
/// Um limite para uma pasta enorme aberta por engano (a do usuário, por exemplo).
const MAXIMO_DE_PASTAS: usize = 5000;
/// Pastas de dependências e de build: podem ter clones que não são seus.
const PULADAS: &[&str] = &["node_modules", "target", "bin", "obj", "dist", "build", "vendor", "venv"];

/// Um repositório achado: a pasta e o caminho dela dentro da que está aberta.
struct Achado {
    pasta: PathBuf,
    dentro: String,
}

/// Os repositórios da pasta aberta: ela, se for um, e os que estão dentro. Num
/// workspace, os de cada projeto. Um projeto sem nenhum entra assim mesmo, para a
/// tela dizer por quê.
fn repositorios(aberta: &Path) -> Vec<Achado> {
    let raizes: Vec<PathBuf> = match workspace::ler(aberta) {
        Some(w) => w.projetos.into_iter().map(|p| p.pasta.into()).collect(),
        None => vec![aberta.to_path_buf()],
    };
    let mut vistos = HashSet::new();
    let mut lista = Vec::new();
    for raiz in raizes {
        let mut dela: Vec<Achado> = repositorios_dentro(&raiz)
            .into_iter()
            .map(|pasta| Achado { dentro: pasta.strip_prefix(&raiz).map(|d| d.display().to_string().replace('\\', "/")).unwrap_or_default(), pasta })
            .collect();
        if git::eh_repositorio(&raiz) || dela.is_empty() {
            dela.insert(0, Achado { pasta: raiz, dentro: String::new() });
        }
        // O mesmo repositório pode vir por dois projetos do workspace.
        lista.extend(dela.into_iter().filter(|a| vistos.insert(a.pasta.canonicalize().unwrap_or_else(|_| a.pasta.clone()))));
    }
    lista
}

/// Procura `.git` nas subpastas, nível por nível, sem seguir atalhos.
pub(crate) fn repositorios_dentro(raiz: &Path) -> Vec<PathBuf> {
    let mut achados = Vec::new();
    let mut nivel = vec![raiz.to_path_buf()];
    let mut vistas = 0;
    for _ in 0..NIVEIS {
        let mut proximo = Vec::new();
        for pasta in &nivel {
            let Ok(entradas) = std::fs::read_dir(pasta) else { continue };
            for e in entradas.flatten() {
                let nome = e.file_name().to_string_lossy().to_lowercase();
                if !e.file_type().is_ok_and(|t| t.is_dir()) || nome.starts_with('.') || PULADAS.contains(&nome.as_str()) {
                    continue;
                }
                vistas += 1;
                if vistas > MAXIMO_DE_PASTAS {
                    achados.sort();
                    return achados;
                }
                if tem_git_proprio(&e.path()) {
                    achados.push(e.path());
                }
                proximo.push(e.path());
            }
        }
        nivel = proximo;
    }
    achados.sort();
    achados
}

/// Tem um `.git` seu? Um submódulo não conta: quem decide o commit dele é o
/// repositório de fora.
fn tem_git_proprio(pasta: &Path) -> bool {
    let git = pasta.join(".git");
    git.is_dir() || std::fs::read_to_string(&git).is_ok_and(|t| t.starts_with("gitdir:") && !t.replace('\\', "/").contains("/modules/"))
}

/// Como está cada repositório da pasta. `buscar`: antes, pergunta ao remoto (senão,
/// vale o que veio na última busca).
pub fn situacao(aberta: &Path, buscar: bool) -> Vec<SituacaoDoRepositorio> {
    let achados = repositorios(aberta);
    let mut lista = Vec::with_capacity(achados.len());
    // De poucos em poucos: vários ao mesmo tempo, sem abrir dezenas de conexões.
    for grupo in achados.chunks(6) {
        std::thread::scope(|s| {
            let linhas: Vec<_> = grupo.iter().map(|a| s.spawn(move || conferir(a, buscar))).collect();
            lista.extend(linhas.into_iter().filter_map(|l| l.join().ok()));
        });
    }
    lista
}

fn conferir(a: &Achado, buscar: bool) -> SituacaoDoRepositorio {
    let mut s = SituacaoDoRepositorio {
        nome: workspace::nome(&a.pasta),
        pasta: a.pasta.display().to_string(),
        dentro: a.dentro.clone(),
        branch: String::new(),
        principal: String::new(),
        cor: Cor::Cinza,
        atras: 0,
        detalhe: String::new(),
    };
    match comparar(&a.pasta, &mut s, buscar) {
        Ok(cor) => s.cor = cor,
        Err((cor, detalhe)) => (s.cor, s.detalhe) = (cor, detalhe),
    }
    s
}

fn comparar(pasta: &Path, s: &mut SituacaoDoRepositorio, buscar: bool) -> Result<Cor, (Cor, String)> {
    let vermelho = |m: Motivo| (Cor::Vermelho, m.1);
    if !pasta.is_dir() {
        return Err(vermelho(pendente(SEM_PASTA)));
    }
    if !git::eh_repositorio(pasta) {
        return Err((Cor::Cinza, FORA_DO_GIT.into()));
    }
    s.branch = branch_para_atualizar(pasta).map_err(vermelho)?;
    let Some(remoto) = remoto(pasta).map_err(vermelho)? else { return Err((Cor::Cinza, SEM_REMOTO.into())) };
    let busca = if buscar { buscar_sem_perguntar(pasta, &remoto) } else { Ok(()) };
    // Sem a principal e sem ter conseguido buscar, o que explica é o erro da busca.
    s.principal = match (principal(pasta, &remoto), &busca) {
        (Some(p), _) => p,
        (None, Err(e)) => return Err((Cor::Vermelho, e.to_string())),
        (None, _) => return Err((Cor::Vermelho, SEM_PRINCIPAL.into())),
    };
    let alvo = format!("refs/remotes/{}", s.principal);
    s.atras = git::commits_entre(pasta, "HEAD", &alvo);
    if let Err(e) = busca {
        return Err((Cor::Vermelho, e.to_string()));
    }
    if s.atras == 0 {
        return Ok(Cor::Verde);
    }
    if !git::eh_ancestral(pasta, "HEAD", &alvo) && git::tem_mudancas(pasta) {
        return Err((Cor::Vermelho, COM_MUDANCAS.into()));
    }
    Ok(Cor::Amarelo)
}

/// Quanto esperar o remoto de um repositório ao conferir.
const ESPERA_DA_BUSCA: Duration = Duration::from_secs(25);

/// `git fetch` ao conferir: ninguém pediu, então não pode abrir janela de senha nem
/// ficar esperando. Sem credencial salva, falha.
fn buscar_sem_perguntar(pasta: &Path, remoto: &str) -> Resultado<()> {
    let mut cmd = Command::new("git");
    cmd.args(["fetch", "--quiet", remoto])
        .current_dir(pasta)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .env("GIT_ASKPASS", "")
        .env("SSH_ASKPASS_REQUIRE", "never")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut filho = sem_janela(&mut cmd).spawn().map_err(|e| regra!("Não consegui rodar o git: {e}"))?;
    let inicio = Instant::now();
    while filho.try_wait()?.is_none() {
        if inicio.elapsed() > ESPERA_DA_BUSCA {
            matar_arvore(filho.id());
            let _ = filho.wait();
            return Err(regra!("O remoto demorou demais para responder."));
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    let saida = filho.wait_with_output()?;
    if saida.status.success() {
        return Ok(());
    }
    Err(regra!("git {} falhou: {}", "fetch", String::from_utf8_lossy(&saida.stderr).trim()))
}

/// O resultado da última vez. Quem controla este PC de outro busca aqui, porque
/// pela rede o comando só começa (veja `remoto.rs`).
static ULTIMO: Mutex<Vec<ProjetoAtualizado>> = Mutex::new(Vec::new());

pub fn ultimo() -> Vec<ProjetoAtualizado> {
    ULTIMO.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Atualiza os repositórios pedidos (`quais`: as pastas; vazio, todos os da pasta
/// aberta). Só vale o que `repositorios` acha nela: o pedido pode vir de outro PC.
/// Um que falha não impede os outros.
pub fn atualizar(aberta: &Path, quais: &[String], ao_iniciar: impl Fn(u32), parar: impl Fn() -> bool, mut progresso: impl FnMut(String)) -> Resultado<Vec<ProjetoAtualizado>> {
    let pastas: Vec<PathBuf> = repositorios(aberta).into_iter().map(|a| a.pasta).filter(|p| quais.is_empty() || quais.contains(&p.display().to_string())).collect();
    if pastas.is_empty() {
        return Err(regra!("Não achei esse repositório na pasta aberta. Confira de novo."));
    }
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

const SEM_PASTA: &str = "A pasta não existe mais neste PC.";
const FORA_DO_GIT: &str = "A pasta não é um repositório Git.";
const SEM_REMOTO: &str = "O repositório não tem um remoto de onde buscar.";
const SEM_PRINCIPAL: &str = "Não achei a branch principal no remoto. Confira a branch base em Ajustes do projeto › Equipe.";
const COM_MUDANCAS: &str = "Há mudanças suas ainda sem commit. Faça o commit e tente de novo.";

/// A branch atual, se o repositório está em condição de receber a principal.
fn branch_para_atualizar(pasta: &Path) -> Result<String, Motivo> {
    let branch = git::branch_atual(pasta).ok_or_else(|| pendente("O repositório ainda não tem commits."))?;
    if branch == "HEAD" {
        return Err(pendente("O projeto não está em uma branch (HEAD solto). Troque para uma e tente de novo."));
    }
    // Um merge seu pela metade: mexer agora poderia desfazer o que você já resolveu.
    if git::existe(pasta, "MERGE_HEAD") {
        return Err(pendente("Há um merge pela metade neste projeto. Termine ou desfaça antes."));
    }
    Ok(branch)
}

/// De onde buscar: o `origin` ou, sem ele, o primeiro remoto.
fn remoto(pasta: &Path) -> Result<Option<String>, Motivo> {
    let lista = escrever(pasta, &["remote"], |_| {}).map_err(falhou)?;
    let nomes: Vec<&str> = lista.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    Ok(nomes.iter().find(|n| **n == "origin").or(nomes.first()).map(|n| n.to_string()))
}

fn um(pasta: &Path, r: &mut ProjetoAtualizado, ao_iniciar: &impl Fn(u32)) -> Result<Situacao, Motivo> {
    if !pasta.is_dir() {
        return Err(pendente(SEM_PASTA));
    }
    if !git::eh_repositorio(pasta) {
        return Err(pendente(FORA_DO_GIT));
    }
    r.branch = branch_para_atualizar(pasta)?;
    let remoto = remoto(pasta)?.ok_or_else(|| pendente(SEM_REMOTO))?;
    escrever(pasta, &["fetch", &remoto], ao_iniciar).map_err(falhou)?;

    r.principal = principal(pasta, &remoto).ok_or_else(|| pendente(SEM_PRINCIPAL))?;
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
        return Err(pendente(COM_MUDANCAS));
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
        let r = atualizar(&w, &[], |_| {}, || false, |_| {}).unwrap();
        assert_eq!(r.iter().map(|x| (x.nome.as_str(), x.situacao)).collect::<Vec<_>>(), [("solta", Situacao::Pendente), ("meu", Situacao::Atualizado)]);
        assert_eq!(ultimo().len(), 2);
        assert!(atualizar(&w, &[], |_| {}, || true, |_| {}).is_err());
        std::fs::remove_dir_all(&w).unwrap();
    }

    #[test]
    fn a_cor_de_cada_situacao() {
        let c = Cenario::novo("cores");
        let ver = |buscar| situacao(&c.0.join("meu"), buscar).remove(0);
        assert_eq!(ver(true).cor, Cor::Verde);

        c.publicar("b.txt", "novo\n");
        assert_eq!(ver(false).cor, Cor::Verde); // sem buscar, ainda não sabe
        let antes = c.git("meu", &["rev-parse", "HEAD"]);
        let s = ver(true);
        assert_eq!((s.cor, s.atras, s.principal.as_str(), s.branch.as_str()), (Cor::Amarelo, 1, "origin/main", "main"));
        assert_eq!((c.git("meu", &["rev-parse", "HEAD"]), c.ler("b.txt")), (antes, String::new()), "conferir não mexe em nada");

        // Commits dos dois lados e mudanças sem commit: não dá para juntar por aqui.
        c.commit("meu", "meu.txt", "1\n");
        assert_eq!(ver(false).cor, Cor::Amarelo);
        c.escrever("meu.txt", "2\n");
        assert_eq!(ver(false).cor, Cor::Vermelho);

        c.git("meu", &["remote", "set-url", "origin", "../nao-existe"]);
        let s = ver(true);
        assert!(s.cor == Cor::Vermelho && s.detalhe.contains("fetch"), "{s:?}");
        c.git("meu", &["remote", "remove", "origin"]);
        assert_eq!(ver(true).cor, Cor::Cinza);
    }

    #[test]
    fn acha_e_atualiza_os_repositorios_de_dentro_da_pasta() {
        let c = Cenario::novo("dentro");
        // Uma pasta com Git próprio e três clones dentro, um deles mais fundo.
        c.git("", &["init", "-q", "-b", "main", "tudo"]);
        c.commit("tudo", "leia.txt", "1\n");
        for destino in ["tudo/api", "tudo/grupo/app", "tudo/node_modules/dep"] {
            c.git("", &["clone", "-q", "servidor", destino]);
        }
        // Um submódulo: o `.git` é um arquivo que aponta para o repositório de fora.
        std::fs::create_dir_all(c.0.join("tudo/sub")).unwrap();
        std::fs::write(c.0.join("tudo/sub/.git"), "gitdir: ../.git/modules/sub\n").unwrap();
        c.publicar("b.txt", "novo\n");

        let tudo = c.0.join("tudo");
        let s = situacao(&tudo, true);
        assert_eq!(
            s.iter().map(|x| (x.dentro.as_str(), x.cor, x.atras)).collect::<Vec<_>>(),
            [("", Cor::Cinza, 0), ("api", Cor::Amarelo, 1), ("grupo/app", Cor::Amarelo, 1)]
        );

        // Só o pedido, e só o que está na pasta aberta.
        let r = atualizar(&tudo, &[s[1].pasta.clone()], |_| {}, || false, |_| {}).unwrap();
        assert_eq!(r.iter().map(|x| (x.nome.as_str(), x.situacao)).collect::<Vec<_>>(), [("api", Situacao::Atualizado)]);
        assert_eq!(situacao(&tudo, false).iter().map(|x| x.cor).collect::<Vec<_>>(), [Cor::Cinza, Cor::Verde, Cor::Amarelo]);
        assert!(atualizar(&tudo, &[c.0.join("meu").display().to_string()], |_| {}, || false, |_| {}).is_err());
    }
}
