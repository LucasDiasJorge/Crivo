package dev.crivo.widgets

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.job.JobInfo
import android.app.job.JobScheduler
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.os.Build
import org.json.JSONObject

/**
 * As notificações: um agente terminou, falhou ou perguntou algo no PC.
 *
 * O PC não alcança o celular: é o celular que pergunta "o que há de novo?"
 * (`avisos_novos`, em src-tauri/src/avisos.rs). Quem pergunta:
 * - `AcompanharServico`, a cada 15 s, enquanto roda o que você pediu pelo celular;
 * - `ConferirAvisos`, a cada 15 min (o mínimo do Android), para o resto.
 */
object Avisos {
    const val CANAL_ACOMPANHAR = "crivo_acompanhar"
    private const val CANAL_AVISOS = "crivo_avisos"
    private const val TRABALHO = 7420

    /** O app está aberto na sua frente? Então a tela dele já mostra o que aconteceu. */
    @Volatile
    var naFrente = false

    private fun guardado(context: Context): SharedPreferences = context.getSharedPreferences("crivo_avisos", Context.MODE_PRIVATE)

    fun ligado(context: Context): Boolean = guardado(context).getBoolean("ligado", false)

    private fun gerente(context: Context): NotificationManager = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager

    /** O Android deixa o app notificar? (Do 13 em diante, é você quem deixa.) */
    fun permitido(context: Context): Boolean = gerente(context).areNotificationsEnabled()

    fun ligar(context: Context) {
        guardado(context).edit().putBoolean("ligado", true).apply()
        criarCanais(context)
        agendar(context)
    }

    fun desligar(context: Context) {
        guardado(context).edit().clear().apply()
        agendador(context).cancel(TRABALHO)
        context.stopService(Intent(context, AcompanharServico::class.java))
    }

    private fun agendador(context: Context): JobScheduler = context.getSystemService(Context.JOB_SCHEDULER_SERVICE) as JobScheduler

    private fun agendar(context: Context) {
        val trabalho = JobInfo.Builder(TRABALHO, ComponentName(context, ConferirAvisos::class.java))
            .setPeriodic(15 * 60 * 1000L)
            .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
            .setPersisted(true) // continua depois de reiniciar o celular
            .build()
        agendador(context).schedule(trabalho)
    }

    /** Começa a acompanhar de perto. Só dá para começar com o app na frente. */
    fun acompanhar(context: Context) {
        if (!ligado(context) || !permitido(context)) return
        val intent = Intent(context, AcompanharServico::class.java)
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) context.startForegroundService(intent) else context.startService(intent)
        } catch (e: IllegalStateException) {
            // O Android não deixou (ex.: o limite do dia). O `ConferirAvisos` continua.
        }
    }

    /**
     * Pergunta ao PC o que há de novo e notifica. Devolve se ele ainda está ocupado, ou
     * `null` se não deu para falar com ele. É rede: fora da thread principal.
     */
    @Synchronized
    fun buscar(context: Context): Boolean? {
        val conexao = Crivo.conexao(context) ?: return null
        val g = guardado(context)
        // Na primeira conversa com um PC, o que já aconteceu lá não é novidade.
        val conhecido = g.getString("pc", null) == conexao.endereco
        val pedido = JSONObject()
            .put("sessao", if (conhecido) g.getString("sessao", "") else "")
            .put("desde", if (conhecido) g.getLong("ultimo", 0) else 0)
            .put("idioma", java.util.Locale.getDefault().language)
        val r = try {
            Crivo.post(conexao, "avisos_novos", pedido)
        } catch (e: Exception) {
            return null
        }
        if (!ligado(context)) return null // você desligou enquanto ele respondia
        g.edit().putString("pc", conexao.endereco).putString("sessao", r.optString("sessao")).putLong("ultimo", r.optLong("ultimo")).apply()
        val avisos = r.optJSONArray("avisos")
        if (conhecido && !naFrente && avisos != null) {
            for (i in 0 until avisos.length()) mostrar(context, avisos.getJSONObject(i))
        }
        return r.optBoolean("ocupado")
    }

    private fun mostrar(context: Context, aviso: JSONObject) {
        val texto = aviso.optString("texto")
        val n = construtor(context, CANAL_AVISOS)
            .setContentTitle(aviso.optString("titulo"))
            .setContentText(texto)
            .setStyle(Notification.BigTextStyle().bigText(texto))
            .setSubText(aviso.optString("projeto"))
            .setAutoCancel(true)
            .build()
        // Uma por task: a mais nova troca a anterior.
        gerente(context).notify("${aviso.optString("pasta")}/${aviso.optString("task_id")}", 1, n)
    }

    /** O ícone e o toque que abre o app, comuns às duas notificações. */
    fun construtor(context: Context, canal: String): Notification.Builder {
        criarCanais(context)
        @Suppress("DEPRECATION")
        val b = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) Notification.Builder(context, canal) else Notification.Builder(context)
        return b.setSmallIcon(R.drawable.crivo_aviso).setContentIntent(Crivo.abrirApp(context))
    }

    private fun criarCanais(context: Context) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        gerente(context).createNotificationChannel(NotificationChannel(CANAL_AVISOS, context.getString(R.string.crivo_canal_avisos), NotificationManager.IMPORTANCE_DEFAULT))
        gerente(context).createNotificationChannel(NotificationChannel(CANAL_ACOMPANHAR, context.getString(R.string.crivo_canal_acompanhar), NotificationManager.IMPORTANCE_LOW))
    }
}
