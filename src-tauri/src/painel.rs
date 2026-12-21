//! O resumo do projeto para os widgets: as tasks em andamento (com a etapa e o
//! gate de cada uma), o que está rodando e o histórico geral (todas as tasks).
//!
//! Um resumo só, em JSON, para os dois lados: os widgets do desktop (janelinhas
//! do Tauri, `widgets.rs`) e os do Android (código nativo no app do celular,
//! que pede isto ao PC pelo Wi-Fi). Só leitura: nada aqui grava.

use std::path::Path;

use serde::Serialize;

use crate::erro::Resultado;
use crate::modelo::{Etapa, Task};
use crate::{armazem, fluxo, spec};

/// Quantas linhas do histórico geral vão no resumo (as mais novas).
const LINHAS_HISTORICO: usize = 40;

#[derive(Serialize, Clone, Debug)]
pub struct ResumoPainel {
    pub projeto: String,
    pub pasta: String,
    /// As tasks em andamento, da mais recente para a mais antiga.
    pub tasks: Vec<TaskNoPainel>,
    pub concluidas: usize,
    /// O título do que está rodando agora (preenchido por quem conhece o
    /// diário das execuções: comandos.rs e remoto.rs).
    pub executando: Option<String>,
    pub ultima_linha: String,
    /// O histórico de todas as tasks, das mais novas para as mais antigas.
    pub historico: Vec<LinhaHistorico>,
}

#[derive(Serialize, Clone, Debug)]
pub struct TaskNoPainel {
    pub id: String,
    pub titulo: String,
    pub etapa: Etapa,
    pub nome_etapa: String,
    /// 0 a 5 (Especificar a Concluída).
    pub indice: usize,
    pub gate_passou: bool,
    /// Checagens que travam e ainda não passaram.
    pub pendentes: usize,
    /// A próxima etapa (para o botão "Avançar"), se houver.
    pub proxima: Option<String>,
    pub custo_usd: f64,
    /// Quando algo aconteceu nela pela última vez (para ordenar).
    pub mexida_em: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct LinhaHistorico {
    pub em: String,
    pub task: String,
    pub texto: String,
    /// "etapa", "ia", "erro", "revisao", "qa".
    pub tipo: String,
}

/// Monta o resumo lendo as tasks do projeto (os gates são avaliados agora).
pub fn resumo(projeto: &Path) -> Resultado<ResumoPainel> {
    let config = armazem::ler_config(projeto);
    let todas = armazem::listar_tasks(projeto);
    let concluidas = todas.iter().filter(|t| t.etapa == Etapa::Concluida).count();

    let mut tasks = Vec::new();
    for t in todas.iter().filter(|t| t.etapa != Etapa::Concluida) {
        let spec = spec::analisar(&armazem::ler_spec(projeto, &t.id).unwrap_or_default());
        let gate = fluxo::avaliar_gate(projeto, t, &spec, &config)?;
        tasks.push(TaskNoPainel {
            id: t.id.clone(),
            titulo: t.titulo.clone(),
            etapa: t.etapa,
            nome_etapa: t.etapa.nome().to_string(),
            indice: t.etapa.indice(),
            gate_passou: gate.passou,
            pendentes: gate.checagens.iter().filter(|c| !c.ok && c.nivel == crate::gates::Nivel::Bloqueia).count(),
            proxima: t.etapa.proxima().map(|e| e.nome().to_string()),
            custo_usd: t.custo_total(),
            mexida_em: ultima_data(t),
        });
    }
    tasks.sort_by(|a, b| b.mexida_em.cmp(&a.mexida_em));

    let mut historico: Vec<LinhaHistorico> = todas.iter().flat_map(linhas_da_task).collect();
    historico.sort_by(|a, b| b.em.cmp(&a.em));
    historico.truncate(LINHAS_HISTORICO);

    Ok(ResumoPainel {
        projeto: projeto.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        pasta: projeto.display().to_string(),
        tasks,
        concluidas,
        executando: None,
        ultima_linha: String::new(),
        historico,
    })
}

/// Traduz os textos do resumo (para os widgets do Android, que não têm a
/// tradução da tela). Os títulos das tasks são do dev: ficam como estão.
pub fn traduzir(resumo: &mut ResumoPainel, idioma: crate::i18n::Idioma) {
    use crate::i18n::traduzir as tr;
    for t in &mut resumo.tasks {
        t.nome_etapa = tr(&t.nome_etapa, idioma);
        t.proxima = t.proxima.as_deref().map(|p| tr(p, idioma));
    }
    for l in &mut resumo.historico {
        l.texto = tr(&l.texto, idioma);
    }
    resumo.executando = resumo.executando.as_deref().map(|e| tr(e, idioma));
    resumo.ultima_linha = tr(&resumo.ultima_linha, idioma);
}

/// A data mais recente de qualquer coisa registrada na task.
fn ultima_data(t: &Task) -> String {
    let datas = t.historico.iter().map(|e| e.em.as_str()).chain(t.execucoes.iter().map(|e| e.em.as_str())).chain(std::iter::once(t.criada_em.as_str()));
    datas.max().unwrap_or_default().to_string()
}

/// O que a task contribui para o histórico geral.
fn linhas_da_task(t: &Task) -> Vec<LinhaHistorico> {
    let linha = |em: &str, texto: String, tipo: &str| LinhaHistorico { em: em.to_string(), task: t.titulo.clone(), texto, tipo: tipo.to_string() };
    let mut linhas = vec![linha(&t.criada_em, "Task criada".into(), "etapa")];
    linhas.extend(t.historico.iter().map(|e| linha(&e.em, e.texto.clone(), "etapa")));
    linhas.extend(t.execucoes.iter().map(|e| {
        let texto = if e.ok {
            format!("{} · {}", e.acao.replace('_', " "), if e.modelo.is_empty() { e.ferramenta.nome().to_string() } else { e.modelo.clone() })
        } else {
            format!("{} falhou", e.acao.replace('_', " "))
        };
        linha(&e.em, texto, if e.ok { "ia" } else { "erro" })
    }));
    linhas.extend(t.revisoes.iter().map(|r| linha(&r.em, format!("Revisão {}: nota {:.1}, {} achado(s)", r.rodada, r.nota, r.achados.len()), "revisao")));
    linhas.extend(t.qa.iter().map(|q| {
        let passaram = q.resultados.iter().filter(|r| r.status == crate::modelo::StatusCriterio::Passou).count();
        linha(&q.em, format!("QA {}: {} de {} passaram", q.rodada, passaram, q.resultados.len()), "qa")
    }));
    linhas
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn resumo_tem_as_tasks_em_andamento_e_o_historico_de_todas() {
        let dir = std::env::temp_dir().join(format!("tfl-painel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::projeto::preparar(&dir, false).unwrap();
        let a = fluxo::criar_task(&dir, "Primeira").unwrap().task.id;
        let b = fluxo::criar_task(&dir, "Segunda").unwrap().task.id;
        fluxo::avancar(&dir, &a, "teste").unwrap();
        for _ in 0..5 {
            fluxo::avancar(&dir, &b, "teste").unwrap();
        }

        let r = resumo(&dir).unwrap();
        assert_eq!(r.tasks.len(), 1, "a Segunda está concluída");
        assert_eq!(r.concluidas, 1);
        let t = &r.tasks[0];
        assert_eq!((t.titulo.as_str(), t.etapa, t.indice), ("Primeira", Etapa::Planejar, 1));
        assert_eq!(t.proxima.as_deref(), Some("Implementar"));
        assert!(!t.gate_passou && t.pendentes > 0);
        assert!(r.historico.iter().any(|l| l.task == "Segunda" && l.texto.contains("Concluída")));
        assert!(r.historico.windows(2).all(|w| w[0].em >= w[1].em), "mais novas primeiro");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
