package dev.crivo.widgets

import android.app.Activity
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin

/** A ponte com o Rust do app: só "atualizem-se" (chamado por `atualizar` em src/lib.rs). */
@TauriPlugin
class WidgetsPlugin(private val activity: Activity) : Plugin(activity) {
    @Command
    fun atualizar(invoke: Invoke) {
        Crivo.atualizarTodos(activity)
        invoke.resolve()
    }
}
