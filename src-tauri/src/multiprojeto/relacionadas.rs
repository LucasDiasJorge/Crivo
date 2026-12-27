//! Do outro lado: as tasks de outros projetos que mexem neste.

use std::path::{Path, PathBuf};

use serde::Serialize;

use super::normalizar;
use crate::modelo::Etapa;
use crate::{armazem, workspace};

/// Uma task de outro projeto que inclui o projeto aberto.
#[derive(Serialize, Clone, Debug)]
pub struct TaskDeOutroProjeto {
    pub projeto_pasta: String,
    pub projeto_nome: String,
    pub id: String,
    pub titulo: String,
    pub etapa: Etapa,
    pub pequena: bool,
    /// O papel deste projeto naquela task.
    pub papel: String,
    pub tags: Vec<String>,
    // O mesmo que a lista mostra das tasks daqui (veja `projeto::ItemTask`).
    pub criada_em: String,
    pub custo_usd: f64,
    pub custo_incompleto: bool,
    pub perguntas: usize,
}

/// Procura nos projetos recentes e nos workspaces de `pasta` as tasks que a
/// listam entre os projetos delas.
pub fn tasks_relacionadas(dir_app: &Path, pasta: &Path) -> Vec<TaskDeOutroProjeto> {
    let alvo = normalizar(pasta);
    let dos_workspaces = workspace::do_projeto(pasta).into_iter().map(|w| w.display().to_string());
    dos_workspaces
        .chain(armazem::ler_recentes(dir_app))
        .filter(|r| normalizar(Path::new(r)) != alvo)
        .flat_map(|r| {
            let outro = PathBuf::from(&r);
            // Cada closure interna leva a sua cópia do alvo (a de fora segue em uso).
            let alvo = alvo.clone();
            armazem::listar_tasks(&outro).into_iter().filter_map(move |t| {
                let ligacao = t.projetos.iter().find(|p| normalizar(Path::new(&p.pasta)) == alvo)?;
                Some(TaskDeOutroProjeto {
                    projeto_pasta: r.clone(),
                    projeto_nome: workspace::nome(&outro),
                    papel: ligacao.papel.clone(),
                    custo_usd: t.custo_total(),
                    custo_incompleto: t.custo_incompleto(),
                    perguntas: t.perguntas_abertas(),
                    criada_em: t.criada_em,
                    id: t.id,
                    titulo: t.titulo,
                    etapa: t.etapa,
                    pequena: t.pequena,
                    tags: t.tags,
                })
            })
        })
        .collect()
}
