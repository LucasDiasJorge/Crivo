//! Um repositório da task, visto pelo nosso índice: o Git do dev só é lido.

use std::collections::HashSet;
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::erro::Resultado;
use crate::processo::sem_janela;
use crate::sincronizar::repositorios_dentro;
use crate::{git, regra, workspace};

/// Só estes: nenhum escreve no índice, nas branches ou no histórico do dev, porque o
/// índice e a pasta de objetos são sempre os nossos (veja `Repo::git`).
const PERMITIDOS: &[&str] = &["add", "write-tree", "read-tree", "ls-files", "diff-tree", "checkout-index", "check-ignore"];

/// Acima disto, o retrato custaria mais do que vale: arquivos novos ou mudados, em bytes.
const MAXIMO_DE_BYTES: u64 = 300 * 1024 * 1024;

pub(super) struct Repo {
    raiz: PathBuf,
    fora: Vec<String>,
    /// Onde ficam o índice e os objetos deste repositório.
    casa: PathBuf,
    objetos_do_dev: OsString,
}

impl Repo {
    pub(super) fn abrir(raiz: &Path, fora: &[String], casa: PathBuf) -> Resultado<Self> {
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
    pub(super) fn ignorados(&self) -> Resultado<Ignorados> {
        let lista = self.git("indice", &["ls-files", "-z", "--others", "--ignored", "--exclude-standard", "--directory"], b"")?;
        // A lista traz também as pastas que só têm arquivos ignorados, e um arquivo
        // novo nelas conta. Só o `check-ignore` diz se a pasta em si é ignorada.
        Ok(Ignorados(separar(&self.git("indice", &["check-ignore", "-z", "--stdin"], &lista)?).into_iter().collect()))
    }

    /// Começa do índice do dev: o que ele já conhece não é lido de novo.
    pub(super) fn copiar_indice(&self) -> Resultado<()> {
        let do_dev = git::git(&self.raiz, &["rev-parse", "--git-path", "index"])?;
        let do_dev = self.raiz.join(do_dev.trim_end_matches(['\r', '\n']));
        if do_dev.is_file() {
            std::fs::copy(do_dev, self.casa.join("indice"))?;
        }
        Ok(())
    }

    pub(super) fn conferir_tamanho(&self) -> Resultado<()> {
        let novos = self.caminhos("indice", &["ls-files", "-z", "--others", "--modified", "--exclude-standard"])?;
        let bytes: u64 = novos.iter().filter_map(|f| std::fs::symlink_metadata(self.raiz.join(f)).ok()).filter(|m| m.is_file()).map(|m| m.len()).sum();
        if bytes > MAXIMO_DE_BYTES {
            return Err(regra!("há {} MB de arquivos fora do Git em {}", bytes / 1024 / 1024, workspace::nome(&self.raiz)));
        }
        Ok(())
    }

    /// O estado de agora como uma árvore do Git.
    pub(super) fn fotografar(&self) -> Resultado<String> {
        let excluir: Vec<String> = self.fora.iter().map(|f| format!(":(exclude,top,literal){f}")).collect();
        let mut args = vec!["add", "--all", "--", ".", ":(exclude,top,glob)**/.memoria/**"];
        args.extend(excluir.iter().map(String::as_str));
        self.git("indice", &args, b"")?;
        let arvore = String::from_utf8_lossy(&self.git("indice", &["write-tree"], b"")?).trim().to_string();
        #[cfg(windows)]
        permitir_apagar(&self.casa.join("objetos"));
        Ok(arvore)
    }

    pub(super) fn diferencas(&self, a: &str, b: &str) -> Resultado<Vec<String>> {
        if a == b {
            return Ok(Vec::new());
        }
        self.caminhos("indice", &["diff-tree", "-r", "-z", "--name-only", "--no-renames", "--ignore-submodules=all", a, b])
    }

    /// Deixa `arquivos` como estão em `arvore`: apaga os que não existem nela e
    /// escreve os outros (o Git cuida de fim de linha, permissão e atalhos).
    pub(super) fn aplicar(&self, arvore: &str, arquivos: &[String]) -> Resultado<()> {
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

/// O que o Git ignorava antes da execução.
pub(super) struct Ignorados(HashSet<String>);

impl Ignorados {
    pub(super) fn tem(&self, arquivo: &str) -> bool {
        self.0.contains(arquivo) || arquivo.match_indices('/').any(|(i, _)| self.0.contains(&arquivo[..=i]))
    }
}

/// Os repositórios das pastas da task, cada um uma vez, com os que estão dentro dele.
pub(super) fn repositorios(pastas: &[PathBuf]) -> Vec<(PathBuf, Vec<String>)> {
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
