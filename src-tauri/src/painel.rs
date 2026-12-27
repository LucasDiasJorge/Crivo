//! O resumo do projeto para o widget do PC e os do Android: as tasks em andamento (com a etapa e o
//! gate de cada uma), o que está rodando e o histórico geral (todas as tasks).
//!
//! Um resumo só, em JSON, para os dois lados: o widget do desktop (uma janelinha
//! do Tauri, `widget.rs`) e os do Android (código nativo no app do celular,
//! que pede isto ao PC pelo Wi-Fi). Só leitura: nada aqui grava.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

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
    /// O que está rodando agora: o título, a última linha e o que o agente está pensando,
    /// do mais novo para o mais antigo (vêm do diário: `remoto::Diario::no_painel`).
    pub executando: Option<String>,
    pub ultima_linha: String,
    pub pensamentos: Vec<String>,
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
    /// Sem a etapa Planejar.
    pub pequena: bool,
    pub gate_passou: bool,
    /// Checagens que travam e ainda não passaram.
    pub pendentes: usize,
    /// A próxima etapa (para o botão "Avançar"), se houver.
    pub proxima: Option<String>,
    pub custo_usd: f64,
    pub custo_incompleto: bool,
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

/// Por quanto tempo um resumo serve a quem mais perguntar em seguida (o widget daqui e os do celular).
/// Uma mudança feita pelo Crivo o invalida na hora (`armazem::versao`); o prazo é
/// para o que muda por fora (você editando o código).
const VALE_POR: Duration = Duration::from_secs(3);

struct Guardado {
    projeto: PathBuf,
    versao: u64,
    quando: Instant,
    resumo: ResumoPainel,
}

static GUARDADO: Mutex<Option<Guardado>> = Mutex::new(None);

/// Como `resumo`, mas quem pergunta junto divide a mesma leitura: a
/// trava fica presa enquanto o primeiro lê, e os outros recebem o que ele leu.
pub fn resumo_dividido(projeto: &Path) -> Resultado<ResumoPainel> {
    let mut guardado = GUARDADO.lock().unwrap_or_else(|e| e.into_inner());
    // Antes de ler: se algo for gravado durante a leitura, ela já não vale depois.
    let versao = armazem::versao();
    if let Some(g) = guardado.as_ref().filter(|g| g.projeto == projeto && g.versao == versao && g.quando.elapsed() < VALE_POR) {
        return Ok(g.resumo.clone());
    }
    let resumo = resumo(projeto)?;
    *guardado = Some(Guardado { projeto: projeto.to_path_buf(), versao, quando: Instant::now(), resumo: resumo.clone() });
    Ok(resumo)
}

/// Monta o resumo lendo as tasks do projeto (os gates são avaliados agora).
pub fn resumo(projeto: &Path) -> Resultado<ResumoPainel> {
    crate::git::sem_repetir(|| montar(projeto))
}

fn montar(projeto: &Path) -> Resultado<ResumoPainel> {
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
            pequena: t.pequena,
            gate_passou: gate.passou,
            pendentes: gate.checagens.iter().filter(|c| !c.ok && c.nivel == crate::gates::Nivel::Bloqueia).count(),
            proxima: t.proxima_etapa().map(|e| e.nome().to_string()),
            custo_usd: t.custo_total(),
            custo_incompleto: t.custo_incompleto(),
            mexida_em: ultima_data(t),
        });
    }
    tasks.sort_by(|a, b| b.mexida_em.cmp(&a.mexida_em));

    let mut historico: Vec<LinhaHistorico> = todas.iter().flat_map(linhas_da_task).collect();
    historico.sort_by(|a, b| b.em.cmp(&a.em));
    historico.truncate(LINHAS_HISTORICO);

    Ok(ResumoPainel {
        projeto: crate::workspace::nome(projeto),
        pasta: projeto.display().to_string(),
        tasks,
        concluidas,
        executando: None,
        ultima_linha: String::new(),
        pensamentos: Vec::new(),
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
    // A rodada que um reject abriu não é um teste: o reject já tem a linha dele.
    linhas.extend(t.qa.iter().filter(|q| !t.rodada_de_reject(q.rodada)).map(|q| {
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

    /// Abrir uma task ou atualizar os widgets não pode repetir a mesma leitura do
    /// Git: no Windows, cada processo custa dezenas de milissegundos.
    #[test]
    fn le_o_git_uma_vez_so() {
        let dir = std::env::temp_dir().join(format!("crivo-painel-git-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            let s = std::process::Command::new("git").args(["-c", "user.name=T", "-c", "user.email=t@exemplo.com"]).args(args).current_dir(&dir).output().unwrap();
            assert!(s.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&s.stderr));
        };
        git(&["init", "-q", "-b", "main"]);
        std::fs::write(dir.join("a.txt"), "1\n").unwrap();
        git(&["add", "a.txt"]);
        git(&["commit", "-q", "-m", "a"]);
        git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
        git(&["checkout", "-q", "-b", "tarefa"]);
        std::fs::write(dir.join("a.txt"), "2\n").unwrap();
        crate::projeto::preparar(&dir, false).unwrap();
        fluxo::salvar_ambiente(&dir, None, "SENHA=segredo-de-teste\n").unwrap();
        let ids: Vec<String> = (0..6)
            .map(|i| {
                let id = fluxo::criar_task(&dir, &format!("Task {i}")).unwrap().task.id;
                fluxo::avancar(&dir, &id, "teste").unwrap();
                fluxo::avancar(&dir, &id, "teste").unwrap();
                id
            })
            .collect();

        let processos = |f: &dyn Fn()| {
            let antes = crate::git::PROCESSOS.with(|n| n.get());
            f();
            crate::git::PROCESSOS.with(|n| n.get()) - antes
        };
        let abrir_task = processos(&|| assert!(fluxo::abrir_task(&dir, &ids[0]).unwrap().diff_estatistica.contains("a.txt")));
        let abrir_projeto = processos(&|| assert_eq!(crate::projeto::resumo(&dir).branch.as_deref(), Some("tarefa")));
        let widgets = processos(&|| assert_eq!(resumo(&dir).unwrap().tasks.len(), 6));
        println!("processos do git: abrir a task {abrir_task}, abrir o projeto {abrir_projeto}, widgets com 6 tasks {widgets}");
        assert!(abrir_task <= 11 && abrir_projeto <= 3 && widgets <= 11, "{abrir_task}, {abrir_projeto}, {widgets}");

        // Os widgets dividem a leitura, mas uma mudança do Crivo aparece na hora.
        assert_eq!(resumo_dividido(&dir).unwrap().tasks.len(), 6);
        // (Os outros testes também gravam, e isso invalida: basta uma das vezes.)
        assert!((0..50).any(|_| processos(&|| assert_eq!(resumo_dividido(&dir).unwrap().tasks.len(), 6)) == 0));
        fluxo::apagar_task(&dir, &ids[0]).unwrap();
        assert_eq!(resumo_dividido(&dir).unwrap().tasks.len(), 5);
        // E o que muda por fora aparece na operação seguinte (nada fica na memória).
        std::fs::write(dir.join("b.txt"), "novo\n").unwrap();
        assert!(fluxo::abrir_task(&dir, &ids[1]).unwrap().diff_estatistica.contains("b.txt"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
