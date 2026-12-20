//! A Entrada: as tasks do Jira e as issues do GitHub do projeto aberto, ao vivo.
//!
//! Uma thread (`iniciar`, chamada uma vez em main.rs) acorda a cada segundo e,
//! quando passa o intervalo configurado (ou quando alguém pede "atualizar
//! agora"), busca as duas fontes do projeto aberto, marca o que é novo ou mudou
//! desde a última busca e avisa a tela pelo evento "entrada".
//!
//! Por que perguntar de tempos em tempos (e não webhook)? Webhook exigiria
//! expor este PC na internet para o Jira e o GitHub chamarem. Com o intervalo
//! curto (padrão 60 s), na prática é ao vivo.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::armazem;
use crate::integracoes::{self, ItemExterno};
use crate::modelo::agora;

pub const EVENTO_ENTRADA: &str = "entrada";

/// Um item da Entrada, com o que o app sabe dele.
#[derive(Serialize, Clone, Debug)]
pub struct ItemDaEntrada {
    #[serde(flatten)]
    pub item: ItemExterno,
    /// A task que já nasceu deste item, se houver.
    pub task_id: Option<String>,
    /// Novo ou alterado desde a busca anterior.
    pub mudou: bool,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct VisaoEntrada {
    /// O projeto a que esta Entrada se refere.
    pub pasta: String,
    pub itens: Vec<ItemDaEntrada>,
    /// Uma mensagem por fonte que falhou (a outra continua aparecendo).
    pub erros: Vec<String>,
    pub atualizado_em: String,
    /// O projeto tem alguma fonte configurada?
    pub configurada: bool,
    pub intervalo_segundos: u64,
}

#[derive(Default)]
struct Interno {
    pasta: Option<PathBuf>,
    visao: VisaoEntrada,
    /// chave → atualizado_em da busca anterior (para marcar o que mudou).
    vistos: HashMap<String, String>,
    ultima: Option<Instant>,
}

/// Estado global (registrado em main.rs).
#[derive(Default)]
pub struct Entrada {
    interno: Mutex<Interno>,
    /// "Atualizar agora": a thread busca na próxima volta, sem esperar o intervalo.
    forcar: AtomicBool,
}

impl Entrada {
    fn trava(&self) -> std::sync::MutexGuard<'_, Interno> {
        self.interno.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Passa a acompanhar este projeto (ao abri-lo) e já pede uma busca.
    pub fn acompanhar(&self, pasta: PathBuf) {
        let mut i = self.trava();
        if i.pasta.as_ref() != Some(&pasta) {
            i.pasta = Some(pasta.clone());
            i.vistos.clear();
            i.visao = VisaoEntrada { pasta: pasta.display().to_string(), ..Default::default() };
        }
        drop(i);
        self.forcar.store(true, Ordering::SeqCst);
    }

    pub fn atualizar_agora(&self) {
        self.forcar.store(true, Ordering::SeqCst);
    }

    pub fn ler(&self) -> VisaoEntrada {
        self.trava().visao.clone()
    }

    /// A Entrada de um projeto qualquer (o celular pode abrir um projeto
    /// diferente do que está na janela do PC). Se for o acompanhado, devolve o
    /// que já está em memória; se não, busca uma vez agora, sem mexer no que a
    /// janela do PC acompanha (por isso nada vem marcado como "mudou").
    pub fn ver_projeto(&self, dir_app: &std::path::Path, pasta: &std::path::Path) -> VisaoEntrada {
        if self.trava().pasta.as_deref() == Some(pasta) {
            return self.ler();
        }
        let intervalo = integracoes::ler_config(dir_app).intervalo_segundos.max(15);
        let (itens, erros, configurada) = buscar_fontes(dir_app, pasta);
        let tasks = armazem::listar_tasks(pasta);
        let itens = itens
            .into_iter()
            .map(|item| ItemDaEntrada { task_id: task_do_item(&tasks, &item.chave), mudou: false, item })
            .collect();
        VisaoEntrada { pasta: pasta.display().to_string(), itens, erros, atualizado_em: agora(), configurada, intervalo_segundos: intervalo }
    }
}

/// Busca o Jira e o GitHub configurados no projeto.
/// Devolve os itens, os erros de cada fonte e se há alguma fonte configurada.
fn buscar_fontes(dir_app: &std::path::Path, pasta: &std::path::Path) -> (Vec<ItemExterno>, Vec<String>, bool) {
    let fontes = armazem::ler_config(pasta).fontes;
    let configurada = !(fontes.jira_quadro.trim().is_empty() && fontes.jira_jql.trim().is_empty() && fontes.github_repositorio.trim().is_empty());
    let mut itens: Vec<ItemExterno> = Vec::new();
    let mut erros = Vec::new();
    if !fontes.jira_quadro.trim().is_empty() || !fontes.jira_jql.trim().is_empty() {
        match integracoes::buscar_jira(dir_app, &fontes) {
            Ok(lista) => itens.extend(lista),
            Err(e) => erros.push(format!("Jira: {e}")),
        }
    }
    match integracoes::buscar_github(&fontes) {
        Ok(lista) => itens.extend(lista),
        Err(e) => erros.push(format!("GitHub: {e}")),
    }
    (itens, erros, configurada)
}

/// Qual task já nasceu deste item (pelo vínculo gravado na task), se alguma.
fn task_do_item(tasks: &[crate::modelo::Task], chave: &str) -> Option<String> {
    tasks.iter().find(|t| t.origem.as_ref().map(|o| o.chave == chave).unwrap_or(false)).map(|t| t.id.clone())
}

/// Inicia a thread que mantém a Entrada em dia. Chame uma vez.
pub fn iniciar(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(1));
        let Ok(dir_app) = app.path().app_config_dir() else { continue };
        let intervalo = Duration::from_secs(integracoes::ler_config(&dir_app).intervalo_segundos.max(15));
        let entrada = app.state::<Entrada>();
        let (pasta, vencido) = {
            let i = entrada.trava();
            (i.pasta.clone(), i.ultima.map(|u| u.elapsed() >= intervalo).unwrap_or(true))
        };
        let Some(pasta) = pasta else { continue };
        if !(vencido || entrada.forcar.swap(false, Ordering::SeqCst)) {
            continue;
        }
        let visao = buscar(&dir_app, &pasta, &entrada, intervalo.as_secs());
        let _ = app.emit(EVENTO_ENTRADA, &visao);
    });
}

/// Busca as duas fontes do projeto e monta a visão (guardando-a no estado).
fn buscar(dir_app: &std::path::Path, pasta: &std::path::Path, entrada: &Entrada, intervalo: u64) -> VisaoEntrada {
    let (itens, erros, configurada) = buscar_fontes(dir_app, pasta);
    // Quais itens já viraram task (pelo vínculo gravado na task).
    let tasks = armazem::listar_tasks(pasta);

    let mut i = entrada.trava();
    // Outro projeto foi aberto enquanto buscávamos: esta busca não vale mais.
    if i.pasta.as_deref() != Some(pasta) {
        return i.visao.clone();
    }
    let primeira = i.vistos.is_empty();
    let itens: Vec<ItemDaEntrada> = itens
        .into_iter()
        .map(|item| {
            let mudou = !primeira && i.vistos.get(&item.chave).map(|antes| antes != &item.atualizado_em).unwrap_or(true);
            ItemDaEntrada { task_id: task_do_item(&tasks, &item.chave), mudou, item }
        })
        .collect();
    // Só esquece o que viu quando a fonte respondeu (um erro não marca tudo como novo depois).
    if erros.is_empty() {
        i.vistos = itens.iter().map(|x| (x.item.chave.clone(), x.item.atualizado_em.clone())).collect();
    }
    i.ultima = Some(Instant::now());
    i.visao = VisaoEntrada { pasta: pasta.display().to_string(), itens, erros, atualizado_em: agora(), configurada, intervalo_segundos: intervalo };
    i.visao.clone()
}
