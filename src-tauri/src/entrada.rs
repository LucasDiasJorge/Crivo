//! A Entrada: as tasks do Jira e as issues do GitHub do projeto aberto, ao vivo.
//!
//! Uma thread (`iniciar`, chamada uma vez em main.rs) dorme até passar o intervalo
//! configurado (ou até alguém pedir "atualizar agora"), busca as duas fontes do projeto aberto, marca o que é novo ou mudou
//! desde a última busca e avisa a tela pelo evento "entrada".
//!
//! Por que perguntar de tempos em tempos (e não webhook)? Webhook exigiria
//! expor este PC na internet para o Jira e o GitHub chamarem. Com o intervalo
//! curto (padrão 60 s), na prática é ao vivo.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::armazem;
use crate::integracoes::{self, ItemExterno};
use crate::modelo::agora;

pub const EVENTO_ENTRADA: &str = "entrada";

/// Reabrir o projeto antes disto não busca de novo.
const RECENTE: Duration = Duration::from_secs(15);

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
    /// Há onde procurar (a conta do Jira ou o repositório), mesmo sem fonte no projeto?
    pub procura: bool,
    pub intervalo_segundos: u64,
}

#[derive(Default)]
struct Interno {
    pasta: Option<PathBuf>,
    visao: VisaoEntrada,
    /// chave → atualizado_em da busca anterior (para marcar o que mudou).
    vistos: HashMap<String, String>,
    ultima: Option<Instant>,
    /// "Atualizar agora": a thread busca já, sem esperar o intervalo.
    forcar: bool,
}

impl Interno {
    fn hora_de_buscar(&self, intervalo: Duration) -> bool {
        self.pasta.is_some() && (self.forcar || self.ultima.is_none_or(|u| u.elapsed() >= intervalo))
    }
}

/// Estado global (registrado em main.rs).
#[derive(Default)]
pub struct Entrada {
    interno: Mutex<Interno>,
    /// Acorda a thread (pedido de busca, projeto novo ou configuração mudada).
    acordar: Condvar,
}

impl Entrada {
    fn trava(&self) -> std::sync::MutexGuard<'_, Interno> {
        self.interno.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Passa a acompanhar este projeto (ao abri-lo) e já pede uma busca, a menos
    /// que ele tenha sido buscado agora mesmo (a tela reabre o projeto a cada ação).
    pub fn acompanhar(&self, pasta: PathBuf) {
        let mut i = self.trava();
        if i.pasta.as_ref() != Some(&pasta) {
            i.pasta = Some(pasta.clone());
            i.vistos.clear();
            i.visao = VisaoEntrada { pasta: pasta.display().to_string(), ..Default::default() };
            i.ultima = None;
        }
        i.forcar |= i.ultima.is_none_or(|u| u.elapsed() >= RECENTE);
        drop(i);
        self.acordar.notify_one();
    }

    pub fn atualizar_agora(&self) {
        self.trava().forcar = true;
        self.acordar.notify_one();
    }

    /// Dorme até a hora de buscar (ou até ser acordada). Devolve o projeto a
    /// buscar, ou `None` se acordou antes da hora (ex.: o intervalo mudou).
    fn esperar(&self, intervalo: Duration) -> Option<PathBuf> {
        let mut i = self.trava();
        if !i.hora_de_buscar(intervalo) {
            i = match i.ultima.filter(|_| i.pasta.is_some()) {
                Some(u) => self.acordar.wait_timeout(i, intervalo.saturating_sub(u.elapsed())).unwrap_or_else(|e| e.into_inner()).0,
                // Sem projeto aberto, não há o que buscar: dorme até abrirem um.
                None => self.acordar.wait(i).unwrap_or_else(|e| e.into_inner()),
            };
        }
        if !i.hora_de_buscar(intervalo) {
            return None;
        }
        i.forcar = false;
        i.pasta.clone()
    }

    pub fn ler(&self) -> VisaoEntrada {
        self.trava().visao.clone()
    }

    /// A Entrada de um projeto qualquer (o celular pode abrir um projeto
    /// diferente do que está na janela do PC). Se for o acompanhado, devolve o
    /// que já está em memória; se não, busca uma vez agora, sem mexer no que a
    /// janela do PC acompanha (por isso nada vem marcado como "mudou").
    pub fn ver_projeto(&self, dir_app: &Path, pasta: &Path) -> VisaoEntrada {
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
        VisaoEntrada { pasta: pasta.display().to_string(), itens, erros, atualizado_em: agora(), configurada, procura: tem_onde_procurar(dir_app, pasta), intervalo_segundos: intervalo }
    }
}

/// Busca o Jira e o GitHub configurados no projeto.
/// Devolve os itens, os erros de cada fonte e se há alguma fonte configurada.
fn buscar_fontes(dir_app: &Path, pasta: &Path) -> (Vec<ItemExterno>, Vec<String>, bool) {
    let fontes = armazem::ler_config(pasta).fontes;
    let configurada = !(fontes.jira_quadro.trim().is_empty() && fontes.jira_jql.trim().is_empty() && fontes.github_repositorio.trim().is_empty());
    let mut itens: Vec<ItemExterno> = Vec::new();
    let mut erros = Vec::new();
    if !fontes.jira_quadro.trim().is_empty() || !fontes.jira_jql.trim().is_empty() {
        match integracoes::jira::buscar(dir_app, &fontes) {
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

fn tem_onde_procurar(dir_app: &Path, pasta: &Path) -> bool {
    !integracoes::ler_config(dir_app).jira_url.trim().is_empty() || !armazem::ler_config(pasta).fontes.github_repositorio.trim().is_empty()
}

/// O que a pesquisa achou fora da Entrada.
#[derive(Serialize, Clone, Debug)]
pub struct Achados {
    pub itens: Vec<ItemDaEntrada>,
    /// Uma mensagem por fonte que falhou.
    pub erros: Vec<String>,
}

/// Procura no Jira inteiro e em todas as issues do repositório, sem olhar o quadro, a JQL
/// nem o filtro do projeto.
pub fn procurar(dir_app: &Path, pasta: &Path, texto: &str) -> Achados {
    let fontes = armazem::ler_config(pasta).fontes;
    let tem_jira = !integracoes::ler_config(dir_app).jira_url.trim().is_empty();
    let jira = if tem_jira { integracoes::jira::procurar(dir_app, texto) } else { Ok(Vec::new()) };
    let tasks = armazem::listar_tasks(pasta);
    let mut achados = Achados { itens: Vec::new(), erros: Vec::new() };
    for (fonte, resposta) in [("Jira", jira), ("GitHub", integracoes::procurar_github(&fontes, texto))] {
        match resposta {
            Ok(lista) => achados.itens.extend(lista.into_iter().map(|item| ItemDaEntrada { task_id: task_do_item(&tasks, &item.chave), mudou: false, item })),
            Err(e) => achados.erros.push(format!("{fonte}: {e}")),
        }
    }
    achados
}

/// Qual task já nasceu deste item (pelo vínculo gravado na task), se alguma.
fn task_do_item(tasks: &[crate::modelo::Task], chave: &str) -> Option<String> {
    tasks.iter().find(|t| t.origem.as_ref().map(|o| o.chave == chave).unwrap_or(false)).map(|t| t.id.clone())
}

/// Inicia a thread que mantém a Entrada em dia. Chame uma vez.
pub fn iniciar(app: AppHandle) {
    let Ok(dir_app) = app.path().app_config_dir() else { return };
    std::thread::spawn(move || {
        let entrada = app.state::<Entrada>();
        loop {
            // Relido a cada volta: mudar a configuração acorda a thread.
            let intervalo = Duration::from_secs(integracoes::ler_config(&dir_app).intervalo_segundos.max(15));
            let Some(pasta) = entrada.esperar(intervalo) else { continue };
            let visao = buscar(&dir_app, &pasta, &entrada, intervalo.as_secs());
            let _ = app.emit(EVENTO_ENTRADA, &visao);
        }
    });
}

/// Busca as duas fontes do projeto e monta a visão (guardando-a no estado).
fn buscar(dir_app: &Path, pasta: &Path, entrada: &Entrada, intervalo: u64) -> VisaoEntrada {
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
    i.visao = VisaoEntrada { pasta: pasta.display().to_string(), itens, erros, atualizado_em: agora(), configurada, procura: tem_onde_procurar(dir_app, pasta), intervalo_segundos: intervalo };
    i.visao.clone()
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn dorme_ate_ter_o_que_buscar() {
        let hora = Duration::from_secs(3600);
        let e = Arc::new(Entrada::default());
        // Sem projeto aberto, a thread dorme; abrir um a acorda.
        let (outra, (avisa, recebe)) = (e.clone(), std::sync::mpsc::channel());
        std::thread::spawn(move || avisa.send(outra.esperar(hora)));
        assert!(recebe.recv_timeout(Duration::from_millis(100)).is_err(), "sem projeto, nada a buscar");
        e.acompanhar("loja".into());
        assert_eq!(recebe.recv_timeout(Duration::from_secs(5)).unwrap(), Some(PathBuf::from("loja")));

        // Acabou de buscar: reabrir o projeto não busca de novo, pedir busca.
        e.trava().ultima = Some(Instant::now());
        e.acompanhar("loja".into());
        assert_eq!(e.esperar(Duration::from_millis(1)), Some("loja".into()), "o intervalo venceu");
        assert!(!e.trava().hora_de_buscar(hora));
        e.atualizar_agora();
        assert_eq!(e.esperar(hora), Some("loja".into()));
        // Outro projeto busca já.
        e.acompanhar("site".into());
        assert_eq!(e.esperar(hora), Some("site".into()));
    }
}
