package dev.crivo.widgets

import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.widget.RemoteViews
import kotlin.concurrent.thread

/**
 * A base dos três widgets: buscar os dados fora da thread principal e desenhar.
 * Cada widget só diz como desenhar (`desenhar`) e, se quiser, trata uma ação.
 */
abstract class CrivoWidget : AppWidgetProvider() {

    abstract fun desenhar(context: Context, dados: Crivo.Dados): RemoteViews

    /** Uma ação própria do widget (ex.: AVANCAR). Devolve um aviso para mostrar, ou null. */
    open fun agir(context: Context, acao: String): String? = null

    override fun onUpdate(context: Context, gerente: AppWidgetManager, ids: IntArray) = atualizar(context, ids, null)

    override fun onReceive(context: Context, intent: Intent) {
        super.onReceive(context, intent)
        val acao = intent.action ?: return
        if (acao == Crivo.ACAO_ATUALIZAR || acao == Crivo.ACAO_AVANCAR) atualizar(context, ids(context), acao)
    }

    private fun ids(context: Context): IntArray =
        AppWidgetManager.getInstance(context).getAppWidgetIds(ComponentName(context, javaClass))

    /** A rede não pode rodar na thread principal: `goAsync` segura o recebedor vivo. */
    private fun atualizar(context: Context, ids: IntArray, acao: String?) {
        if (ids.isEmpty()) return
        val pendente = goAsync()
        thread {
            try {
                if (acao != null && acao != Crivo.ACAO_ATUALIZAR) agir(context, acao)
                val dados = Crivo.dados(context)
                val gerente = AppWidgetManager.getInstance(context)
                for (id in ids) gerente.updateAppWidget(id, desenhar(context, dados))
            } finally {
                pendente.finish()
            }
        }
    }

    /** O topo comum: o nome do projeto, o ↻ e o toque que abre o app. */
    protected fun topo(context: Context, v: RemoteViews, dados: Crivo.Dados) {
        v.setTextViewText(R.id.crivo_projeto, dados.painel?.optString("projeto") ?: dados.erro)
        v.setOnClickPendingIntent(R.id.crivo_raiz, Crivo.abrirApp(context))
        v.setOnClickPendingIntent(R.id.crivo_atualizar, Crivo.acao(context, javaClass, Crivo.ACAO_ATUALIZAR))
    }
}
