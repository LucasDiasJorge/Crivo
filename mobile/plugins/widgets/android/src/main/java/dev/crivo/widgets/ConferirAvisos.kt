package dev.crivo.widgets

import android.app.job.JobParameters
import android.app.job.JobService
import kotlin.concurrent.thread

/** De 15 em 15 minutos, o que aconteceu no PC sem ter sido pedido por este celular. */
class ConferirAvisos : JobService() {
    override fun onStartJob(params: JobParameters): Boolean {
        thread {
            Avisos.buscar(this)
            jobFinished(params, false)
        }
        return true
    }

    /** O Android mandou parar: a próxima vez já está agendada. */
    override fun onStopJob(params: JobParameters): Boolean = false
}
