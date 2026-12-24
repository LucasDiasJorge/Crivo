//! Voltar atrás: desfaz (e refaz) o que a última execução do Desenvolvedor mudou.
//!
//! Antes e depois de cada execução que mexe no código, o app tira um **retrato** de
//! cada repositório da task: uma árvore do Git com tudo o que não é ignorado,
//! commitado ou não. O retrato **não entra no seu Git**: usa uma cópia do índice e
//! grava os objetos em `.memoria/tasks/<id>/voltar/`. Seu índice, suas branches e o
//! seu histórico ficam como estão.
//!
//! Desfazer só toca nos arquivos que mudaram entre os dois retratos, e antes confere
//! todos: se um deles foi editado depois, ou se a branch é outra, nada acontece e o
//! app diz por quê. Refazer é o mesmo caminho, ao contrário.
//!
//! Só a última execução fica guardada. O que não dá para desfazer: arquivos
//! ignorados pelo Git, submódulos e projetos sem Git.

use std::collections::HashSet;
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

use crate::armazem;
use crate::erro::Resultado;
use crate::git;
use crate::modelo::{agora, RelatoImplementacao};
use crate::processo::sem_janela;
use crate::regra;
use crate::sincronizar::repositorios_dentro;

/// Só estes: nenhum escreve no índice, nas branches ou no histórico do dev, porque o
/// índice e a pasta de objetos são sempre os nossos (veja `Repo::git`).
const PERMITIDOS: &[&str] = &["add", "write-tree", "read-tree", "ls-files", "diff-tree", "checkout-index", "check-ignore"];

/// Acima disto, o retrato custaria mais do que vale: arquivos novos ou mudados, em bytes.
const MAXIMO_DE_BYTES: u64 = 300 * 1024 * 1024;

/// Quantos nomes de arquivo vão para a tela e para as mensagens.
const NOMES: usize = 8;

/// A última execução que mudou o código, pronta para desfazer (ou refazer).
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Ponto {
    /// A ação do Desenvolvedor (`implementar`, `corrigir_qa`…).
    pub acao: String,
    pub em: String,
    /// Já foi desfeita: agora dá para refazer.
    pub desfeito: bool,
    /// O relato do Desenvolvedor que valia antes e o que veio com a execução.
    pub relato_antes: Option<RelatoImplementacao>,
    pub relato_depois: Option<RelatoImplementacao>,
    /// A subpasta de `voltar/` com os objetos.
    pasta: String,
    repos: Vec<Guardado>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Guardado {
    raiz: PathBuf,
    branch: Option<String>,
    /// Outros repositórios dentro deste: cada um tem o seu retrato.
    fora: Vec<String>,
    antes: String,
    depois: String,
    /// O que mudou entre os dois, com o caminho a partir da raiz.
    mudou: Vec<String>,
}

/// O que a tela mostra.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Resumo {
    pub acao: String,
    pub em: String,
    pub desfeito: bool,
    pub total: usize,
    /// Os primeiros nomes.
    pub arquivos: Vec<String>,
}

impl Ponto {
    pub fn resumo(&self) -> Resumo {
        let varios = self.repos.len() > 1;
        let nomes = self.repos.iter().flat_map(|r| {
            let de = if varios { format!("{}/", crate::workspace::nome(&r.raiz)) } else { String::new() };
            r.mudou.iter().map(move |f| format!("{de}{f}"))
        });
        Resumo { acao: self.acao.clone(), em: self.em.clone(), desfeito: self.desfeito, total: self.repos.iter().map(|r| r.mudou.len()).sum(), arquivos: nomes.take(NOMES).collect() }
    }
}

// ---------------------------------------------------------------------------
// Um repositório, visto pelo nosso índice
// ---------------------------------------------------------------------------

struct Repo {
    raiz: PathBuf,
    fora: Vec<String>,
    /// Onde ficam o índice e os objetos deste repositório.
    casa: PathBuf,
    objetos_do_dev: OsString,
}

impl Repo {
    fn abrir(raiz: &Path, fora: &[String], casa: PathBuf) -> Resultado<Self> {
        let objetos = git::git(raiz, &["rev-parse", "--git-path", "objects"])?;
        // O caminho vem relativo à pasta em que o git rodou.
        let objetos_do_dev = raiz.join(objetos.trim_end_matches(['\r', '\n'])).into_os_string();
        std::fs::create_dir_all(casa.join("objetos"))?;
        Ok(Repo { raiz: raiz.to_path_buf(), fora: fora.to_vec(), casa, objetos_do_dev })
    }

    fn git(&self, indice: &str, args: &[&str], entrada: &[u8]) -> Resultado<Vec<u8>> {
        if !PERMITIDOS.contains(&args[0]) {
            return Err(regra!("O app não roda `git {}` aqui.", args[0]));
        }
        let mut cmd = Command::new("git");
        // Sem hooks nem monitor de arquivos: nada do dev roda por causa do retrato.
        cmd.arg("-c").arg({
            let mut s = OsString::from("core.hooksPath=");
            s.push(self.casa.join("sem-hooks"));
            s
        });
        cmd.args(["-c", "core.fsmonitor=false", "-c", "core.longpaths=true", "-c", "core.safecrlf=false"])
            .args(args)
            .current_dir(&self.raiz)
            .env("GIT_INDEX_FILE", self.casa.join(indice))
            .env("GIT_OBJECT_DIRECTORY", self.casa.join("objetos"))
            .env("GIT_ALTERNATE_OBJECT_DIRECTORIES", &self.objetos_do_dev)
            .env("GIT_OPTIONAL_LOCKS", "0")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut filho = sem_janela(&mut cmd).spawn().map_err(|e| regra!("Não consegui rodar o git: {e}"))?;
        // A lista vai por outra thread: o git pode responder antes de ler tudo, e com
        // os dois lados esperando ninguém andaria.
        let escrita = filho.stdin.take();
        let saida = std::thread::scope(|s| {
            // Se o git desistir no meio da leitura, o motivo está no stderr.
            s.spawn(move || escrita.map(|mut e| e.write_all(entrada)));
            filho.wait_with_output()
        })?;
        // `check-ignore` sai com 1 quando nenhum da lista é ignorado.
        let nenhum_ignorado = args[0] == "check-ignore" && saida.status.code() == Some(1);
        if !saida.status.success() && !nenhum_ignorado {
            return Err(regra!("git {} falhou: {}", args[0], String::from_utf8_lossy(&saida.stderr).trim()));
        }
        Ok(saida.stdout)
    }

    fn caminhos(&self, indice: &str, args: &[&str]) -> Resultado<Vec<String>> {
        Ok(separar(&self.git(indice, args, b"")?))
    }

    /// O que o Git ignora aqui: arquivos, e pastas inteiras com `/` no fim.
    fn ignorados(&self) -> Resultado<Ignorados> {
        let lista = self.git("indice", &["ls-files", "-z", "--others", "--ignored", "--exclude-standard", "--directory"], b"")?;
        // A lista traz também as pastas que só têm arquivos ignorados, e um arquivo
        // novo nelas conta. Só o `check-ignore` diz se a pasta em si é ignorada.
        Ok(Ignorados(separar(&self.git("indice", &["check-ignore", "-z", "--stdin"], &lista)?).into_iter().collect()))
    }

    /// Começa do índice do dev: o que ele já conhece não é lido de novo.
    fn copiar_indice(&self) -> Resultado<()> {
        let do_dev = git::git(&self.raiz, &["rev-parse", "--git-path", "index"])?;
        let do_dev = self.raiz.join(do_dev.trim_end_matches(['\r', '\n']));
        if do_dev.is_file() {
            std::fs::copy(do_dev, self.casa.join("indice"))?;
        }
        Ok(())
    }

    fn conferir_tamanho(&self) -> Resultado<()> {
        let novos = self.caminhos("indice", &["ls-files", "-z", "--others", "--modified", "--exclude-standard"])?;
        let bytes: u64 = novos.iter().filter_map(|f| std::fs::symlink_metadata(self.raiz.join(f)).ok()).filter(|m| m.is_file()).map(|m| m.len()).sum();
        if bytes > MAXIMO_DE_BYTES {
            return Err(regra!("há {} MB de arquivos fora do Git em {}", bytes / 1024 / 1024, crate::workspace::nome(&self.raiz)));
        }
        Ok(())
    }

    /// O estado de agora como uma árvore do Git.
    fn fotografar(&self) -> Resultado<String> {
        let excluir: Vec<String> = self.fora.iter().map(|f| format!(":(exclude,top,literal){f}")).collect();
        let mut args = vec!["add", "--all", "--", ".", ":(exclude,top,glob)**/.memoria/**"];
        args.extend(excluir.iter().map(String::as_str));
        self.git("indice", &args, b"")?;
        let arvore = String::from_utf8_lossy(&self.git("indice", &["write-tree"], b"")?).trim().to_string();
        #[cfg(windows)]
        permitir_apagar(&self.casa.join("objetos"));
        Ok(arvore)
    }

    fn diferencas(&self, a: &str, b: &str) -> Resultado<Vec<String>> {
        if a == b {
            return Ok(Vec::new());
        }
        self.caminhos("indice", &["diff-tree", "-r", "-z", "--name-only", "--no-renames", "--ignore-submodules=all", a, b])
    }

    /// Deixa `arquivos` como estão em `arvore`: apaga os que não existem nela e
    /// escreve os outros (o Git cuida de fim de linha, permissão e atalhos).
    fn aplicar(&self, arvore: &str, arquivos: &[String]) -> Resultado<()> {
        self.git("indice-da-volta", &["read-tree", arvore], b"")?;
        let existem: HashSet<String> = self.caminhos("indice-da-volta", &["ls-files", "-z"])?.into_iter().collect();
        let (voltam, saem): (Vec<&String>, Vec<&String>) = arquivos.iter().partition(|f| existem.contains(*f));
        for f in saem {
            let caminho = self.raiz.join(f);
            if !std::fs::symlink_metadata(&caminho).is_ok_and(|m| !m.is_dir()) {
                continue; // já não está lá (ou o nome agora é de uma pasta)
            }
            std::fs::remove_file(&caminho).map_err(|e| regra!("Não consegui apagar {f}: {e}"))?;
            // As pastas que ficaram vazias saem também (`remove_dir` recusa as outras).
            for pasta in caminho.ancestors().skip(1).take_while(|p| *p != self.raiz) {
                if std::fs::remove_dir(pasta).is_err() {
                    break;
                }
            }
        }
        if voltam.is_empty() {
            return Ok(());
        }
        // O `--force` do Git tira do caminho o que estiver no lugar de um arquivo. Aqui
        // só sobrou o que não é da execução (um arquivo ignorado, um seu): não se apaga.
        for f in &voltam {
            let caminho = self.raiz.join(f);
            let no_lugar = |p: &Path| std::fs::symlink_metadata(p).ok();
            if no_lugar(&caminho).is_some_and(|m| m.is_dir()) || caminho.ancestors().skip(1).take_while(|p| *p != self.raiz).any(|p| no_lugar(p).is_some_and(|m| !m.is_dir())) {
                return Err(regra!("há outra coisa no lugar de {f}"));
            }
        }
        let lista: Vec<u8> = voltam.iter().flat_map(|f| f.bytes().chain([0])).collect();
        self.git("indice-da-volta", &["checkout-index", "--force", "-z", "--stdin"], &lista)?;
        Ok(())
    }
}

/// Uma lista de caminhos separados por `\0`.
fn separar(saida: &[u8]) -> Vec<String> {
    saida.split(|b| *b == 0).filter(|p| !p.is_empty()).map(|p| String::from_utf8_lossy(p).into_owned()).collect()
}

/// O Git grava os objetos como somente leitura, e o Windows não apaga esses (a pasta
/// some quando a task é excluída ou quando vem outra execução).
#[cfg(windows)]
fn permitir_apagar(objetos: &Path) {
    for pasta in std::fs::read_dir(objetos).into_iter().flatten().flatten() {
        for arquivo in std::fs::read_dir(pasta.path()).into_iter().flatten().flatten() {
            if let Ok(m) = arquivo.metadata() {
                let mut p = m.permissions();
                if p.readonly() {
                    #[allow(clippy::permissions_set_readonly_false)]
                    p.set_readonly(false);
                    let _ = std::fs::set_permissions(arquivo.path(), p);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Guardar
// ---------------------------------------------------------------------------

fn pasta(projeto: &Path, id: &str) -> Resultado<PathBuf> {
    Ok(armazem::pasta_task(projeto, id)?.join("voltar"))
}

/// O retrato de antes, esperando a execução terminar.
pub struct Antes {
    casa: PathBuf,
    nome: String,
    repos: Vec<(Repo, Guardado, Ignorados)>,
}

/// O que o Git ignorava antes da execução.
struct Ignorados(HashSet<String>);

impl Ignorados {
    fn tem(&self, arquivo: &str) -> bool {
        self.0.contains(arquivo) || arquivo.match_indices('/').any(|(i, _)| self.0.contains(&arquivo[..=i]))
    }
}

/// Os repositórios das pastas da task, cada um uma vez, com os que estão dentro dele.
fn repositorios(pastas: &[PathBuf]) -> Vec<(PathBuf, Vec<String>)> {
    let mut raizes: Vec<PathBuf> = Vec::new();
    let mut vistos = HashSet::new();
    for p in pastas {
        let dela = git::git(p, &["rev-parse", "--show-toplevel"]).ok().map(|s| PathBuf::from(s.trim_end_matches(['\r', '\n'])));
        for raiz in dela.into_iter().chain(repositorios_dentro(p)) {
            if vistos.insert(raiz.canonicalize().unwrap_or_else(|_| raiz.clone())) {
                raizes.push(raiz);
            }
        }
    }
    let reais: Vec<PathBuf> = raizes.iter().map(|r| r.canonicalize().unwrap_or_else(|_| r.clone())).collect();
    raizes
        .into_iter()
        .zip(&reais)
        .map(|(raiz, real)| {
            let dentro = reais.iter().filter(|r| *r != real).filter_map(|r| r.strip_prefix(real).ok()).map(|r| r.to_string_lossy().replace('\\', "/")).collect();
            (raiz, dentro)
        })
        .collect()
}

/// Tira o retrato de antes. `None` se nenhuma pasta tem Git. O ponto anterior
/// continua valendo até esta execução mudar alguma coisa.
pub fn antes(projeto: &Path, id: &str, pastas: &[PathBuf]) -> Resultado<Option<Antes>> {
    let achados = repositorios(pastas);
    if achados.is_empty() {
        return Ok(None);
    }
    let nome = format!("{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis());
    let casa = pasta(projeto, id)?.join(&nome);
    let tirar = || -> Resultado<Vec<(Repo, Guardado, Ignorados)>> {
        achados
            .into_iter()
            .enumerate()
            .map(|(i, (raiz, fora))| {
                let repo = Repo::abrir(&raiz, &fora, casa.join(i.to_string()))?;
                repo.copiar_indice()?;
                repo.conferir_tamanho()?;
                let ignorados = repo.ignorados()?;
                let antes = repo.fotografar()?;
                let guardado = Guardado { branch: git::branch_atual(&raiz), raiz, fora, antes, depois: String::new(), mudou: Vec::new() };
                Ok((repo, guardado, ignorados))
            })
            .collect()
    };
    match tirar() {
        Ok(repos) => Ok(Some(Antes { casa, nome, repos })),
        Err(e) => {
            // A execução vai mudar o código sem retrato: o ponto antigo já não serve.
            esquecer(projeto, id);
            Err(e)
        }
    }
}

impl Antes {
    /// Tira o retrato de depois e guarda o ponto. Se nada mudou, fica o anterior.
    pub fn guardar(self, projeto: &Path, id: &str, acao: &str, relato_antes: Option<RelatoImplementacao>, relato_depois: Option<RelatoImplementacao>) -> Resultado<()> {
        let Antes { casa, nome, repos } = self;
        let mudados = repos
            .into_iter()
            .map(|(repo, mut g, ignorados)| {
                g.depois = repo.fotografar()?;
                g.mudou = repo.diferencas(&g.antes, &g.depois)?;
                // Já existia e era ignorado: só apareceu porque o .gitignore mudou.
                g.mudou.retain(|f| !ignorados.tem(f));
                Ok(g)
            })
            .collect::<Resultado<Vec<Guardado>>>();
        let repos: Vec<Guardado> = match mudados {
            Ok(r) => r,
            Err(e) => {
                esquecer(projeto, id);
                return Err(e);
            }
        };
        if repos.iter().all(|r| r.mudou.is_empty()) {
            let _ = std::fs::remove_dir_all(casa);
            return Ok(());
        }
        // A posição na lista é a pasta dos objetos: ficam todos, mesmo os sem mudança.
        gravar(projeto, id, &Ponto { acao: acao.into(), em: agora(), desfeito: false, relato_antes, relato_depois, pasta: nome.clone(), repos })?;
        // Só a última execução fica.
        for e in std::fs::read_dir(pasta(projeto, id)?).into_iter().flatten().flatten() {
            if e.file_type().is_ok_and(|t| t.is_dir()) && e.file_name().to_string_lossy() != nome {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
        Ok(())
    }
}

fn arquivo(projeto: &Path, id: &str) -> Resultado<PathBuf> {
    Ok(pasta(projeto, id)?.join("ponto.json"))
}

fn gravar(projeto: &Path, id: &str, ponto: &Ponto) -> Resultado<()> {
    armazem::gravar(&arquivo(projeto, id)?, &serde_json::to_string_pretty(ponto)?)
}

/// O ponto guardado, se houver.
pub fn ler(projeto: &Path, id: &str) -> Option<Ponto> {
    serde_json::from_str(&armazem::ler_ou_vazio(&arquivo(projeto, id).ok()?)).ok()
}

/// Apaga o ponto (a task terminou, ou ele não vale mais).
pub fn esquecer(projeto: &Path, id: &str) {
    if let Ok(p) = pasta(projeto, id) {
        let _ = std::fs::remove_dir_all(p);
    }
}

// ---------------------------------------------------------------------------
// Desfazer e refazer
// ---------------------------------------------------------------------------

/// Desfaz a última execução (ou refaz, se ela foi desfeita). Ou muda tudo, ou nada.
pub fn trocar(projeto: &Path, id: &str, refazer: bool) -> Resultado<Ponto> {
    let mut ponto = ler(projeto, id).ok_or_else(|| regra!("Não há execução para desfazer."))?;
    if ponto.desfeito != refazer {
        return Err(if refazer { regra!("A última execução não foi desfeita.") } else { regra!("A última execução já foi desfeita.") });
    }
    let casa = pasta(projeto, id)?.join(&ponto.pasta);
    let lados = |g: &Guardado| if refazer { (g.antes.clone(), g.depois.clone()) } else { (g.depois.clone(), g.antes.clone()) };

    // Primeiro confere todos, sem mudar nada.
    let mut repos = Vec::new();
    let mut editados = Vec::new();
    for (i, g) in ponto.repos.iter().enumerate().filter(|(_, g)| !g.mudou.is_empty()) {
        let nome = crate::workspace::nome(&g.raiz);
        if !g.raiz.is_dir() {
            return Err(regra!("A pasta não existe mais: {}", g.raiz.display()));
        }
        let branch = git::branch_atual(&g.raiz);
        if branch != g.branch {
            return Err(regra!("{nome} está na branch {}, e a execução foi na {}. Volte para ela antes.", branch.unwrap_or_default(), g.branch.clone().unwrap_or_default()));
        }
        let repo = Repo::abrir(&g.raiz, &g.fora, casa.join(i.to_string()))?;
        let (de, para) = lados(g);
        let atual = repo.fotografar()?;
        // Editado = não está como a execução deixou, nem já como vai ficar (o resto
        // de uma tentativa que parou no meio).
        let (mudou_de, mudou_para): (HashSet<String>, HashSet<String>) = (repo.diferencas(&de, &atual)?.into_iter().collect(), repo.diferencas(&para, &atual)?.into_iter().collect());
        editados.extend(g.mudou.iter().filter(|f| mudou_de.contains(*f) && mudou_para.contains(*f)).cloned());
        repos.push((repo, g));
    }
    if !editados.is_empty() {
        let resto = editados.len().saturating_sub(NOMES);
        editados.truncate(NOMES);
        let mais = if resto > 0 { format!(" (+{resto})") } else { String::new() };
        return Err(regra!("Nada foi mudado: estes arquivos foram editados depois da execução, e a edição se perderia: {}{mais}.", editados.join(", ")));
    }

    for (n, (repo, g)) in repos.iter().enumerate() {
        if let Err(e) = repo.aplicar(&lados(g).1, &g.mudou) {
            // Volta ao que estava, para não ficar pela metade.
            for (repo, g) in repos[..=n].iter().rev() {
                let _ = repo.aplicar(&lados(g).0, &g.mudou);
            }
            return Err(regra!("Não consegui terminar, e o código voltou ao que estava: {e}"));
        }
    }
    drop(repos);
    ponto.desfeito = !refazer;
    gravar(projeto, id, &ponto)?;
    Ok(ponto)
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Um repositório com um commit e uma task, numa pasta temporária.
    struct Cenario(PathBuf);

    impl Cenario {
        fn novo(nome: &str) -> Self {
            let raiz = std::env::temp_dir().join(format!("tfl-voltar-{nome}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&raiz);
            let c = Cenario(raiz);
            c.iniciar("p");
            c.escrever("p/.gitignore", "node_modules/\n.env\n");
            c.escrever("p/a.txt", "a\n");
            c.escrever("p/b.txt", "b\n");
            c.git("p", &["add", "."]);
            c.git("p", &["commit", "-q", "-m", "1"]);
            crate::projeto::preparar(&c.p(), false).unwrap();
            c
        }
        fn p(&self) -> PathBuf {
            self.0.join("p")
        }
        fn iniciar(&self, dir: &str) {
            std::fs::create_dir_all(self.0.join(dir)).unwrap();
            self.git(dir, &["init", "-q", "-b", "main"]);
        }
        fn git(&self, dir: &str, args: &[&str]) -> String {
            let s = Command::new("git").args(["-c", "user.name=T", "-c", "user.email=t@exemplo.com"]).args(args).current_dir(self.0.join(dir)).output().expect("git instalado");
            assert!(s.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&s.stderr));
            String::from_utf8_lossy(&s.stdout).trim().to_string()
        }
        fn escrever(&self, arquivo: &str, texto: &str) {
            let caminho = self.0.join(arquivo);
            std::fs::create_dir_all(caminho.parent().unwrap()).unwrap();
            std::fs::write(caminho, texto).unwrap();
        }
        fn ler(&self, arquivo: &str) -> Option<String> {
            std::fs::read_to_string(self.0.join(arquivo)).ok().map(|t| t.replace("\r\n", "\n"))
        }
        fn apagar(&self, arquivo: &str) {
            std::fs::remove_file(self.0.join(arquivo)).unwrap();
        }
        /// "Roda o Desenvolvedor": o que `mexer` faz entre os dois retratos.
        fn executar(&self, mexer: impl FnOnce()) {
            let retrato = antes(&self.p(), "001-t", &[self.p()]).unwrap().unwrap();
            mexer();
            retrato.guardar(&self.p(), "001-t", "implementar", None, Some(RelatoImplementacao::default())).unwrap();
        }
        fn trocar(&self, refazer: bool) -> Resultado<Ponto> {
            trocar(&self.p(), "001-t", refazer)
        }
        fn resumo(&self) -> Option<Resumo> {
            super::ler(&self.p(), "001-t").map(|p| p.resumo())
        }
    }
    impl Drop for Cenario {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn desfaz_e_refaz_tudo_o_que_a_execucao_mudou_e_so_isso() {
        let c = Cenario::novo("ida-e-volta");
        // O seu trabalho sem commit, preparado e solto: volta exatamente a isto.
        c.escrever("p/a.txt", "a\nmeu, preparado\n");
        c.git("p", &["add", "a.txt"]);
        c.escrever("p/a.txt", "a\nmeu, preparado\nmeu, solto\n");
        c.escrever("p/meu-novo.txt", "meu\n");
        let (indice, objetos) = (c.git("p", &["ls-files", "-s"]), c.git("p", &["count-objects"]));

        c.executar(|| {
            c.escrever("p/a.txt", "do agente\n");
            c.escrever("p/meu-novo.txt", "do agente\n");
            c.apagar("p/b.txt");
            c.escrever("p/src/nova/x.ts", "x\n");
            c.escrever("p/node_modules/z.js", "ignorado\n");
        });
        let r = c.resumo().unwrap();
        assert_eq!((r.total, r.desfeito, r.acao.as_str()), (4, false, "implementar"));
        assert_eq!(r.arquivos, ["a.txt", "b.txt", "meu-novo.txt", "src/nova/x.ts"]);
        // Você mexe em outro arquivo: não atrapalha, e fica.
        c.escrever("p/outro.txt", "depois\n");

        assert!(c.trocar(false).unwrap().desfeito);
        assert_eq!(c.ler("p/a.txt").unwrap(), "a\nmeu, preparado\nmeu, solto\n");
        assert_eq!((c.ler("p/b.txt").unwrap(), c.ler("p/meu-novo.txt").unwrap()), ("b\n".into(), "meu\n".into()));
        assert!(!c.p().join("src").exists(), "as pastas que ficaram vazias saem");
        assert_eq!((c.ler("p/outro.txt").unwrap(), c.ler("p/node_modules/z.js").unwrap()), ("depois\n".into(), "ignorado\n".into()));
        assert!(c.trocar(false).is_err(), "já foi desfeita");

        assert!(!c.trocar(true).unwrap().desfeito);
        assert_eq!((c.ler("p/a.txt").unwrap(), c.ler("p/b.txt"), c.ler("p/src/nova/x.ts").unwrap()), ("do agente\n".into(), None, "x\n".into()));
        // O seu Git não viu nada: o índice é o mesmo e nenhum objeto entrou.
        assert_eq!((c.git("p", &["ls-files", "-s"]), c.git("p", &["count-objects"])), (indice, objetos));
    }

    #[test]
    fn se_voce_editou_depois_nada_muda() {
        let c = Cenario::novo("editado");
        c.executar(|| {
            c.escrever("p/a.txt", "do agente\n");
            c.escrever("p/b.txt", "do agente\n");
        });
        c.escrever("p/b.txt", "do agente, e meu\n");
        let erro = c.trocar(false).unwrap_err().to_string();
        assert!(erro.contains("b.txt") && !erro.contains("a.txt"), "{erro}");
        assert_eq!((c.ler("p/a.txt").unwrap(), c.ler("p/b.txt").unwrap()), ("do agente\n".into(), "do agente, e meu\n".into()));

        // Em outra branch também não.
        c.escrever("p/b.txt", "do agente\n");
        c.git("p", &["checkout", "-q", "-b", "outra"]);
        assert!(c.trocar(false).unwrap_err().to_string().contains("outra"));
        c.git("p", &["checkout", "-q", "main"]);
        c.trocar(false).unwrap();
        assert_eq!(c.ler("p/a.txt").unwrap(), "a\n");
    }

    #[test]
    fn o_que_era_ignorado_nunca_e_apagado() {
        let c = Cenario::novo("ignorado");
        c.escrever("p/.env", "SENHA=1\n");
        c.escrever("p/so-ignorados/node_modules/m.js", "m\n");
        c.executar(|| {
            // Sem a regra, o .env passa a aparecer como arquivo novo.
            c.escrever("p/.gitignore", "*.log\n");
            c.escrever("p/so-ignorados/novo.ts", "n\n");
        });
        assert_eq!(c.resumo().unwrap().arquivos, [".gitignore", "so-ignorados/novo.ts"]);
        c.trocar(false).unwrap();
        assert_eq!(c.ler("p/.env").unwrap(), "SENHA=1\n");
        assert_eq!(c.ler("p/so-ignorados/node_modules/m.js").unwrap(), "m\n");
        assert!(c.ler("p/so-ignorados/novo.ts").is_none());
    }

    #[test]
    fn cada_repositorio_volta_no_seu_e_o_ponto_velho_sai() {
        let c = Cenario::novo("varios");
        c.iniciar("p/servico"); // um repositório dentro do outro, ainda sem commit
        c.escrever("p/servico/s.txt", "s\n");
        c.executar(|| c.escrever("p/a.txt", "primeira\n"));
        c.executar(|| {
            c.escrever("p/a.txt", "segunda\n");
            c.escrever("p/servico/s.txt", "segunda\n");
        });
        assert_eq!(c.resumo().unwrap().arquivos, ["p/a.txt", "servico/s.txt"]);
        let voltar = pasta(&c.p(), "001-t").unwrap();
        assert_eq!(std::fs::read_dir(&voltar).unwrap().count(), 2, "o ponto.json e uma pasta só");
        // Uma execução que não muda nada deixa o ponto como estava.
        c.executar(|| {});
        assert_eq!((c.resumo().unwrap().total, std::fs::read_dir(&voltar).unwrap().count()), (2, 2));

        c.trocar(false).unwrap();
        assert_eq!((c.ler("p/a.txt").unwrap(), c.ler("p/servico/s.txt").unwrap()), ("primeira\n".into(), "s\n".into()));
        esquecer(&c.p(), "001-t");
        assert!(c.resumo().is_none() && c.trocar(true).is_err());
    }

    #[test]
    fn arquivo_que_virou_pasta_e_atalho_voltam() {
        let c = Cenario::novo("tipos");
        c.executar(|| {
            c.apagar("p/a.txt");
            c.escrever("p/a.txt/dentro.txt", "d\n");
        });
        c.trocar(false).unwrap();
        assert_eq!(c.ler("p/a.txt").unwrap(), "a\n");
        c.trocar(true).unwrap();
        assert_eq!(c.ler("p/a.txt/dentro.txt").unwrap(), "d\n");
    }

    #[test]
    fn se_parar_no_meio_volta_ao_que_estava() {
        let c = Cenario::novo("meio");
        c.escrever("p/pasta/x.txt", "x\n");
        c.executar(|| {
            c.escrever("p/novo.txt", "n\n");
            c.apagar("p/a.txt");
            c.escrever("p/a.txt/dentro.txt", "d\n");
            c.apagar("p/pasta/x.txt");
        });
        // Um arquivo ignorado dentro da pasta que tomou o lugar de a.txt.
        c.escrever("p/a.txt/.env", "SENHA=1\n");
        assert!(c.trocar(false).unwrap_err().to_string().contains("a.txt"));
        assert_eq!((c.ler("p/novo.txt").unwrap(), c.ler("p/a.txt/dentro.txt").unwrap(), c.ler("p/a.txt/.env").unwrap()), ("n\n".into(), "d\n".into(), "SENHA=1\n".into()));
        c.apagar("p/a.txt/.env");

        // E um arquivo seu no lugar da pasta que voltaria.
        std::fs::remove_dir(c.p().join("pasta")).unwrap();
        c.escrever("p/pasta", "meu\n");
        assert!(c.trocar(false).is_err());
        assert_eq!(c.ler("p/pasta").unwrap(), "meu\n");
        c.apagar("p/pasta");
        c.trocar(false).unwrap();
        assert_eq!((c.ler("p/a.txt").unwrap(), c.ler("p/pasta/x.txt").unwrap(), c.ler("p/novo.txt")), ("a\n".into(), "x\n".into(), None));
    }

    #[test]
    fn sem_git_nao_ha_ponto() {
        let c = Cenario::novo("sem-git");
        let solta = c.0.join("solta");
        std::fs::create_dir_all(&solta).unwrap();
        assert!(antes(&c.p(), "001-t", &[solta]).unwrap().is_none());
    }
}
