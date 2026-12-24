//! Com a janela minimizada, o Crivo devolve memória ao Windows.
//!
//! O WebView2 guarda caches de imagem, de código e de desenho para a tela ficar
//! rápida. Minimizado, isso só ocupa RAM: o app pede o nível baixo de memória, e o
//! WebView solta o que consegue refazer. Nada para de funcionar (os eventos e a
//! execução em andamento continuam), e ao voltar o nível volta ao normal.
//!
//! Fora do Windows, não faz nada.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{Manager, Window};

static DESCANSANDO: AtomicBool = AtomicBool::new(false);

/// Minimizar e restaurar chegam como mudança de tamanho.
pub fn ao_mudar_de_tamanho(janela: &Window) {
    let minimizada = janela.is_minimized().unwrap_or(false);
    if DESCANSANDO.swap(minimizada, Ordering::SeqCst) == minimizada {
        return; // só redimensionou
    }
    if let Some(webview) = janela.app_handle().get_webview_window(janela.label()) {
        definir_memoria(&webview, minimizada);
    }
}

#[cfg(windows)]
fn definir_memoria(janela: &tauri::WebviewWindow, baixa: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL};
    use windows_core::Interface;

    let nivel = if baixa { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL };
    // Um WebView2 antigo não tem esta interface: fica como sempre foi.
    let _ = janela.with_webview(move |w| unsafe {
        if let Ok(webview) = w.controller().CoreWebView2().and_then(|v| v.cast::<ICoreWebView2_19>()) {
            let _ = webview.SetMemoryUsageTargetLevel(nivel);
        }
    });
}

#[cfg(not(windows))]
fn definir_memoria(_janela: &tauri::WebviewWindow, _baixa: bool) {}
