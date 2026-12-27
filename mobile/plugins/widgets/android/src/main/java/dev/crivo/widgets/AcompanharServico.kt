package dev.crivo.widgets

import android.app.Service
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import kotlin.concurrent.thread

/**
 * Enquanto o PC roda o que você pediu pelo celular: pergunta a cada 15 s e avisa no fim,
 * mesmo com o app fechado. Para sozinho quando o PC termina.
 */
class AcompanharServico : Service() {
    @Volatile
    private var ativo: Thread? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val aviso = Avisos.construtor(this, Avisos.CANAL_ACOMPANHAR)
            .setContentTitle(getString(R.string.crivo_acompanhando))
            .setOngoing(true)
            .build()
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) startForeground(NOTIFICACAO, aviso, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC) else startForeground(NOTIFICACAO, aviso)
        } catch (e: IllegalStateException) {
            // O Android recusou (o limite de 6 horas do dia): fica só o `ConferirAvisos`.
            stopSelf()
            return START_NOT_STICKY
        }
        if (ativo == null) ativo = thread { acompanhar() }
        return START_NOT_STICKY
    }

    private fun acompanhar() {
        var semResposta = 0
        try {
            Avisos.buscar(this) // com um PC novo, marca de onde começar
            while (Avisos.ligado(this)) {
                Thread.sleep(INTERVALO_MS)
                when (Avisos.buscar(this)) {
                    false -> break
                    true -> semResposta = 0
                    // O Wi-Fi pode cair por um instante; depois de alguns minutos, desiste.
                    null -> if (++semResposta >= DESISTE_EM) break
                }
            }
        } catch (e: InterruptedException) {
            return // o serviço foi parado
        }
        stopSelf()
    }

    /** Android 15: o tempo do dia acabou, e o serviço tem segundos para sair. */
    override fun onTimeout(startId: Int, fgsType: Int) = stopSelf()

    override fun onDestroy() {
        ativo?.interrupt()
        ativo = null
        super.onDestroy()
    }

    private companion object {
        const val NOTIFICACAO = 7420
        const val INTERVALO_MS = 15_000L
        const val DESISTE_EM = 12
    }
}
