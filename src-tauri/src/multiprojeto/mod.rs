//! Tasks com mais de um projeto (ex.: a API e o app web na mesma entrega).
//!
//! A task mora na `.memoria` do projeto **principal** (o que você abriu) e lista
//! os **outros projetos da task** (`Task::projetos`), cada um com o papel dele.
//! Para manter o contexto entre eles:
//!
//! - **prompt**: todo agente recebe o bloco "Projetos desta task" (pasta,
//!   branch, comando de teste e as decisões de cada um) e acesso às pastas
//!   (`--add-dir`; o Claude Code também lê o CLAUDE.md de cada uma);
//! - **contratos**: o Planejador escreve os contratos entre os projetos (quem
//!   produz, quem consome, como testar) e o Revisor confere os dois lados;
//! - **diff, verificação e gates** cobrem todos: o diff de cada um, o comando de
//!   teste de cada um e a Constituição (arquivos protegidos) de cada um;
//! - **do outro lado**: abrindo o projeto B, você vê as tasks de outros projetos
//!   que mexem nele (`tasks_relacionadas`).
//!
//! Numa task de **workspace** (workspace.rs) é igual, com uma diferença: o
//! principal é a pasta do workspace, que só tem a memória (`Membro::so_memoria`).
//! O diff, os testes e os fatos do gate vêm só dos projetos.

mod contexto;
mod fatos;
mod relacionadas;
mod verificar;

use std::path::{Path, PathBuf};

use crate::modelo::{ChecagemDoProjeto, ConfigProjeto, Task};
use crate::{armazem, copia, projeto, workspace};

pub use contexto::*;
pub use fatos::*;
pub use relacionadas::*;
pub use verificar::verificar_todos;

/// Um projeto da task (o principal ou um dos outros), já com a configuração dele.
pub struct Membro {
    /// Onde está o código: a pasta do projeto ou, se a task tem uma cópia só dela
    /// (copia.rs), a da cópia.
    pub pasta: PathBuf,
    /// A pasta do projeto, onde fica a `.memoria` dele. Igual a `pasta` sem cópia.
    pub casa: PathBuf,
    pub nome: String,
    /// O que ele é na task ("API do backend"). Vazio no principal.
    pub papel: String,
    pub principal: bool,
    /// O principal é um workspace: tem a memória da task, mas não tem código.
    pub so_memoria: bool,
    pub config: ConfigProjeto,
}

/// O principal e os outros projetos da task (os que ainda existem no disco).
pub fn membros(principal: &Path, task: &Task) -> Vec<Membro> {
    let mut lista = vec![Membro {
        pasta: copia::pasta_do_codigo(principal, task),
        casa: principal.to_path_buf(),
        nome: workspace::nome(principal),
        papel: String::new(),
        principal: true,
        so_memoria: workspace::eh_workspace(principal),
        config: armazem::ler_config(principal),
    }];
    for p in &task.projetos {
        let pasta = PathBuf::from(&p.pasta);
        if !pasta.is_dir() {
            continue;
        }
        // Projeto não preparado: configuração padrão, com o comando de teste adivinhado.
        let mut config = armazem::ler_config(&pasta);
        if config.comando_teste.is_empty() {
            config.comando_teste = projeto::detectar_comando_teste(&pasta);
        }
        lista.push(Membro { nome: workspace::nome(&pasta), pasta: copia::pasta_do_codigo(&pasta, task), casa: pasta, papel: p.papel.clone(), principal: false, so_memoria: false, config });
    }
    if lista[0].so_memoria {
        lista[0].config = workspace::com_a_dos_projetos(lista[0].config.clone(), lista[1..].iter().map(|m| m.casa.as_path()));
    }
    lista
}

/// Os que têm código (todos, menos a pasta de um workspace).
fn com_codigo(membros: &[Membro]) -> Vec<&Membro> {
    membros.iter().filter(|m| !m.so_memoria).collect()
}

/// As pastas em que está o código da task.
pub fn pastas_com_codigo(membros: &[Membro]) -> Vec<PathBuf> {
    com_codigo(membros).iter().map(|m| m.pasta.clone()).collect()
}

/// A configuração que vale para a task. Num workspace, o comando de teste é a
/// soma dos comandos dos projetos (é o que o gate e o prompt precisam saber).
pub fn config_da_task(membros: &[Membro]) -> ConfigProjeto {
    let mut config = membros[0].config.clone();
    if membros[0].so_memoria {
        let com_teste: Vec<&Membro> = membros.iter().filter(|m| !m.config.comando_teste.trim().is_empty()).collect();
        config.comando_teste = match com_teste.as_slice() {
            [um] => um.config.comando_teste.clone(),
            varios => varios.iter().map(|m| format!("{}: {}", m.nome, m.config.comando_teste)).collect::<Vec<_>>().join(" · "),
        };
        config.checagens = membros[1..]
            .iter()
            .flat_map(|m| m.config.checagens.iter().map(|c| ChecagemDoProjeto { nome: format!("{} · {}", m.nome, c.nome), comando: c.comando.clone() }))
            .collect();
    }
    config
}

/// Caminho comparável: barras iguais, sem barra no fim, minúsculo (Windows).
pub(crate) fn normalizar(p: &Path) -> String {
    p.display().to_string().replace('\\', "/").trim_end_matches('/').to_lowercase()
}

#[cfg(test)]
mod testes;
