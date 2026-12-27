package dev.crivo.widgets

import android.Manifest
import android.app.Activity
import android.content.pm.PackageManager
import android.os.Build
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import kotlin.concurrent.thread

/** A ponte com o Rust do app: os widgets e as notificações (veja src/lib.rs). */
@TauriPlugin
class WidgetsPlugin(private val activity: Activity) : Plugin(activity) {
    @Command
    fun atualizar(invoke: Invoke) {
        Crivo.atualizarTodos(activity)
        invoke.resolve()
    }

    @Command
    fun avisosSituacao(invoke: Invoke) = situacao(invoke)

    @Command
    fun avisosLigar(invoke: Invoke) {
        Avisos.ligar(activity)
        thread { Avisos.buscar(activity) } // daqui em diante é que conta
        // Do Android 13 em diante, notificar pede licença. Você responde e a tela confere de novo.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU && activity.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
            activity.runOnUiThread { activity.requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), PEDIDO) }
        }
        situacao(invoke)
    }

    @Command
    fun avisosDesligar(invoke: Invoke) {
        Avisos.desligar(activity)
        situacao(invoke)
    }

    /** Você pediu uma execução por aqui: avisa quando ela acabar, mesmo com o app fechado. */
    @Command
    fun avisosAcompanhar(invoke: Invoke) {
        Avisos.acompanhar(activity)
        invoke.resolve()
    }

    private fun situacao(invoke: Invoke) {
        val r = JSObject()
        r.put("ligado", Avisos.ligado(activity))
        r.put("permitido", Avisos.permitido(activity))
        invoke.resolve(r)
    }

    override fun onResume() {
        Avisos.naFrente = true
    }

    override fun onPause() {
        Avisos.naFrente = false
    }

    private companion object {
        const val PEDIDO = 7420
    }
}
