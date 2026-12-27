//! Quais são os repositórios da pasta aberta: ela e os que estão dentro dela.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::{git, workspace};

/// Até que profundidade procurar repositórios dentro da pasta.
const NIVEIS: usize = 4;

/// Um limite para uma pasta enorme aberta por engano (a do usuário, por exemplo).
const MAXIMO_DE_PASTAS: usize = 5000;

/// Pastas de dependências e de build: podem ter clones que não são seus.
const PULADAS: &[&str] = &["node_modules", "target", "bin", "obj", "dist", "build", "vendor", "venv"];

/// Um repositório achado: a pasta e o caminho dela dentro da que está aberta.
pub(super) struct Achado {
    pub(super) pasta: PathBuf,
    pub(super) dentro: String,
}

/// Os repositórios da pasta aberta: ela, se for um, e os que estão dentro. Num
/// workspace, os de cada projeto. Um projeto sem nenhum entra assim mesmo, para a
/// tela dizer por quê.
pub(super) fn repositorios(aberta: &Path) -> Vec<Achado> {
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
