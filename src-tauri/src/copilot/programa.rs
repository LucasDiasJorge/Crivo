//! Onde estão a CLI do Copilot e o VS Code neste PC.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::erro::Resultado;
use crate::regra;

/// Um programa a rodar: o executável e os argumentos que vêm antes dos nossos
/// (ex.: `node caminho/do/copilot.js`).
pub struct Programa {
    pub executavel: PathBuf,
    pub prefixo: Vec<String>,
}

impl Programa {
    pub(super) fn comando(&self) -> Command {
        let mut c = Command::new(&self.executavel);
        c.args(&self.prefixo);
        c
    }
}

/// Procura `nome.exe` e `nome.cmd` no PATH.
pub(crate) fn no_path(nome: &str) -> Option<PathBuf> {
    let caminhos = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&caminhos) {
        for ext in ["exe", "cmd", ""] {
            let candidato = if ext.is_empty() { dir.join(nome) } else { dir.join(format!("{nome}.{ext}")) };
            if candidato.is_file() {
                return Some(candidato);
            }
        }
    }
    None
}

/// Um `.cmd` do npm chama um script de `node_modules`. Rodar o script direto
/// (com o `node`) evita as regras de aspas do cmd.exe com textos longos.
pub(super) fn script_do_atalho_npm(atalho: &Path) -> Option<PathBuf> {
    let texto = std::fs::read_to_string(atalho).ok()?;
    let inicio = texto.find("%dp0%\\node_modules\\")? + "%dp0%\\".len();
    let fim = texto[inicio..].find('"')? + inicio;
    // O atalho escreve o caminho com `\`, que só no Windows separa pastas: monta
    // parte por parte, para valer em qualquer sistema.
    let relativo: PathBuf = texto[inicio..fim].split(['\\', '/']).collect();
    let caminho = atalho.parent()?.join(relativo);
    caminho.is_file().then_some(caminho)
}

/// A CLI do Copilot (`copilot`). `configurado` = caminho escolhido pelo dev.
pub fn localizar_cli(configurado: &str) -> Resultado<Programa> {
    let caminho = if configurado.trim().is_empty() {
        no_path("copilot").ok_or_else(|| regra!("Não achei o GitHub Copilot CLI (`copilot`). Instale com `npm install -g @github/copilot` e faça o login (`copilot` e depois /login)."))?
    } else {
        PathBuf::from(configurado.trim())
    };
    if !caminho.exists() {
        return Err(regra!("O executável do Copilot configurado não existe: {}", caminho.display()));
    }
    let eh_cmd = caminho.extension().map(|e| e.eq_ignore_ascii_case("cmd")).unwrap_or(false);
    let eh_js = caminho.extension().map(|e| e == "js" || e == "mjs").unwrap_or(false);
    Ok(match (eh_cmd, eh_js) {
        (true, _) => match script_do_atalho_npm(&caminho) {
            Some(script) if script.extension().map(|e| e != "exe").unwrap_or(true) => Programa { executavel: "node".into(), prefixo: vec![script.display().to_string()] },
            Some(exe) => Programa { executavel: exe, prefixo: vec![] },
            None => Programa { executavel: caminho, prefixo: vec![] },
        },
        (_, true) => Programa { executavel: "node".into(), prefixo: vec![caminho.display().to_string()] },
        _ => Programa { executavel: caminho, prefixo: vec![] },
    })
}

/// O `code` do VS Code.
pub fn localizar_vscode() -> Resultado<Programa> {
    let caminho = no_path("code").ok_or_else(|| regra!("Não achei o VS Code (`code`) no PATH."))?;
    Ok(Programa { executavel: caminho, prefixo: vec![] })
}
