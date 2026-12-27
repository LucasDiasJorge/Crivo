//! O widget do desktop: uma janelinha solta, sem moldura, que fica na área de
//! trabalho com a task aberta no Crivo: a etapa, o gate (com o botão de avançar)
//! e o que o agente está pensando, ao vivo.
//!
//! Por que uma janela do próprio app (e não o painel de Widgets do Windows 11)?
//! Aquele painel só aceita apps empacotados em MSIX com um provedor COM; uma
//! janela do Tauri é simples, funciona no Windows 10 e reusa o CSS e os temas.
//!
//! Ele lembra se estava aberto, onde e com que tamanho (`widgets.json` na pasta
//! do app) e volta assim na próxima vez. Os dados vêm de `painel.rs`.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Window};

use crate::erro::Resultado;
use crate::{aparencia, armazem};

const ARQUIVO: &str = "widgets.json";

/// O rótulo da janela no Tauri.
pub const ROTULO: &str = "widget";

/// Evento para o widget quando o projeto ou a task da janela principal muda.
pub const EVENTO_CONTEXTO: &str = "contexto";

/// Onde o widget fica e se está na frente das outras janelas. Vale também
/// fechado: ao abrir de novo, volta para o mesmo lugar.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct EstadoWidget {
    pub aberto: bool,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub largura: f64,
    pub altura: f64,
    pub sempre_na_frente: bool,
}

impl Default for EstadoWidget {
    fn default() -> Self {
        EstadoWidget { aberto: false, x: None, y: None, largura: 340.0, altura: 300.0, sempre_na_frente: true }
    }
}

/// O arquivo de quando havia três widgets: uma lista com os abertos.
#[derive(Deserialize)]
struct ArquivoAntigo {
    abertos: Vec<EstadoWidget>,
}

/// O projeto e a task abertos na janela principal (o widget mostra estes).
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

/// Ligado quando o app está fechando: aí o widget fecha sem perder o "aberto"
/// (para voltar na próxima vez).
static ENCERRANDO: AtomicBool = AtomicBool::new(false);

pub fn ler(dir_app: &Path) -> EstadoWidget {
    let texto = armazem::ler_ou_vazio(&dir_app.join(ARQUIVO));
    // Quem tinha algum dos três aberto fica com o de agora, no lugar do primeiro.
    if let Ok(antigo) = serde_json::from_str::<ArquivoAntigo>(&texto) {
        return antigo.abertos.into_iter().next().map(|w| EstadoWidget { aberto: true, ..w }).unwrap_or_default();
    }
    serde_json::from_str(&texto).unwrap_or_default()
}

fn gravar(dir_app: &Path, estado: &EstadoWidget) -> Resultado<()> {
    armazem::gravar(&dir_app.join(ARQUIVO), &serde_json::to_string_pretty(estado)?)
}

fn dir_app(app: &AppHandle) -> Resultado<std::path::PathBuf> {
    Ok(app.path().app_config_dir()?)
}

/// Cria a janela do widget (se já não existir).
fn abrir(app: &AppHandle, estado: &EstadoWidget) -> Resultado<()> {
    if app.get_webview_window(ROTULO).is_some() {
        return Ok(());
    }
    let salva = aparencia::ler(&dir_app(app)?);
    let mut construtor = WebviewWindowBuilder::new(app, ROTULO, WebviewUrl::App("widget.html".into()))
        .title("Crivo")
        .inner_size(estado.largura, estado.altura)
        .min_inner_size(260.0, 140.0)
        .decorations(false)
        .transparent(true)
        .skip_taskbar(true)
        .always_on_top(estado.sempre_na_frente)
        .initialization_script(aparencia::script_inicial(&salva));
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
pub fn alternar(app: &AppHandle) -> Resultado<bool> {
    let dir = dir_app(app)?;
    let estado = ler(&dir);
    let janela = app.get_webview_window(ROTULO);
    let aberto = janela.is_none();
    match janela {
        Some(janela) => {
            lembrar(&janela);
            janela.close()?;
        }
        None => abrir(app, &estado)?,
    }
    gravar(&dir, &EstadoWidget { aberto, ..ler(&dir) })?;
    Ok(aberto)
}

/// Fixa (ou solta) o widget na frente das outras janelas.
pub fn fixar(app: &AppHandle, sempre_na_frente: bool) -> Resultado<()> {
    let dir = dir_app(app)?;
    gravar(&dir, &EstadoWidget { sempre_na_frente, ..ler(&dir) })?;
    if let Some(janela) = app.get_webview_window(ROTULO) {
        janela.set_always_on_top(sempre_na_frente)?;
    }
    Ok(())
}

pub fn situacao(app: &AppHandle) -> Resultado<EstadoWidget> {
    Ok(ler(&dir_app(app)?))
}

/// Na abertura do app: reabre o widget, se ele estava aberto.
pub fn reabrir(app: &AppHandle) {
    let Ok(dir) = dir_app(app) else { return };
    let estado = ler(&dir);
    if estado.aberto {
        if let Err(e) = abrir(app, &estado) {
            eprintln!("Não consegui reabrir o widget: {e}");
        }
    }
}

/// Quanto o widget precisa ficar parado para a posição ser gravada.
const PARADO: Duration = Duration::from_millis(400);

/// O último movimento do widget. `Some` = já há uma thread esperando ele parar.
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
        let _ = app.run_on_main_thread(move || lembrar_se_aberto(&app2));
    });
}

fn lembrar_se_aberto(app: &AppHandle) {
    if let Some(janela) = app.get_webview_window(ROTULO) {
        lembrar(&janela);
    }
}

/// Guarda onde o widget está, para a próxima vez.
fn lembrar(janela: &WebviewWindow) {
    let (Ok(dir), Ok(escala)) = (dir_app(janela.app_handle()), janela.scale_factor()) else { return };
    let mut w = ler(&dir);
    if let Ok(p) = janela.outer_position() {
        let p = p.to_logical::<f64>(escala);
        (w.x, w.y) = (Some(p.x), Some(p.y));
    }
    if let Ok(t) = janela.inner_size() {
        let t = t.to_logical::<f64>(escala);
        (w.largura, w.altura) = (t.width, t.height);
    }
    let _ = gravar(&dir, &w);
}

/// O widget foi fechado por fora (Alt+F4): não reabre na próxima vez, a menos
/// que o app inteiro esteja fechando.
pub fn fechado(janela: &Window) {
    if ENCERRANDO.load(Ordering::SeqCst) {
        return;
    }
    let Ok(dir) = dir_app(janela.app_handle()) else { return };
    let _ = gravar(&dir, &EstadoWidget { aberto: false, ..ler(&dir) });
}

/// A janela principal fechou: fecha o widget (ele volta na próxima vez), senão o
/// app continuaria aberto só com ele.
pub fn encerrar(app: &AppHandle) {
    ENCERRANDO.store(true, Ordering::SeqCst);
    if let Some(janela) = app.get_webview_window(ROTULO) {
        // Se acabou de ser movido, a gravação ainda não tinha acontecido.
        lembrar(&janela);
        let _ = janela.close();
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_e_grava_e_aproveita_o_arquivo_dos_tres_widgets() {
        let dir = std::env::temp_dir().join(format!("tfl-widget-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(ler(&dir), EstadoWidget::default(), "sem arquivo: fechado");

        let estado = EstadoWidget { aberto: true, x: Some(10.0), y: Some(20.0), sempre_na_frente: false, ..Default::default() };
        gravar(&dir, &estado).unwrap();
        assert_eq!(ler(&dir), estado);

        // O arquivo das versões até a 1.3: a lista dos abertos.
        let antigo = r#"{"abertos":[{"tipo":"etapas","x":5.0,"y":6.0,"largura":400.0,"altura":250.0,"sempre_na_frente":false},{"tipo":"historico","x":null,"y":null,"largura":360.0,"altura":440.0,"sempre_na_frente":true}]}"#;
        std::fs::write(dir.join(ARQUIVO), antigo).unwrap();
        assert_eq!(ler(&dir), EstadoWidget { aberto: true, x: Some(5.0), y: Some(6.0), largura: 400.0, altura: 250.0, sempre_na_frente: false });
        std::fs::write(dir.join(ARQUIVO), r#"{"abertos":[]}"#).unwrap();
        assert!(!ler(&dir).aberto, "nenhum estava aberto");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
