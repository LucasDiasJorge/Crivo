//! Widgets do desktop: janelinhas soltas, sem moldura, que ficam na área de
//! trabalho mostrando o projeto aberto no Crivo:
//!
//! - **Progresso**: as tasks em andamento, a etapa e o gate de cada uma, e o
//!   que está rodando agora;
//! - **Avançar etapa**: a task aberta (ou outra escolhida), com o gate e o botão
//!   de avançar;
//! - **Histórico geral**: o que aconteceu em todas as tasks, das mais novas.
//!
//! Por que janelas do próprio app (e não o painel de Widgets do Windows 11)?
//! Aquele painel só aceita apps empacotados em MSIX com um provedor COM; uma
//! janela do Tauri é simples, funciona no Windows 10 e reusa o CSS e os temas.
//!
//! Cada widget lembra se estava aberto, onde e com que tamanho (`widgets.json`
//! na pasta do app) e volta assim na próxima vez. Os dados vêm de `painel.rs`.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Window};

use crate::erro::Resultado;
use crate::{aparencia, armazem};

const ARQUIVO: &str = "widgets.json";

/// Evento para os widgets quando o projeto ou a task da janela principal muda.
pub const EVENTO_CONTEXTO: &str = "contexto";

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum TipoWidget {
    Progresso,
    Etapas,
    Historico,
}

impl TipoWidget {
    pub const TODOS: [TipoWidget; 3] = [TipoWidget::Progresso, TipoWidget::Etapas, TipoWidget::Historico];

    pub fn id(self) -> &'static str {
        match self {
            TipoWidget::Progresso => "progresso",
            TipoWidget::Etapas => "etapas",
            TipoWidget::Historico => "historico",
        }
    }

    /// O rótulo da janela no Tauri (`widget-progresso`…).
    pub fn rotulo(self) -> String {
        format!("widget-{}", self.id())
    }

    pub fn do_rotulo(rotulo: &str) -> Option<TipoWidget> {
        TipoWidget::TODOS.into_iter().find(|t| t.rotulo() == rotulo)
    }

    fn titulo(self) -> &'static str {
        match self {
            TipoWidget::Progresso => "Crivo · Progresso",
            TipoWidget::Etapas => "Crivo · Avançar etapa",
            TipoWidget::Historico => "Crivo · Histórico geral",
        }
    }

    /// Tamanho inicial (largura, altura), em pixels lógicos.
    fn tamanho(self) -> (f64, f64) {
        match self {
            TipoWidget::Progresso => (340.0, 300.0),
            TipoWidget::Etapas => (340.0, 250.0),
            TipoWidget::Historico => (360.0, 440.0),
        }
    }
}

/// Um widget aberto: onde está e se fica na frente das outras janelas.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct EstadoWidget {
    pub tipo: TipoWidget,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub largura: f64,
    pub altura: f64,
    pub sempre_na_frente: bool,
}

impl EstadoWidget {
    fn novo(tipo: TipoWidget) -> Self {
        let (largura, altura) = tipo.tamanho();
        EstadoWidget { tipo, x: None, y: None, largura, altura, sempre_na_frente: true }
    }
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct ConfigWidgets {
    pub abertos: Vec<EstadoWidget>,
}

/// O que a tela de widgets mostra.
#[derive(Serialize, Clone, Debug)]
pub struct SituacaoWidget {
    pub tipo: TipoWidget,
    pub aberto: bool,
    pub sempre_na_frente: bool,
}

/// O projeto e a task abertos na janela principal (os widgets mostram estes).
#[derive(Serialize, Clone, Default, Debug)]
pub struct ContextoAtual {
    pub pasta: Option<String>,
    pub task_id: Option<String>,
}

#[derive(Default)]
pub struct Contexto(pub Mutex<ContextoAtual>);

impl Contexto {
    pub fn ler(&self) -> ContextoAtual {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn definir(&self, novo: ContextoAtual) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = novo;
    }
}

/// Ligado quando o app está fechando: aí os widgets fecham sem sair da lista
/// (para voltarem na próxima vez).
static ENCERRANDO: AtomicBool = AtomicBool::new(false);

pub fn ler(dir_app: &Path) -> ConfigWidgets {
    serde_json::from_str(&armazem::ler_ou_vazio(&dir_app.join(ARQUIVO))).unwrap_or_default()
}

fn gravar(dir_app: &Path, config: &ConfigWidgets) -> Resultado<()> {
    armazem::gravar(&dir_app.join(ARQUIVO), &serde_json::to_string_pretty(config)?)
}

fn dir_app(app: &AppHandle) -> Resultado<std::path::PathBuf> {
    Ok(app.path().app_config_dir()?)
}

/// Cria a janela do widget (se já não existir).
fn abrir(app: &AppHandle, estado: &EstadoWidget) -> Resultado<()> {
    if app.get_webview_window(&estado.tipo.rotulo()).is_some() {
        return Ok(());
    }
    let salva = aparencia::ler(&dir_app(app)?);
    // O widget.html é um só; o tipo vai num script, antes da página carregar.
    let script = format!("{}\nwindow.__WIDGET__ = {:?};", aparencia::script_inicial(&salva), estado.tipo.id());
    let mut construtor = WebviewWindowBuilder::new(app, estado.tipo.rotulo(), WebviewUrl::App("widget.html".into()))
        .title(estado.tipo.titulo())
        .inner_size(estado.largura, estado.altura)
        .min_inner_size(260.0, 160.0)
        .decorations(false)
        .transparent(true)
        .skip_taskbar(true)
        .always_on_top(estado.sempre_na_frente)
        .initialization_script(&script);
    if let (Some(x), Some(y)) = (estado.x, estado.y) {
        construtor = construtor.position(x, y);
    }
    // Igual à janela principal: sem a superfície branca por trás da página.
    #[cfg(windows)]
    let construtor = construtor.no_redirection_bitmap(true);
    construtor.build()?;
    Ok(())
}

/// Abre o widget se estiver fechado, fecha se estiver aberto. Devolve se ficou aberto.
pub fn alternar(app: &AppHandle, tipo: TipoWidget) -> Resultado<bool> {
    let dir = dir_app(app)?;
    let mut config = ler(&dir);
    if let Some(janela) = app.get_webview_window(&tipo.rotulo()) {
        config.abertos.retain(|w| w.tipo != tipo);
        gravar(&dir, &config)?;
        janela.close()?;
        return Ok(false);
    }
    let estado = config.abertos.iter().find(|w| w.tipo == tipo).cloned().unwrap_or_else(|| EstadoWidget::novo(tipo));
    abrir(app, &estado)?;
    config.abertos.retain(|w| w.tipo != tipo);
    config.abertos.push(estado);
    gravar(&dir, &config)?;
    Ok(true)
}

/// Fixa (ou solta) o widget na frente das outras janelas.
pub fn fixar(app: &AppHandle, tipo: TipoWidget, sempre_na_frente: bool) -> Resultado<()> {
    let dir = dir_app(app)?;
    let mut config = ler(&dir);
    if let Some(w) = config.abertos.iter_mut().find(|w| w.tipo == tipo) {
        w.sempre_na_frente = sempre_na_frente;
    }
    gravar(&dir, &config)?;
    if let Some(janela) = app.get_webview_window(&tipo.rotulo()) {
        janela.set_always_on_top(sempre_na_frente)?;
    }
    Ok(())
}

pub fn situacao(app: &AppHandle) -> Resultado<Vec<SituacaoWidget>> {
    let config = ler(&dir_app(app)?);
    Ok(TipoWidget::TODOS
        .into_iter()
        .map(|tipo| {
            let salvo = config.abertos.iter().find(|w| w.tipo == tipo);
            SituacaoWidget { tipo, aberto: app.get_webview_window(&tipo.rotulo()).is_some(), sempre_na_frente: salvo.map(|w| w.sempre_na_frente).unwrap_or(true) }
        })
        .collect())
}

/// Na abertura do app: reabre os widgets que estavam abertos.
pub fn reabrir(app: &AppHandle) {
    let Ok(dir) = dir_app(app) else { return };
    for estado in ler(&dir).abertos {
        if let Err(e) = abrir(app, &estado) {
            eprintln!("Não consegui reabrir o widget {}: {e}", estado.tipo.id());
        }
    }
}

/// Quanto o widget precisa ficar parado para a posição ser gravada.
const PARADO: Duration = Duration::from_millis(400);

/// O último movimento de um widget. `Some` = já há uma thread esperando ele parar.
static MOVENDO: Mutex<Option<Instant>> = Mutex::new(None);

/// O widget foi movido ou redimensionado. O sistema avisa a cada pixel: em vez de
/// gravar o arquivo dezenas de vezes por segundo, grava uma vez, quando parar.
pub fn mexeu(janela: &Window) {
    let movendo = || MOVENDO.lock().unwrap_or_else(|e| e.into_inner());
    if movendo().replace(Instant::now()).is_some() {
        return;
    }
    let app = janela.app_handle().clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(PARADO);
            let mut ultimo = movendo();
            if ultimo.map_or(true, |u| u.elapsed() >= PARADO) {
                *ultimo = None;
                break;
            }
        }
        // Na thread da janela, como os outros eventos: nunca dois gravando juntos.
        let app2 = app.clone();
        let _ = app.run_on_main_thread(move || lembrar_todos(&app2));
    });
}

fn lembrar_todos(app: &AppHandle) {
    for tipo in TipoWidget::TODOS {
        if let Some(janela) = app.get_webview_window(&tipo.rotulo()) {
            lembrar(&janela, tipo);
        }
    }
}

/// Guarda onde o widget está, para a próxima vez.
fn lembrar(janela: &WebviewWindow, tipo: TipoWidget) {
    let app = janela.app_handle();
    let (Ok(dir), Ok(escala)) = (dir_app(app), janela.scale_factor()) else { return };
    let mut config = ler(&dir);
    let Some(w) = config.abertos.iter_mut().find(|w| w.tipo == tipo) else { return };
    if let Ok(p) = janela.outer_position() {
        let p = p.to_logical::<f64>(escala);
        (w.x, w.y) = (Some(p.x), Some(p.y));
    }
    if let Ok(t) = janela.inner_size() {
        let t = t.to_logical::<f64>(escala);
        (w.largura, w.altura) = (t.width, t.height);
    }
    let _ = gravar(&dir, &config);
}

/// O widget foi fechado por fora (Alt+F4): sai da lista, a menos que o app
/// inteiro esteja fechando.
pub fn esquecer(janela: &Window) {
    if ENCERRANDO.load(Ordering::SeqCst) {
        return;
    }
    let Some(tipo) = TipoWidget::do_rotulo(janela.label()) else { return };
    let Ok(dir) = dir_app(janela.app_handle()) else { return };
    let mut config = ler(&dir);
    config.abertos.retain(|w| w.tipo != tipo);
    let _ = gravar(&dir, &config);
}

/// A janela principal fechou: fecha os widgets (sem tirá-los da lista), senão o
/// app continuaria aberto só com eles.
pub fn fechar_todos(app: &AppHandle) {
    ENCERRANDO.store(true, Ordering::SeqCst);
    // Se um deles acabou de ser movido, a gravação ainda não tinha acontecido.
    lembrar_todos(app);
    for tipo in TipoWidget::TODOS {
        if let Some(janela) = app.get_webview_window(&tipo.rotulo()) {
            let _ = janela.close();
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn rotulo_vai_e_volta_e_config_le_e_grava() {
        for t in TipoWidget::TODOS {
            assert_eq!(TipoWidget::do_rotulo(&t.rotulo()), Some(t));
        }
        assert_eq!(TipoWidget::do_rotulo("main"), None);

        let dir = std::env::temp_dir().join(format!("tfl-widgets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(ler(&dir).abertos.is_empty(), "sem arquivo: nenhum aberto");
        let mut c = ConfigWidgets::default();
        c.abertos.push(EstadoWidget { x: Some(10.0), y: Some(20.0), ..EstadoWidget::novo(TipoWidget::Historico) });
        gravar(&dir, &c).unwrap();
        let lido = ler(&dir);
        assert_eq!(lido.abertos[0].tipo, TipoWidget::Historico);
        assert_eq!((lido.abertos[0].x, lido.abertos[0].largura), (Some(10.0), 360.0));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
