//! O aviso do Windows (a notificação do canto da tela) quando um agente termina,
//! falha ou faz uma pergunta. Quem decide se avisa é a tela, que sabe se você
//! está olhando para ela (`src/componentes/aviso-do-sistema.ts`); aqui só se mostra.
//!
//! Não há ajuste no Crivo: o Windows já deixa desligar os avisos de um app em
//! Configurações › Notificações.

use tauri::{AppHandle, Manager};

use crate::erro::Resultado;

/// Traz a janela principal para a frente (minimizada ou atrás das outras).
pub fn trazer_para_a_frente(app: &AppHandle) {
    if let Some(janela) = app.get_webview_window("main") {
        let _ = janela.unminimize();
        let _ = janela.set_focus();
    }
}

/// Mostra o aviso. Clicar nele traz o Crivo para a frente.
#[cfg(windows)]
pub fn avisar(app: &AppHandle, titulo: &str, texto: &str) -> Resultado<()> {
    use tauri_winrt_notification::Toast;

    // O Windows só aceita avisos de quem tem um atalho no menu Iniciar com este id,
    // que o instalador cria. Em desenvolvimento não há atalho: vale o do PowerShell.
    let id = if tauri::is_dev() { Toast::POWERSHELL_APP_ID } else { app.config().identifier.as_str() };
    let app2 = app.clone();
    Toast::new(id)
        .title(titulo)
        .text1(texto)
        .on_activated(move |_| {
            trazer_para_a_frente(&app2);
            Ok(())
        })
        .show()
        .map_err(|e| crate::regra!("O Windows não mostrou o aviso: {e}"))
}

#[cfg(not(windows))]
pub fn avisar(_app: &AppHandle, _titulo: &str, _texto: &str) -> Resultado<()> {
    Ok(())
}
