//! As tags de uma task: as categorias que você cria ao usar ("frontend", "cliente X").
//!
//! Não há cadastro: a categoria existe enquanto alguma task a tem, e a Visão geral
//! filtra por ela. Por isso a grafia importa: "#frontend" e "Frontend" são a mesma
//! categoria, e vale a grafia que o projeto já usa.

use std::path::Path;

use serde::Deserialize;

use crate::armazem;
use crate::spec::normalizar;

/// A lista pronta para gravar: sem `#`, sem vazias, sem repetidas e na grafia do projeto.
pub fn arrumar(projeto: &Path, brutas: &[String]) -> Vec<String> {
    #[derive(Deserialize)]
    struct Linha {
        #[serde(default)]
        tags: Vec<String>,
    }
    let em_uso: Vec<String> = armazem::listar_so::<Linha>(projeto).into_iter().flat_map(|t| t.tags).collect();
    let mut limpas: Vec<String> = Vec::new();
    for bruta in brutas {
        let tag = bruta.trim_start_matches(|c: char| c == '#' || c.is_whitespace()).split_whitespace().collect::<Vec<_>>().join(" ");
        let chave = normalizar(&tag);
        if !chave.is_empty() && !limpas.iter().any(|t| normalizar(t) == chave) {
            limpas.push(em_uso.iter().find(|t| normalizar(t) == chave).cloned().unwrap_or(tag));
        }
    }
    limpas
}
