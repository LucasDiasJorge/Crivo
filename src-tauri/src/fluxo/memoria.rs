//! O que a task ensinou, gravado no fim: aqui, nos workspaces ou nos projetos dela.

use std::path::{Path, PathBuf};

use serde::Serialize;

use super::{gravar, VisaoTask};
use crate::erro::Resultado;
use crate::modelo::{agora, Etapa, ItemMemoria, Proposta, Task};
use crate::{armazem, memoria, regra, workspace};

/// Um lugar onde a memória desta task pode ser gravada.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct DestinoMemoria {
    pub pasta: String,
    pub nome: String,
    /// É um workspace (vale para todos os projetos dele)?
    pub workspace: bool,
}

/// Grava decisões e aprendizados. Só na etapa Concluída: a memória do projeto
/// cresce no fim da task, quando você pede, e não durante o trabalho.
pub fn gravar_memoria(projeto: &Path, id: &str, itens: &[ItemMemoria]) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    if task.etapa != Etapa::Concluida {
        return Err(regra!("A memória só é gravada no fim da task (etapa Concluída)."));
    }
    let alterados = gravar_nos_destinos(projeto, &task, itens)?;
    if matches!(task.proposta, Some(Proposta::Memoria { .. })) {
        task.proposta = None;
    }
    task.registrar(format!("Memória: {} item(ns) gravado(s) em {}.", itens.len(), alterados.join(" e ")));
    gravar(projeto, task)
}

/// Além de onde a task mora: os workspaces do projeto ou, numa task de workspace,
/// os projetos dela que já têm `.memoria`.
pub(super) fn destinos_da_memoria(projeto: &Path, task: &Task) -> Vec<DestinoMemoria> {
    let destino = |p: &Path, workspace| DestinoMemoria { pasta: p.display().to_string(), nome: workspace::nome(p), workspace };
    if workspace::eh_workspace(projeto) {
        return task.projetos.iter().map(|p| PathBuf::from(&p.pasta)).filter(|p| armazem::pasta_memoria(p).is_dir()).map(|p| destino(&p, false)).collect();
    }
    workspace::do_projeto(projeto).iter().map(|w| destino(w, true)).collect()
}

/// Grava cada item no destino dele. Confere todos antes de gravar o primeiro.
fn gravar_nos_destinos(projeto: &Path, task: &Task, itens: &[ItemMemoria]) -> Resultado<Vec<String>> {
    let destinos = destinos_da_memoria(projeto, task);
    if let Some(i) = itens.iter().find(|i| !i.destino.is_empty() && !destinos.iter().any(|d| d.pasta == i.destino)) {
        return Err(regra!("Não dá para gravar a memória desta task em {}.", i.destino));
    }
    let de = |destino: &str| itens.iter().filter(|i| i.destino == destino).cloned().collect::<Vec<ItemMemoria>>();
    let daqui = de("");
    let mut alterados = if daqui.is_empty() && !itens.is_empty() { Vec::new() } else { memoria::gravar(projeto, &task.id, &agora(), &daqui)? };
    for d in &destinos {
        let deste = de(&d.pasta);
        if !deste.is_empty() {
            // Lido de fora, "003-db" não diz de onde é.
            let origem = format!("{} ({})", task.id, workspace::nome(projeto));
            alterados.extend(memoria::gravar(Path::new(&d.pasta), &origem, &agora(), &deste)?.into_iter().map(|a| format!("{}/{a}", d.nome)));
        }
    }
    Ok(alterados)
}

#[cfg(test)]
mod testes {
    use crate::fluxo::apoio::*;

    #[test]
    fn memoria_so_na_etapa_concluida() {
        let p = ProjetoTeste::novo("memoria");
        let id = criar_task(&p.0, "X").unwrap().task.id;
        let item = ItemMemoria { tipo: TipoMemoria::Decisao, titulo: "T".into(), texto: "x".into(), motivo: String::new(), destino: String::new() };
        assert!(gravar_memoria(&p.0, &id, std::slice::from_ref(&item)).is_err());
        p.mudar(&id, |t| t.etapa = Etapa::Concluida);
        gravar_memoria(&p.0, &id, &[item]).unwrap();
        assert!(armazem::ler_ou_vazio(&armazem::arquivo_decisoes(&p.0)).contains("· T"));
    }
}
