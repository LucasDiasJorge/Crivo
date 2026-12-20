//! O tipo de erro único do app.
//!
//! Toda função que pode falhar devolve `Resultado<T>` (um apelido para
//! `Result<T, Erro>`). Isso permite usar o operador `?` em qualquer lugar:
//! um `std::io::Error` ou um `serde_json::Error` vira `Erro` sozinho, graças
//! ao `#[from]` do `thiserror`.
//!
//! Quando um comando Tauri devolve `Err(Erro)`, a promise do `invoke` no front
//! é rejeitada com a mensagem de `Display` (o texto do `#[error(...)]`).

use serde::{Serialize, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum Erro {
    /// Erro de regra, com uma mensagem que o dev precisa ler (em pt-BR).
    #[error("{0}")]
    Regra(String),

    /// Falha de leitura/escrita em disco.
    #[error("erro de arquivo: {0}")]
    Io(#[from] std::io::Error),

    /// JSON que não segue o formato esperado.
    #[error("JSON inválido: {0}")]
    Json(#[from] serde_json::Error),

    /// Falha vinda do Tauri (diálogo, eventos, abrir arquivo).
    #[error("erro do Tauri: {0}")]
    Tauri(String),
}

/// Atalho: `Resultado<Task>` em vez de `Result<Task, Erro>`.
pub type Resultado<T> = Result<T, Erro>;

/// Cria um `Erro::Regra` com `format!`. Uso: `return Err(regra!("task {id} não existe"))`.
#[macro_export]
macro_rules! regra {
    ($($arg:tt)*) => {
        $crate::erro::Erro::Regra(format!($($arg)*))
    };
}

/// O Tauri exige que o erro de um comando seja serializável. Mandamos só a
/// mensagem: o front mostra o texto, não precisa da estrutura.
impl Serialize for Erro {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl From<tauri::Error> for Erro {
    fn from(e: tauri::Error) -> Self {
        Erro::Tauri(e.to_string())
    }
}
