//! Os widgets do Crivo na tela inicial do Android.
//!
//! O trabalho fica no código nativo (android/src/main/java/dev/crivo/widgets):
//! cada widget pede ao PC o resumo do projeto (`painel_do_projeto`, o mesmo dos
//! widgets do desktop) com a conexão que o app guardou (`conexao.json`) e o
//! projeto aberto por último no app (`widget.json`, gravado por mobile/src-tauri).
//!
//! Daqui, o app pede "atualizem-se" quando algo muda (`atualizar`) e cuida das
//! notificações do que acontece no PC (`avisos`, em Avisos.kt).

use tauri::plugin::{Builder, TauriPlugin};
use tauri::{AppHandle, Runtime};

#[cfg(target_os = "android")]
use tauri::Manager;

#[cfg(target_os = "android")]
struct Widgets<R: Runtime>(tauri::plugin::PluginHandle<R>);

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("crivo-widgets")
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            {
                let handle = _api.register_android_plugin("dev.crivo.widgets", "WidgetsPlugin")?;
                _app.manage(Widgets(handle));
            }
            Ok(())
        })
        .build()
}

/// Pede aos widgets da tela inicial que busquem os dados de novo.
/// Fora do Android, não faz nada.
pub fn atualizar<R: Runtime>(_app: &AppHandle<R>) {
    #[cfg(target_os = "android")]
    if let Some(w) = _app.try_state::<Widgets<R>>() {
        let _ = w.0.run_mobile_plugin::<serde_json::Value>("atualizar", ());
    }
}

/// As notificações neste celular. `pedido`: `avisosSituacao`, `avisosLigar`,
/// `avisosDesligar` ou `avisosAcompanhar`. Fora do Android, não há: `null`.
pub fn avisos<R: Runtime>(_app: &AppHandle<R>, _pedido: &str) -> serde_json::Value {
    #[cfg(target_os = "android")]
    if let Some(w) = _app.try_state::<Widgets<R>>() {
        return w.0.run_mobile_plugin(_pedido, ()).unwrap_or_default();
    }
    serde_json::Value::Null
}
