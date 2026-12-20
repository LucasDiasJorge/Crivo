//! Crivo para celular: um controle remoto do Crivo do PC.
//!
//! O celular não roda o Claude nem lê projetos: tudo acontece no PC. Este lado
//! só guarda a conexão (endereço + código) e leva cada pedido da tela ao PC.
//!
//! ```text
//! tela (mobile/src/*.ts) ──invoke──▶ comandos daqui ──HTTP (Wi-Fi)──▶ remoto.rs no PC ──▶ fluxo.rs
//! ```
//!
//! Por que passar pelo Rust em vez de `fetch` na tela? O Android bloqueia HTTP
//! sem criptografia nas WebViews de apps; o Rust não tem esse bloqueio, nem CORS.

mod cliente;

use serde_json::Value;
use tauri::{AppHandle, Manager};

use cliente::Conexao;

/// Pasta de dados do app no celular (onde fica `conexao.json`).
fn dir_app(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path().app_config_dir().map_err(|e| e.to_string())
}

fn conexao_atual(app: &AppHandle) -> Result<Conexao, String> {
    cliente::carregar(&dir_app(app)?).ok_or_else(|| "Conecte ao PC primeiro.".to_string())
}

/// A conexão guardada, se houver (a tela pula o "Conectar").
#[tauri::command(async, rename_all = "snake_case")]
fn conexao_salva(app: AppHandle) -> Option<Conexao> {
    dir_app(&app).ok().and_then(|d| cliente::carregar(&d))
}

/// Confere o endereço e o código com o PC e, se der certo, guarda.
#[tauri::command(rename_all = "snake_case")]
async fn conectar(app: AppHandle, endereco: String, codigo: String) -> Result<Value, String> {
    let conexao = Conexao { endereco, codigo };
    // HTTP bloqueia: vai para uma thread própria, sem travar a tela.
    let c = conexao.clone();
    let resposta = tauri::async_runtime::spawn_blocking(move || c.get("/api/ping")).await.map_err(|e| e.to_string())??;
    cliente::gravar(&dir_app(&app)?, &conexao)?;
    Ok(resposta)
}

/// Esquece a conexão (para conectar em outro PC ou com outro código).
#[tauri::command(async, rename_all = "snake_case")]
fn esquecer(app: AppHandle) -> Result<(), String> {
    cliente::esquecer(&dir_app(&app)?);
    Ok(())
}

/// Leva um comando ao PC: os mesmos nomes e argumentos do app de mesa.
#[tauri::command(rename_all = "snake_case")]
async fn chamar(app: AppHandle, comando: String, args: Value) -> Result<Value, String> {
    let conexao = conexao_atual(&app)?;
    tauri::async_runtime::spawn_blocking(move || conexao.post(&format!("/api/{comando}"), &args)).await.map_err(|e| e.to_string())?
}

/// O progresso da execução de IA em andamento no PC (só as linhas a partir de `desde`).
#[tauri::command(rename_all = "snake_case")]
async fn progresso(app: AppHandle, desde: usize) -> Result<Value, String> {
    let conexao = conexao_atual(&app)?;
    tauri::async_runtime::spawn_blocking(move || conexao.get(&format!("/api/progresso?desde={desde}"))).await.map_err(|e| e.to_string())?
}

/// Ponto de entrada. No Android, a macro gera a função que a parte Java chama.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let construtor = tauri::Builder::default();
    // A câmera para ler o QR code do PC (Celular › Ligar). O plugin só existe
    // no Android/iOS: aqui no PC (onde este código também compila) fica de fora.
    #[cfg(mobile)]
    let construtor = construtor.plugin(tauri_plugin_barcode_scanner::init());
    construtor
        .invoke_handler(tauri::generate_handler![conexao_salva, conectar, esquecer, chamar, progresso])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o Crivo (celular)");
}
