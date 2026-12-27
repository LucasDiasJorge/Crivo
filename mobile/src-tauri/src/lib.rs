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
///
/// Com `manter` ("Manter conectado"), troca o código por um token do aparelho,
/// que continua valendo quando o PC gerar um código novo. `nome` aparece no PC,
/// na lista de celulares conectados.
#[tauri::command(rename_all = "snake_case")]
async fn conectar(app: AppHandle, endereco: String, codigo: String, manter: Option<bool>, nome: Option<String>) -> Result<Value, String> {
    let manter = manter.unwrap_or(false);
    let mut conexao = Conexao { endereco, codigo, manter: false };
    // HTTP bloqueia: vai para uma thread própria, sem travar a tela.
    let c = conexao.clone();
    let (resposta, token) = tauri::async_runtime::spawn_blocking(move || -> Result<(Value, Option<String>), String> {
        let resposta = c.get("/api/ping")?;
        let token = if manter {
            let r = c.post("/api/manter_conectado", &serde_json::json!({ "nome": nome.unwrap_or_default() }))?;
            Some(r["token"].as_str().ok_or("O PC não devolveu o token.")?.to_string())
        } else {
            None
        };
        Ok((resposta, token))
    })
    .await
    .map_err(|e| e.to_string())??;
    if let Some(token) = token {
        conexao.codigo = token;
        conexao.manter = true;
    }
    cliente::gravar(&dir_app(&app)?, &conexao)?;
    atualizar_widgets(&app);
    Ok(resposta)
}

/// O projeto (e a task) abertos agora: os widgets da tela inicial mostram estes.
/// Vai para `widget.json`, ao lado da `conexao.json` (o código nativo lê os dois).
#[tauri::command(async, rename_all = "snake_case")]
fn contexto_widget(app: AppHandle, pasta: Option<String>, task_id: Option<String>) -> Result<(), String> {
    let dir = dir_app(&app)?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let texto = serde_json::json!({ "pasta": pasta, "task_id": task_id }).to_string();
    std::fs::write(dir.join("widget.json"), texto).map_err(|e| e.to_string())?;
    atualizar_widgets(&app);
    Ok(())
}

/// Pede aos widgets que busquem os dados de novo (só existe no celular).
fn atualizar_widgets(_app: &AppHandle) {
    #[cfg(mobile)]
    tauri_plugin_crivo_widgets::atualizar(_app);
}

/// As notificações deste celular: "situacao", "ligar", "desligar" ou "acompanhar" (o
/// que você acabou de pedir ao PC). `null` onde não há (fora do Android).
#[tauri::command(async, rename_all = "snake_case")]
fn avisos(_app: AppHandle, acao: String) -> Result<Value, String> {
    let _pedido = match acao.as_str() {
        "situacao" => "avisosSituacao",
        "ligar" => "avisosLigar",
        "desligar" => "avisosDesligar",
        "acompanhar" => "avisosAcompanhar",
        _ => return Err("Pedido desconhecido.".into()),
    };
    #[cfg(mobile)]
    return Ok(tauri_plugin_crivo_widgets::avisos(&_app, _pedido));
    #[cfg(not(mobile))]
    Ok(Value::Null)
}

/// Esquece a conexão (para conectar em outro PC ou com outro código).
/// Com "Manter conectado", pede também ao PC que apague o token deste celular
/// (se o PC não responder, o token fica lá até você desconectar pelo PC).
#[tauri::command(async, rename_all = "snake_case")]
fn esquecer(app: AppHandle) -> Result<(), String> {
    let dir = dir_app(&app)?;
    if let Some(conexao) = cliente::carregar(&dir).filter(|c| c.manter) {
        let _ = conexao.post_com_limite("/api/esquecer_este_aparelho", &Value::Null, 5);
    }
    cliente::esquecer(&dir);
    atualizar_widgets(&app);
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
    let construtor = construtor.plugin(tauri_plugin_barcode_scanner::init()).plugin(tauri_plugin_crivo_widgets::init());
    construtor
        .invoke_handler(tauri::generate_handler![conexao_salva, conectar, esquecer, chamar, progresso, contexto_widget, avisos])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o Crivo (celular)");
}
