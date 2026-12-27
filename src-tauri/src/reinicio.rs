//! Reiniciar uma etapa, ou a task inteira: a task volta para lá, e o que essa etapa e as
//! seguintes produziram sai (as rodadas de QA, a revisão, a implementação, o plano). O
//! que é seu fica: a spec, as tags, as notas, os rejects do QA e o histórico, com o que
//! já foi gasto.
//!
//! Antes de limpar, a task inteira vai para `.memoria/tasks/<id>/reinicio/`. Enquanto nada
//! acontecer depois do reinício, um clique desfaz (`fluxo::desfazer_reinicio`). O código
//! dos agentes volta só se você pedir (`voltar_atras::voltar_ao_inicio`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::armazem;
use crate::erro::Resultado;
use crate::modelo::{agora, Etapa, Task};
use crate::{scripts_da_task, scripts_qa};

const PASTA: &str = "reinicio";
const ARQUIVO: &str = "antes.json";

/// As pastas de arquivos que a etapa QA e a Concluída criaram na task.
const PASTAS: [&str; 2] = [scripts_qa::PASTA, scripts_da_task::PASTA];

/// A task como estava, e como ela ficou logo depois.
#[derive(Serialize, Deserialize)]
pub struct Copia {
    pub em: String,
    /// A etapa que recomeçou.
    pub etapa: Etapa,
    pub task: Task,
    pub spec: String,
    /// O código dos agentes também voltou.
    pub codigo: bool,
    spec_depois: String,
    /// Quantas linhas o histórico tinha depois: qualquer coisa que aconteça acrescenta uma.
    eventos_depois: usize,
}

/// O reinício que ainda dá para desfazer, para a tela.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Reinicio {
    pub em: String,
    pub etapa: Etapa,
    pub codigo: bool,
}

/// Tira da task o que `etapa` e as seguintes produziram e a põe nela.
pub fn limpar(task: &mut Task, etapa: Etapa) {
    task.etapa = etapa;
    task.proposta = None;
    task.interrompida = None;
    task.scripts.clear();
    task.qa.clear();
    // Os rejects são de uma pessoa: seguem como casos de teste, sem a rodada que saiu.
    for r in &mut task.rejects {
        r.rodada = 0;
    }
    if etapa <= Etapa::Revisar {
        task.revisoes.clear();
    }
    if etapa <= Etapa::Implementar {
        task.implementacao = None;
        task.verificacao = None;
    }
    if etapa <= Etapa::Planejar {
        task.plano_aprovado = false;
    }
    if etapa == Etapa::Especificar {
        task.entendimento.clear();
    }
    // O que você já respondeu continua valendo.
    task.perguntas.retain(|p| p.etapa < etapa || !p.aberta());
    task.raciocinios.retain(|r| r.etapa < etapa);
    // As que seguravam um achado, um critério ou uma checagem que não existe mais.
    for p in task.pendencias.iter_mut().filter(|p| p.aberta() && !p.refere.is_empty() && p.etapa >= etapa) {
        p.resolvida_em = Some(agora());
        p.resolucao = "você reiniciou a etapa".into();
    }
}

fn pasta(projeto: &Path, id: &str) -> Resultado<PathBuf> {
    Ok(armazem::pasta_task(projeto, id)?.join(PASTA))
}

/// Guarda a task de `antes`, com os scripts dela, e grava a de `depois`.
pub fn gravar(projeto: &Path, antes: Task, spec: String, depois: &Task, spec_depois: &str, codigo: bool) -> Resultado<()> {
    let id = depois.id.clone();
    let (casa, da_task) = (pasta(projeto, &id)?, armazem::pasta_task(projeto, &id)?);
    if casa.exists() {
        std::fs::remove_dir_all(&casa)?; // só o último reinício se desfaz
    }
    let copia = Copia { em: agora(), etapa: depois.etapa, task: antes, spec, codigo, spec_depois: spec_depois.to_string(), eventos_depois: depois.historico.len() };
    armazem::gravar(&casa.join(ARQUIVO), &serde_json::to_string_pretty(&copia)?)?;
    for nome in PASTAS.iter().filter(|n| da_task.join(n).is_dir()) {
        std::fs::rename(da_task.join(nome), casa.join(nome))?;
    }
    if spec_depois != copia.spec {
        armazem::gravar_spec(projeto, &id, spec_depois)?;
    }
    armazem::gravar_task(projeto, depois)
}

/// A cópia, se a task ainda está exatamente como o reinício a deixou.
fn ler(projeto: &Path, task: &Task, spec: &str) -> Option<Copia> {
    let texto = armazem::ler_ou_vazio(&pasta(projeto, &task.id).ok()?.join(ARQUIVO));
    let copia: Copia = serde_json::from_str(&texto).ok()?;
    (copia.eventos_depois == task.historico.len() && copia.etapa == task.etapa && copia.spec_depois == spec).then_some(copia)
}

/// O reinício que ainda dá para desfazer.
pub fn ultimo(projeto: &Path, task: &Task, spec: &str) -> Option<Reinicio> {
    ler(projeto, task, spec).map(|c| Reinicio { em: c.em, etapa: c.etapa, codigo: c.codigo })
}

/// Devolve a task, a spec e os scripts ao que eram. `None`: algo já aconteceu depois.
/// `devolver_codigo` roda antes de qualquer mudança: se falhar, nada muda.
pub fn desfazer(projeto: &Path, atual: &Task, spec: &str, devolver_codigo: impl FnOnce(bool) -> Resultado<()>) -> Resultado<Option<Task>> {
    let Some(copia) = ler(projeto, atual, spec) else { return Ok(None) };
    devolver_codigo(copia.codigo)?;
    let (casa, da_task) = (pasta(projeto, &atual.id)?, armazem::pasta_task(projeto, &atual.id)?);
    for nome in PASTAS.iter().filter(|n| casa.join(n).is_dir() && !da_task.join(n).exists()) {
        std::fs::rename(casa.join(nome), da_task.join(nome))?;
    }
    if copia.spec != spec {
        armazem::gravar_spec(projeto, &atual.id, &copia.spec)?;
    }
    // As tags não contam como mudança: ficam as de agora.
    let mut task = Task { tags: atual.tags.clone(), ..copia.task };
    task.registrar("Reinício desfeito.");
    armazem::gravar_task(projeto, &task)?;
    let _ = std::fs::remove_dir_all(casa);
    Ok(Some(task))
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::modelo::{Papel, Pergunta, Raciocinio, Reject, RelatoImplementacao, Revisao, RodadaQa, SituacaoPergunta, TipoPendencia, Verificacao};

    fn cheia() -> Task {
        let pergunta = |etapa, situacao| Pergunta { id: "Q1".into(), papel: Papel::Qa, etapa, texto: "?".into(), motivo: String::new(), opcoes: vec![], situacao, resposta: String::new(), criada_em: String::new(), respondida_em: None };
        let raciocinio = |etapa| Raciocinio { em: String::new(), papel: Papel::Qa, acao: "qa".into(), etapa, explicacao: Default::default() };
        let mut t = Task {
            id: "001-t".into(),
            etapa: Etapa::Revisar,
            plano_aprovado: true,
            implementacao: Some(RelatoImplementacao::default()),
            verificacao: Some(Verificacao::default()),
            entendimento: "x".into(),
            revisoes: vec![Revisao { rodada: 1, em: String::new(), nota: 8.0, resumo: String::new(), achados: vec![] }],
            rejects: vec![Reject { id: "RJ1".into(), criterio: "CA-01".into(), rodada: 2, ..Default::default() }],
            perguntas: vec![pergunta(Etapa::Qa, SituacaoPergunta::Aberta), pergunta(Etapa::Qa, SituacaoPergunta::Respondida), pergunta(Etapa::Planejar, SituacaoPergunta::Aberta)],
            raciocinios: vec![raciocinio(Etapa::Planejar), raciocinio(Etapa::Implementar), raciocinio(Etapa::Qa)],
            ..Default::default()
        };
        t.nova_pendencia(TipoPendencia::Externa, "do achado", "R1-01");
        t.etapa = Etapa::Qa;
        t.nova_pendencia(TipoPendencia::Externa, "do critério", "CA-01");
        t.nova_pendencia(TipoPendencia::Externa, "avulsa", "");
        t.qa.push(RodadaQa { rodada: 1, em: String::new(), resultados: vec![] });
        t
    }

    #[test]
    fn sai_o_que_a_etapa_e_as_seguintes_fizeram() {
        let abertas = |t: &Task| t.pendencias.iter().filter(|p| p.aberta()).map(|p| p.texto.clone()).collect::<Vec<_>>();
        let mut t = cheia();
        limpar(&mut t, Etapa::Qa);
        assert!(t.qa.is_empty() && t.revisoes.len() == 1 && t.implementacao.is_some() && t.verificacao.is_some());
        assert_eq!((t.perguntas.len(), t.raciocinios.len(), abertas(&t)), (2, 2, vec!["do achado".to_string(), "avulsa".into()]));
        assert_eq!((t.rejects.len(), t.rejects[0].rodada), (1, 0));

        let mut t = cheia();
        limpar(&mut t, Etapa::Implementar);
        assert!(t.revisoes.is_empty() && t.implementacao.is_none() && t.verificacao.is_none() && t.plano_aprovado);
        assert_eq!((t.raciocinios.len(), abertas(&t)), (1, vec!["avulsa".to_string()]));

        let mut t = cheia();
        limpar(&mut t, Etapa::Especificar);
        assert!(!t.plano_aprovado && t.entendimento.is_empty() && t.raciocinios.is_empty());
        assert_eq!(t.perguntas.len(), 1, "a que você respondeu fica");
        // O id não se repete, mesmo com a lista menor.
        t.perguntas[0].id = "Q7".into();
        assert!(t.nova_pergunta(Papel::Qa, "Outra?", "", vec![]) && t.perguntas[1].id == "Q8");
    }
}
