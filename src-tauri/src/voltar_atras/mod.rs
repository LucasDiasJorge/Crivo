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
//! Da última execução fica tudo, para desfazer e refazer. Das outras fica só o **início**:
//! como estava cada arquivo antes de o Desenvolvedor tocar nele pela primeira vez. É para
//! lá que "Reiniciar" pode devolver o código (`voltar_ao_inicio`), e dali sai também
//! quais arquivos são dele na lista "Mudanças no código".
//!
//! O que não dá para desfazer: arquivos ignorados pelo Git, submódulos e projetos sem Git.

mod inicio;
mod repo;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::erro::{Erro, Resultado};
use crate::modelo::{agora, RelatoImplementacao};
use crate::{armazem, git, regra, workspace};

pub use inicio::{desfazer_volta_ao_inicio, inicio, mudados_pelo_agente, voltar_ao_inicio};
use repo::{repositorios, Ignorados, Repo};

/// Quantos nomes de arquivo vão para a tela e para as mensagens.
const NOMES: usize = 8;

/// A `acao` do ponto que "Reiniciar" deixa: desfazê-lo traz o código de volta.
pub const REINICIAR: &str = "reiniciar";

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
        let (total, arquivos) = nomes(self.repos.iter());
        Resumo { acao: self.acao.clone(), em: self.em.clone(), desfeito: self.desfeito, total, arquivos }
    }
}

/// Quantos arquivos mudaram e os primeiros nomes (com o do repositório, se há mais de um).
fn nomes<'a>(repos: impl Iterator<Item = &'a Guardado> + Clone) -> (usize, Vec<String>) {
    let varios = repos.clone().map(|r| &r.raiz).collect::<HashSet<_>>().len() > 1;
    let total = repos.clone().map(|r| r.mudou.len()).sum();
    let nomes = repos.flat_map(|r| {
        let de = if varios { format!("{}/", workspace::nome(&r.raiz)) } else { String::new() };
        r.mudou.iter().map(move |f| format!("{de}{f}"))
    });
    (total, nomes.take(NOMES).collect())
}

fn pasta(projeto: &Path, id: &str) -> Resultado<PathBuf> {
    Ok(armazem::pasta_task(projeto, id)?.join("voltar"))
}

/// O retrato de antes, esperando a execução terminar.
pub struct Antes {
    casa: PathBuf,
    nome: String,
    repos: Vec<(Repo, Guardado, Ignorados)>,
}

/// Tira o retrato de antes. `None` se nenhuma pasta tem Git. O ponto anterior
/// continua valendo até esta execução mudar alguma coisa.
pub fn antes(projeto: &Path, id: &str, pastas: &[PathBuf]) -> Resultado<Option<Antes>> {
    retratar(projeto, id, pastas).inspect_err(|_| {
        // A execução vai mudar o código sem retrato: o ponto antigo já não serve.
        esquecer(projeto, id);
    })
}

fn retratar(projeto: &Path, id: &str, pastas: &[PathBuf]) -> Resultado<Option<Antes>> {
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
            let _ = std::fs::remove_dir_all(&casa);
            Err(e)
        }
    }
}

impl Antes {
    /// Tira o retrato de depois e guarda o ponto. Se nada mudou, fica o anterior.
    /// `primeira`: o Desenvolvedor ainda não tinha mexido no código desta task.
    /// Devolve os nomes do que mudou (os primeiros).
    pub fn guardar(self, projeto: &Path, id: &str, acao: &str, relato_antes: Option<RelatoImplementacao>, relato_depois: Option<RelatoImplementacao>, primeira: bool) -> Resultado<Vec<String>> {
        let Antes { casa, nome, repos } = self;
        let mudados: Resultado<Vec<Guardado>> = repos
            .into_iter()
            .map(|(repo, mut g, ignorados)| {
                g.depois = repo.fotografar()?;
                g.mudou = repo.diferencas(&g.antes, &g.depois)?;
                // Já existia e era ignorado: só apareceu porque o .gitignore mudou.
                g.mudou.retain(|f| !ignorados.tem(f));
                Ok(g)
            })
            .collect();
        let repos = mudados.inspect_err(|_| esquecer(projeto, id))?;
        if repos.iter().all(|r| r.mudou.is_empty()) {
            let _ = std::fs::remove_dir_all(casa);
            return Ok(Vec::new());
        }
        let mut usados = inicio::acrescentar(projeto, id, &nome, &repos, primeira)?;
        let (_, arquivos) = nomes(repos.iter());
        // A posição na lista é a pasta dos objetos: ficam todos, mesmo os sem mudança.
        gravar(projeto, id, &Ponto { acao: acao.into(), em: agora(), desfeito: false, relato_antes, relato_depois, pasta: nome.clone(), repos })?;
        usados.insert(nome);
        limpar(projeto, id, &usados)?;
        Ok(arquivos)
    }

    /// Volta ao retrato de antes, arquivo por arquivo (algo falhou no meio).
    fn devolver(&self) {
        for (repo, g, _) in &self.repos {
            if let Ok(mudou) = repo.fotografar().and_then(|agora| repo.diferencas(&g.antes, &agora)) {
                let _ = repo.aplicar(&g.antes, &mudou);
            }
        }
    }
}

/// Ficam só os retratos `usados`: o da última execução e os do início.
fn limpar(projeto: &Path, id: &str, usados: &HashSet<String>) -> Resultado<()> {
    for e in std::fs::read_dir(pasta(projeto, id)?)?.flatten() {
        if e.file_type().is_ok_and(|t| t.is_dir()) && !usados.contains(e.file_name().to_string_lossy().as_ref()) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
    Ok(())
}

/// A pasta existe, na mesma branch da execução?
fn conferir_lugar(g: &Guardado) -> Resultado<()> {
    if !g.raiz.is_dir() {
        return Err(regra!("A pasta não existe mais: {}", g.raiz.display()));
    }
    let branch = git::branch_atual(&g.raiz);
    if branch != g.branch {
        let nome = workspace::nome(&g.raiz);
        return Err(regra!("{nome} está na branch {}, e a execução foi na {}. Volte para ela antes.", branch.unwrap_or_default(), g.branch.clone().unwrap_or_default()));
    }
    Ok(())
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

/// Desfaz a última execução (ou refaz, se ela foi desfeita). Ou muda tudo, ou nada.
pub fn trocar(projeto: &Path, id: &str, refazer: bool) -> Resultado<Ponto> {
    let mut ponto = ler(projeto, id).ok_or_else(|| regra!("Não há execução para desfazer."))?;
    if ponto.desfeito != refazer {
        return Err(if refazer { regra!("A última execução não foi desfeita.") } else { regra!("A última execução já foi desfeita.") });
    }
    let casa = pasta(projeto, id)?.join(&ponto.pasta);
    // De onde o código sai e para onde vai.
    fn lados(g: &Guardado, refazer: bool) -> (&str, &str) {
        if refazer { (&g.antes, &g.depois) } else { (&g.depois, &g.antes) }
    }

    // Primeiro confere todos, sem mudar nada.
    let mut repos = Vec::new();
    let mut editados = Vec::new();
    for (i, g) in ponto.repos.iter().enumerate().filter(|(_, g)| !g.mudou.is_empty()) {
        conferir_lugar(g)?;
        let repo = Repo::abrir(&g.raiz, &g.fora, casa.join(i.to_string()))?;
        let (de, para) = lados(g, refazer);
        let atual = repo.fotografar()?;
        // Editado = não está como a execução deixou, nem já como vai ficar (o resto
        // de uma tentativa que parou no meio).
        let (mudou_de, mudou_para) = (repo.diferencas(de, &atual)?, repo.diferencas(para, &atual)?);
        editados.extend(g.mudou.iter().filter(|f| mudou_de.contains(f) && mudou_para.contains(f)));
        repos.push((repo, g));
    }
    recusar_editados(&editados)?;

    for (n, (repo, g)) in repos.iter().enumerate() {
        if let Err(e) = repo.aplicar(lados(g, refazer).1, &g.mudou) {
            // Volta ao que estava, para não ficar pela metade.
            for (repo, g) in repos[..=n].iter().rev() {
                let _ = repo.aplicar(lados(g, refazer).0, &g.mudou);
            }
            return Err(nao_terminou(e));
        }
    }
    drop((repos, editados));
    ponto.desfeito = !refazer;
    gravar(projeto, id, &ponto)?;
    Ok(ponto)
}

fn recusar_editados(editados: &[&String]) -> Resultado<()> {
    if editados.is_empty() {
        return Ok(());
    }
    let nomes = editados.iter().take(NOMES).map(|f| f.as_str()).collect::<Vec<_>>().join(", ");
    let resto = editados.len().saturating_sub(NOMES);
    let mais = if resto > 0 { format!(" (+{resto})") } else { String::new() };
    Err(regra!("Nada foi mudado: estes arquivos foram editados depois da execução, e a edição se perderia: {nomes}{mais}."))
}

fn nao_terminou(e: Erro) -> Erro {
    regra!("Não consegui terminar, e o código voltou ao que estava: {e}")
}

#[cfg(test)]
mod testes;
