package dev.crivo.widgets

import android.content.Context
import android.graphics.Typeface
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.style.StyleSpan
import android.view.View
import android.widget.RemoteViews

/** Histórico: as 6 coisas mais recentes em todas as tasks do projeto. */
class HistoricoWidget : CrivoWidget() {
    private val linhas = intArrayOf(R.id.crivo_h1, R.id.crivo_h2, R.id.crivo_h3, R.id.crivo_h4, R.id.crivo_h5, R.id.crivo_h6)

    override fun desenhar(context: Context, dados: Crivo.Dados): RemoteViews {
        val v = RemoteViews(context.packageName, R.layout.crivo_widget_historico)
        topo(context, v, dados)
        val historico = dados.painel?.optJSONArray("historico")
        for ((i, id) in linhas.withIndex()) {
            val l = if (historico != null && i < historico.length()) historico.getJSONObject(i) else null
            if (l == null) {
                v.setViewVisibility(id, View.GONE)
                continue
            }
            val quando = Crivo.dataCurta(l.optString("em"))
            val texto = SpannableStringBuilder(quando).append("  ${l.optString("texto")}\n${l.optString("task")}")
            texto.setSpan(StyleSpan(Typeface.BOLD), 0, quando.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
            v.setTextViewText(id, texto)
            v.setViewVisibility(id, View.VISIBLE)
        }
        return v
    }
}
