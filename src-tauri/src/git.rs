//! Git somente leitura.
//!
//! Regra do app: **o Git é do dev**. O app lê (branch, diff) e não escreve: sem
//! commit, sem checkout, sem stash. A exceção é o botão "Atualizar com a
//! principal", que fica à parte, em `sincronizar.rs`. (O `voltar_atras.rs` usa o Git
//! sobre um índice e objetos só do app: os do dev não mudam.) Aqui, a função `git()` só aceita os
//! subcomandos de leitura da lista `LEITURA`; qualquer outro é recusado antes
//! de rodar. Os agentes de IA também são proibidos de escrever no Git
//! (veja `equipe::PROIBIDOS`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;

use crate::erro::Resultado;
use crate::processo::sem_janela;
use crate::regra;

/// A memória é do app: nunca conta como mudança da task.
const FORA_DA_MEMORIA: &str = ":(exclude).memoria";

/// Os únicos subcomandos que o app pode rodar.
const LEITURA: &[&str] = &["rev-parse", "merge-base", "diff", "ls-files", "status", "rev-list", "for-each-ref", "cat-file"];

/// O diff da task, pronto para o prompt do Revisor e para a tela.
#[derive(Serialize, Clone, Debug, Default)]
pub struct Diff {
    /// `git diff` (cortado em `limite` caracteres).
    pub texto: String,
    /// `git diff --stat`: arquivo e linhas mudadas.
    pub estatistica: String,
    /// Arquivos novos que o Git ainda não rastreia.
    pub novos: Vec<String>,
    pub truncado: bool,
}

#[cfg(test)]
thread_local! {
    /// Quantos processos do git esta thread abriu (os testes conferem que não repete).
    pub static PROCESSOS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// O que o Git já respondeu nesta operação: (pasta, argumentos) → saída ou erro.
type Lidos = HashMap<(PathBuf, Vec<String>), Result<String, String>>;

thread_local! {
    static LIDOS: RefCell<Option<Lidos>> = const { RefCell::new(None) };
}

/// Durante `ler`, a mesma pergunta ao Git roda um processo só (abrir uma task
/// pergunta a mesma coisa para o gate, para o diff e para a tela). A memória
/// vale só dentro de `ler`: a próxima operação pergunta tudo de novo, então
/// nunca mostra um estado velho. Use só em volta de leituras.
pub fn sem_repetir<T>(ler: impl FnOnce() -> T) -> T {
    // Já dentro de outra: aproveita a de fora.
    if LIDOS.with(|l| l.borrow().is_some()) {
        return ler();
    }
    /// Esquece tudo no fim, mesmo se `ler` entrar em pânico.
    struct Esquecer;
    impl Drop for Esquecer {
        fn drop(&mut self) {
            LIDOS.with(|l| *l.borrow_mut() = None);
        }
    }
    LIDOS.with(|l| *l.borrow_mut() = Some(Lidos::new()));
    let _esquecer = Esquecer;
    ler()
}

/// Roda `git <args>` na pasta e devolve a saída. Só subcomandos de leitura.
pub(crate) fn git(pasta: &Path, args: &[&str]) -> Resultado<String> {
    if LIDOS.with(|l| l.borrow().is_none()) {
        return rodar(pasta, args);
    }
    let chave = (pasta.to_path_buf(), args.iter().map(|a| a.to_string()).collect::<Vec<_>>());
    if let Some(lido) = LIDOS.with(|l| l.borrow().as_ref().and_then(|m| m.get(&chave).cloned())) {
        return lido.map_err(|e| regra!("{e}"));
    }
    let resultado = rodar(pasta, args);
    let guardar = match &resultado {
        Ok(s) => Ok(s.clone()),
        Err(e) => Err(e.to_string()),
    };
    LIDOS.with(|l| {
        if let Some(m) = l.borrow_mut().as_mut() {
            m.insert(chave, guardar);
        }
    });
    resultado
}

fn rodar(pasta: &Path, args: &[&str]) -> Resultado<String> {
    let sub = args.first().copied().unwrap_or("");
    if !LEITURA.contains(&sub) {
        return Err(regra!("O app não roda `git {sub}`: o Git é do dev (só leitura)."));
    }
    #[cfg(test)]
    PROCESSOS.with(|n| n.set(n.get() + 1));
    let mut cmd = Command::new("git");
    cmd.args(args).current_dir(pasta);
    let saida = sem_janela(&mut cmd).output().map_err(|e| regra!("Não consegui rodar o git: {e}"))?;
    if !saida.status.success() {
        return Err(regra!("git {} falhou: {}", args.join(" "), String::from_utf8_lossy(&saida.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&saida.stdout).into_owned())
}

/// A pasta é um repositório Git?
pub fn eh_repositorio(pasta: &Path) -> bool {
    git(pasta, &["rev-parse", "--is-inside-work-tree"]).map(|s| s.trim() == "true").unwrap_or(false)
}

/// Nome da branch atual (`None` fora de um repositório).
pub fn branch_atual(pasta: &Path) -> Option<String> {
    git(pasta, &["rev-parse", "--abbrev-ref", "HEAD"]).ok().map(|s| s.trim().to_string())
}

/// A referência existe? (`refs/remotes/origin/main`, `MERGE_HEAD`…)
pub fn existe(pasta: &Path, referencia: &str) -> bool {
    git(pasta, &["rev-parse", "--verify", "--quiet", referencia]).is_ok()
}

/// A branch padrão do remoto, como ele diz (`origin/main`).
pub fn padrao_do_remoto(pasta: &Path, remoto: &str) -> Option<String> {
    let nome = git(pasta, &["rev-parse", "--abbrev-ref", &format!("{remoto}/HEAD")]).ok()?.trim().to_string();
    (!nome.is_empty() && !nome.ends_with("/HEAD")).then_some(nome)
}

/// `antigo` já faz parte de `novo`?
pub fn eh_ancestral(pasta: &Path, antigo: &str, novo: &str) -> bool {
    git(pasta, &["merge-base", "--is-ancestor", antigo, novo]).is_ok()
}

/// Quantos commits `ate` tem que `de` não tem.
pub fn commits_entre(pasta: &Path, de: &str, ate: &str) -> usize {
    git(pasta, &["rev-list", "--count", &format!("{de}..{ate}")]).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0)
}

/// Há mudanças sem commit em arquivos que o Git rastreia?
pub fn tem_mudancas(pasta: &Path) -> bool {
    // Na dúvida (o status falhou), diz que há: quem pergunta vai mexer na pasta.
    git(pasta, &["status", "--porcelain", "--untracked-files=no"]).map_or(true, |s| !s.trim().is_empty())
}

/// Os arquivos em conflito de um merge em andamento.
pub fn em_conflito(pasta: &Path) -> Vec<String> {
    git(pasta, &["diff", "--name-only", "--diff-filter=U"]).unwrap_or_default().lines().map(str::to_string).collect()
}

/// O commit em que a branch atual saiu da base. Se a base não existir (ou se
/// estivermos nela), é o HEAD: sobra o que não foi commitado.
///
/// Olha a base daqui e a dos remotos e fica com o ponto mais novo: depois de juntar
/// a `origin/main` na branch, a `main` daqui pode ter ficado para trás, e o diff
/// traria também o trabalho dos outros.
pub(crate) fn ponto_de_partida(pasta: &Path, base: &str) -> String {
    // O id, e não "HEAD": quem guarda o ponto (conferido.rs) precisa saber se ele andou.
    let atual = || git(pasta, &["rev-parse", "--verify", "--quiet", "HEAD"]).map_or_else(|_| "HEAD".into(), |s| s.trim().to_string());
    if base.trim().is_empty() {
        return atual();
    }
    let remotas = git(pasta, &["for-each-ref", "--format=%(refname)", &format!("refs/remotes/*/{base}")]).unwrap_or_default();
    std::iter::once(base)
        .chain(remotas.lines())
        .filter_map(|b| git(pasta, &["merge-base", b, "HEAD"]).ok())
        .map(|s| s.trim().to_string())
        .reduce(|a, b| if a != b && eh_ancestral(pasta, &a, &b) { b } else { a })
        .unwrap_or_else(atual)
}

/// O que a task mudou: desde o ponto em que saiu da branch base até a cópia de
/// trabalho (commitado ou não), fora a pasta `.memoria`.
pub fn diff_da_task(pasta: &Path, base: &str, limite: usize) -> Resultado<Diff> {
    if !eh_repositorio(pasta) {
        return Err(regra!("A pasta do projeto não é um repositório Git: não há diff para revisar."));
    }
    let ponto = ponto_de_partida(pasta, base);
    let texto = git(pasta, &["diff", "--no-color", &ponto, "--", ".", FORA_DA_MEMORIA])?;
    let estatistica = git(pasta, &["diff", "--stat", "--no-color", &ponto, "--", ".", FORA_DA_MEMORIA])?;
    let novos = arquivos_novos(pasta)?;

    let (texto, truncado) = cortar(&texto, limite);
    Ok(Diff { texto, estatistica, novos, truncado })
}

/// Só o `--stat` do diff da task (barato: para a tela). `""` fora do Git.
pub fn estatistica(pasta: &Path, base: &str) -> String {
    if !eh_repositorio(pasta) {
        return String::new();
    }
    let ponto = ponto_de_partida(pasta, base);
    let mut texto = git(pasta, &["diff", "--stat", "--no-color", &ponto, "--", ".", FORA_DA_MEMORIA]).unwrap_or_default();
    for arquivo in arquivos_novos(pasta).unwrap_or_default() {
        texto.push_str(&format!(" {arquivo} (novo)\n"));
    }
    texto
}

/// Os arquivos que a task mudou (commitados ou não, e os novos), fora a `.memoria`.
/// Vazio fora de um repositório.
///
/// Os nomes são relativos à `pasta`, mesmo que ela seja uma subpasta do repositório
/// (`--relative`), e crus, sem aspas nem escapes nos acentos (`-z`). Um arquivo
/// renomeado conta como dois: o que saiu e o que entrou (`--no-renames`).
pub fn arquivos_alterados(pasta: &Path, base: &str) -> Vec<String> {
    if !eh_repositorio(pasta) {
        return Vec::new();
    }
    // Sem nenhum commit ainda, todo arquivo é novo.
    arquivos_desde(pasta, &ponto_de_partida(pasta, base)).or_else(|_| arquivos_novos(pasta)).unwrap_or_default()
}

/// Os arquivos que estão na pasta de outro jeito, ou são novos, em relação ao commit
/// `ponto`. Os nomes são como em `arquivos_alterados`.
pub fn arquivos_desde(pasta: &Path, ponto: &str) -> Resultado<Vec<String>> {
    let mudados = git(pasta, &["diff", "--no-renames", "--relative", "--name-only", "-z", ponto, "--", ".", FORA_DA_MEMORIA])?;
    let mut lista = separar(&mudados);
    lista.extend(arquivos_novos(pasta)?);
    lista.sort();
    lista.dedup();
    Ok(lista)
}

/// Os arquivos que o Git ainda não rastreia (e não ignora), com o nome como em
/// `arquivos_alterados`.
pub fn arquivos_novos(pasta: &Path) -> Resultado<Vec<String>> {
    git(pasta, &["ls-files", "--others", "--exclude-standard", "-z", "--", ".", FORA_DA_MEMORIA]).map(|s| separar(&s))
}

/// Os nomes de uma saída `-z`.
fn separar(saida: &str) -> Vec<String> {
    saida.split('\0').filter(|nome| !nome.is_empty()).map(str::to_string).collect()
}

/// Os arquivos da `.memoria` que o Git rastreia (foram commitados ou adicionados
/// antes do `.memoria/.gitignore`). Vazio fora de um repositório.
pub fn arquivos_da_memoria(pasta: &Path) -> Vec<String> {
    if !eh_repositorio(pasta) {
        return Vec::new();
    }
    git(pasta, &["ls-files", "--", ".memoria"]).unwrap_or_default().lines().map(str::to_string).collect()
}

/// Corta em `limite` caracteres, sem partir um caractere acentuado ao meio.
fn cortar(texto: &str, limite: usize) -> (String, bool) {
    if texto.len() <= limite {
        return (texto.to_string(), false);
    }
    let mut fim = limite;
    while !texto.is_char_boundary(fim) {
        fim -= 1;
    }
    (texto[..fim].to_string(), true)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn recusa_subcomando_que_escreve() {
        let erro = git(Path::new("."), &["commit", "-m", "x"]).unwrap_err();
        assert!(erro.to_string().contains("só leitura"));
        assert!(git(Path::new("."), &["checkout", "main"]).is_err());
    }

    /// Os nomes servem para abrir o arquivo e para os padrões da Constituição, que
    /// partem da pasta do projeto.
    #[test]
    fn nomes_crus_relativos_ao_projeto_e_sem_esconder_o_renomeado() {
        let raiz = std::env::temp_dir().join(format!("crivo-git-nomes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let app = raiz.join("app");
        std::fs::create_dir_all(app.join("migrações")).unwrap();
        let rodar = |args: &[&str]| assert!(Command::new("git").args(["-c", "user.name=T", "-c", "user.email=t@exemplo.com"]).args(args).current_dir(&raiz).output().unwrap().status.success(), "git {args:?}");
        rodar(&["init", "-q", "-b", "main"]);
        std::fs::write(app.join("migrações/001.sql"), "create table a;\n".repeat(20)).unwrap();
        std::fs::write(raiz.join("fora.txt"), "1\n").unwrap();
        rodar(&["add", "-A"]);
        rodar(&["commit", "-q", "-m", "base"]);
        std::fs::rename(app.join("migrações/001.sql"), app.join("solto.sql")).unwrap();
        std::fs::write(raiz.join("fora.txt"), "2\n").unwrap();
        std::fs::write(app.join("nova função.txt"), "x\n").unwrap();
        rodar(&["add", "app/solto.sql"]);
        assert_eq!(arquivos_alterados(&app, "main"), ["migrações/001.sql", "nova função.txt", "solto.sql"]);
        assert_eq!(arquivos_novos(&app).unwrap(), ["nova função.txt"]);
        assert!(estatistica(&app, "main").contains(" nova função.txt (novo)"));
        std::fs::remove_dir_all(&raiz).unwrap();
    }

    #[test]
    fn corta_sem_partir_acento() {
        let (t, cortou) = cortar("aé", 2); // "é" ocupa 2 bytes: o corte recua
        assert_eq!(t, "a");
        assert!(cortou);
    }
}
