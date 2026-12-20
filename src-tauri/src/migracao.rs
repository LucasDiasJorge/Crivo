//! O app se chamava "TaskFlow Lite" (identificador `dev.taskflow.lite`) e virou
//! "Crivo" (`dev.crivo`). O identificador decide a pasta de configuração
//! (`%APPDATA%\<identificador>`), então, sem isto, o Crivo começaria do zero.
//!
//! Na primeira vez, se a pasta nova ainda não existe e a antiga existe, copia
//! tudo de lá (projetos recentes, aparência, integrações e a sua biblioteca de
//! conceitos). A pasta antiga não é apagada. O token do Jira mora no cofre do
//! Windows: veja `integracoes::ler_token`.
//!
//! Dá para apagar este arquivo quando ninguém mais tiver o TaskFlow Lite.

use std::fs;
use std::io;
use std::path::Path;

/// O identificador antigo (a pasta de configuração do TaskFlow Lite).
pub const IDENTIFICADOR_ANTIGO: &str = "dev.taskflow.lite";

/// Copia a configuração antiga para `dir_novo`, se for a primeira vez.
/// Devolve `true` se copiou.
pub fn trazer_configuracao_antiga(dir_novo: &Path) -> io::Result<bool> {
    let Some(pai) = dir_novo.parent() else { return Ok(false) };
    let antigo = pai.join(IDENTIFICADOR_ANTIGO);
    if dir_novo.exists() || !antigo.is_dir() {
        return Ok(false);
    }
    copiar_pasta(&antigo, dir_novo)?;
    Ok(true)
}

/// Cópia recursiva simples (só arquivos e pastas; a configuração não tem links).
fn copiar_pasta(de: &Path, para: &Path) -> io::Result<()> {
    fs::create_dir_all(para)?;
    for item in fs::read_dir(de)? {
        let item = item?;
        let destino = para.join(item.file_name());
        if item.file_type()?.is_dir() {
            copiar_pasta(&item.path(), &destino)?;
        } else {
            fs::copy(item.path(), destino)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn copia_na_primeira_vez_e_so_nela() {
        let raiz = std::env::temp_dir().join(format!("crivo-migracao-{}", std::process::id()));
        let _ = fs::remove_dir_all(&raiz);
        let antigo = raiz.join(IDENTIFICADOR_ANTIGO);
        fs::create_dir_all(antigo.join("biblioteca")).unwrap();
        fs::write(antigo.join("recentes.json"), "[\"C:\\\\proj\"]").unwrap();
        fs::write(antigo.join("biblioteca").join("tdd.md"), "# TDD").unwrap();

        let novo = raiz.join("dev.crivo");
        assert!(trazer_configuracao_antiga(&novo).unwrap());
        assert_eq!(fs::read_to_string(novo.join("recentes.json")).unwrap(), "[\"C:\\\\proj\"]");
        assert_eq!(fs::read_to_string(novo.join("biblioteca").join("tdd.md")).unwrap(), "# TDD");
        assert!(antigo.join("recentes.json").exists(), "a pasta antiga fica");

        // Da segunda vez em diante, a pasta nova manda: nada é sobrescrito.
        fs::write(novo.join("recentes.json"), "[]").unwrap();
        assert!(!trazer_configuracao_antiga(&novo).unwrap());
        assert_eq!(fs::read_to_string(novo.join("recentes.json")).unwrap(), "[]");
        fs::remove_dir_all(&raiz).unwrap();
    }

    #[test]
    fn sem_pasta_antiga_nao_faz_nada() {
        let raiz = std::env::temp_dir().join(format!("crivo-migracao-vazia-{}", std::process::id()));
        let _ = fs::remove_dir_all(&raiz);
        fs::create_dir_all(&raiz).unwrap();
        assert!(!trazer_configuracao_antiga(&raiz.join("dev.crivo")).unwrap());
        assert!(!raiz.join("dev.crivo").exists());
        fs::remove_dir_all(&raiz).unwrap();
    }
}
