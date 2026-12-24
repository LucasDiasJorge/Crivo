//! Quem está usando o PC: só o primeiro nome, para a saudação do Início.
//!
//! Vem do usuário do sistema (`USERNAME` no Windows, `USER` no Linux e no
//! macOS). Fica na tela: não vai para os agentes nem para a rede.

/// Contas que não dizem o nome de ninguém: a saudação sai sem nome.
/// (`\u{e1}` é o "á": escrito assim, o `npm run i18n` não o toma por texto de tela.)
const GENERICOS: &[&str] = &["admin", "administrador", "administrator", "root", "user", "usuario", "usu\u{e1}rio"];

/// "Lucas Jorge", "lucas.jorge" ou "lucas01" → "Lucas".
fn primeiro_nome(usuario: &str) -> Option<String> {
    let nome: String = usuario.trim().chars().take_while(|c| c.is_alphabetic()).collect();
    if nome.chars().count() < 2 || GENERICOS.contains(&nome.to_lowercase().as_str()) {
        return None;
    }
    let mut letras = nome.chars();
    let primeira = letras.next()?;
    Some(primeira.to_uppercase().chain(letras).collect())
}

pub fn nome() -> Option<String> {
    ["USERNAME", "USER"].iter().find_map(|v| std::env::var(v).ok().filter(|u| !u.trim().is_empty())).and_then(|u| primeiro_nome(&u))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_o_primeiro_nome_e_nada_de_conta_generica() {
        for u in ["Lucas Jorge", "lucas.jorge", "lucas_jorge", "lucas01", " lucas "] {
            assert_eq!(primeiro_nome(u).as_deref(), Some("Lucas"), "{u}");
        }
        assert_eq!(primeiro_nome("érica").as_deref(), Some("Érica"));
        for u in ["", "Administrador", "Usuário", "user", "root", "01", "l"] {
            assert_eq!(primeiro_nome(u), None, "{u}");
        }
    }
}
