package dev.crivo.widgets

import android.content.Context
import android.view.View
import android.widget.RemoteViews

/**
 * Avançar etapa: a task aberta no app (ou a mais recente), a etapa, o gate e o
 * botão. Com o gate liberado, o botão avança aqui mesmo; sem, abre o app (lá
 * se escreve o motivo, que fica no histórico).
 */
class EtapasWidget : CrivoWidget() {
    /** O último aviso (ex.: não deu para avançar), mostrado até a próxima ação. */
    private var aviso: String? = null

    override fun agir(context: Context, acao: String): String? {
        if (acao == Crivo.ACAO_AVANCAR) aviso = Crivo.avancar(context)
        return aviso
    }

    override fun desenhar(context: Context, dados: Crivo.Dados): RemoteViews {
        val v = RemoteViews(context.packageName, R.layout.crivo_widget_etapas)
        topo(context, v, dados)
        val t = Crivo.taskEscolhida(dados)
        if (t == null) {
            v.setTextViewText(R.id.crivo_task, dados.erro.ifBlank { "Nenhuma task em andamento." })
            v.setViewVisibility(R.id.crivo_etapa, View.GONE)
            v.setViewVisibility(R.id.crivo_gate, View.GONE)
            v.setViewVisibility(R.id.crivo_avancar, View.GONE)
            return v
        }
        val proxima = t.optString("proxima").takeIf { it.isNotBlank() && it != "null" }
        val passou = t.optBoolean("gate_passou")
        val pendentes = t.optInt("pendentes")
        v.setTextViewText(R.id.crivo_task, t.optString("titulo"))
        v.setTextViewText(R.id.crivo_etapa, if (proxima != null) "${t.optString("nome_etapa")} → $proxima" else t.optString("nome_etapa"))
        v.setTextViewText(R.id.crivo_gate, aviso ?: if (passou) "Gate liberado." else "Gate com $pendentes pendência${if (pendentes == 1) "" else "s"}.")
        v.setViewVisibility(R.id.crivo_etapa, View.VISIBLE)
        v.setViewVisibility(R.id.crivo_gate, View.VISIBLE)
        v.setViewVisibility(R.id.crivo_avancar, if (proxima != null) View.VISIBLE else View.GONE)
        if (proxima != null) {
            v.setTextViewText(R.id.crivo_avancar, if (passou) "Avançar para $proxima →" else "Abrir para avançar")
            v.setOnClickPendingIntent(R.id.crivo_avancar, if (passou) Crivo.acao(context, javaClass, Crivo.ACAO_AVANCAR) else Crivo.abrirApp(context))
        }
        aviso = null
        return v
    }
}
