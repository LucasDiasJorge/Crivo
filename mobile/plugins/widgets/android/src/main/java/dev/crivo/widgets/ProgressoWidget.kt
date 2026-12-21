package dev.crivo.widgets

import android.content.Context
import android.graphics.Typeface
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.style.StyleSpan
import android.view.View
import android.widget.RemoteViews

/** Progresso: até 4 tasks em andamento, com a etapa e o gate, e o que está rodando. */
class ProgressoWidget : CrivoWidget() {
    private val linhas = intArrayOf(R.id.crivo_t1, R.id.crivo_t2, R.id.crivo_t3, R.id.crivo_t4)

    override fun desenhar(context: Context, dados: Crivo.Dados): RemoteViews {
        val v = RemoteViews(context.packageName, R.layout.crivo_widget_progresso)
        topo(context, v, dados)
        val p = dados.painel
        val tasks = p?.optJSONArray("tasks")
        for ((i, id) in linhas.withIndex()) {
            val t = if (tasks != null && i < tasks.length()) tasks.getJSONObject(i) else null
            if (t == null) {
                v.setViewVisibility(id, View.GONE)
                continue
            }
            val titulo = t.optString("titulo")
            val pendentes = t.optInt("pendentes")
            val gate = if (t.optBoolean("gate_passou")) "gate liberado" else "$pendentes pendência${if (pendentes == 1) "" else "s"} no gate"
            val texto = SpannableStringBuilder(titulo).append("\n${t.optString("nome_etapa")} · $gate")
            texto.setSpan(StyleSpan(Typeface.BOLD), 0, titulo.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
            v.setTextViewText(id, texto)
            v.setViewVisibility(id, View.VISIBLE)
        }
        val rodando = p?.optString("executando")?.takeIf { it.isNotBlank() && it != "null" }
        v.setViewVisibility(R.id.crivo_rodando, if (rodando != null) View.VISIBLE else View.GONE)
        if (rodando != null) v.setTextViewText(R.id.crivo_rodando, "Rodando: $rodando\n${p.optString("ultima_linha")}")
        v.setTextViewText(
            R.id.crivo_rodape,
            if (p == null) "" else if (tasks == null || tasks.length() == 0) "Nenhuma task em andamento." else "${p.optInt("concluidas")} concluída(s) · ${tasks.length()} em andamento",
        )
        return v
    }
}
