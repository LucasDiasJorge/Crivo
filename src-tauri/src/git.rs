//! Git somente leitura.
//!
//! Regra do app: **o Git é do dev**. O app lê (branch, diff) e nunca escreve:
//! sem commit, sem checkout, sem stash. A função `git()` só aceita os
//! subcomandos de leitura da lista `LEITURA`; qualquer outro é recusado antes
//! de rodar. Os funcionários de IA também são proibidos de escrever no Git
//! (veja `equipe::PROIBIDOS`).

use std::path::Path;
use std::process::Command;

use serde::Serialize;

use crate::erro::Resultado;
use crate::processo::sem_janela;
use crate::regra;

/// Os únicos subcomandos que o app pode rodar.
const LEITURA: &[&str] = &["rev-parse", "merge-base", "diff", "ls-files", "status"];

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

/// Roda `git <args>` na pasta e devolve a saída. Só subcomandos de leitura.
fn git(pasta: &Path, args: &[&str]) -> Resultado<String> {
    let sub = args.first().copied().unwrap_or("");
    if !LEITURA.contains(&sub) {
        return Err(regra!("O app não roda `git {sub}`: o Git é do dev (só leitura)."));
    }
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

/// O que a task mudou: desde o ponto em que saiu da branch base até a cópia de
/// trabalho (commitado ou não), fora a pasta `.memoria`.
pub fn diff_da_task(pasta: &Path, base: &str, limite: usize) -> Resultado<Diff> {
    if !eh_repositorio(pasta) {
        return Err(regra!("A pasta do projeto não é um repositório Git: não há diff para revisar."));
    }
    // O commit em que a branch atual saiu da base. Se a base não existir (ou se
    // estivermos nela), compara com o HEAD: sobra o que não foi commitado.
    let ponto = git(pasta, &["merge-base", base, "HEAD"]).map(|s| s.trim().to_string()).unwrap_or_else(|_| "HEAD".into());
    let fora_memoria = ":(exclude).memoria";

    let texto = git(pasta, &["diff", "--no-color", &ponto, "--", ".", fora_memoria])?;
    let estatistica = git(pasta, &["diff", "--stat", "--no-color", &ponto, "--", ".", fora_memoria])?;
    let novos = git(pasta, &["ls-files", "--others", "--exclude-standard", "--", ".", fora_memoria])?
        .lines()
        .map(str::to_string)
        .collect();

    let (texto, truncado) = cortar(&texto, limite);
    Ok(Diff { texto, estatistica, novos, truncado })
}

/// Só o `--stat` do diff da task (barato: para a tela). `""` fora do Git.
pub fn estatistica(pasta: &Path, base: &str) -> String {
    if !eh_repositorio(pasta) {
        return String::new();
    }
    let ponto = git(pasta, &["merge-base", base, "HEAD"]).map(|s| s.trim().to_string()).unwrap_or_else(|_| "HEAD".into());
    let mut texto = git(pasta, &["diff", "--stat", "--no-color", &ponto, "--", ".", ":(exclude).memoria"]).unwrap_or_default();
    let novos = git(pasta, &["ls-files", "--others", "--exclude-standard", "--", ".", ":(exclude).memoria"]).unwrap_or_default();
    for arquivo in novos.lines() {
        texto.push_str(&format!(" {arquivo} (novo)\n"));
    }
    texto
}

/// Os arquivos que a task mudou (commitados ou não, e os novos), fora a `.memoria`.
/// Vazio fora de um repositório.
pub fn arquivos_alterados(pasta: &Path, base: &str) -> Vec<String> {
    if !eh_repositorio(pasta) {
        return Vec::new();
    }
    let ponto = git(pasta, &["merge-base", base, "HEAD"]).map(|s| s.trim().to_string()).unwrap_or_else(|_| "HEAD".into());
    let fora = ":(exclude).memoria";
    let mut lista: Vec<String> = git(pasta, &["diff", "--name-only", &ponto, "--", ".", fora]).unwrap_or_default().lines().map(str::to_string).collect();
    lista.extend(git(pasta, &["ls-files", "--others", "--exclude-standard", "--", ".", fora]).unwrap_or_default().lines().map(str::to_string));
    lista.sort();
    lista.dedup();
    lista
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

    #[test]
    fn corta_sem_partir_acento() {
        let (t, cortou) = cortar("aé", 2); // "é" ocupa 2 bytes: o corte recua
        assert_eq!(t, "a");
        assert!(cortou);
    }
}
