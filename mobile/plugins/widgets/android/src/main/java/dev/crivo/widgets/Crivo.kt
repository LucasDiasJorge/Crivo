package dev.crivo.widgets

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL

/**
 * O que os três widgets compartilham: ler a conexão e o projeto que o app
 * guardou, falar com o Crivo do PC e montar os toques.
 *
 * O app (Rust, mobile/src-tauri) grava na pasta de dados (`context.dataDir`,
 * a mesma `app_config_dir` do Tauri no Android):
 * - `conexao.json`: o endereço do PC e o código de pareamento;
 * - `widget.json`: o projeto (e a task) abertos por último no app.
 *
 * A conversa é a mesma do app: `POST http://<pc>/api/<comando>` com o código no
 * cabeçalho `Authorization` e a versão do app em `Crivo-Versao` (veja
 * src-tauri/src/remoto.rs no app de mesa).
 */
object Crivo {
    const val ACAO_ATUALIZAR = "dev.crivo.widgets.ATUALIZAR"
    const val ACAO_AVANCAR = "dev.crivo.widgets.AVANCAR"
    private const val PORTA = 7420
    private const val VERSAO = "Crivo-Versao"

    data class Conexao(val endereco: String, val codigo: String, val versao: String)

    /** O resumo do projeto (painel.rs no PC) ou, se não deu, o que falta. */
    data class Dados(val painel: JSONObject?, val erro: String, val taskAberta: String?)

    private fun lerJson(context: Context, nome: String): JSONObject? =
        try {
            JSONObject(File(context.dataDir, nome).readText())
        } catch (e: Exception) {
            null
        }

    fun conexao(context: Context): Conexao? {
        val j = lerJson(context, "conexao.json") ?: return null
        val versao = context.packageManager.getPackageInfo(context.packageName, 0).versionName ?: ""
        val c = Conexao(j.optString("endereco"), j.optString("codigo"), versao)
        return if (c.endereco.isBlank() || c.codigo.isBlank()) null else c
    }

    private fun texto(j: JSONObject?, campo: String): String? =
        j?.optString(campo)?.takeIf { it.isNotBlank() && it != "null" }

    private fun url(c: Conexao, caminho: String): String {
        var e = c.endereco.trim().removePrefix("http://").trimEnd('/')
        if (!e.contains(':')) e += ":$PORTA"
        return "http://$e$caminho"
    }

    /** Um comando no PC. Erro do PC (4xx/5xx) vira exceção com a mensagem dele. */
    fun post(c: Conexao, comando: String, corpo: JSONObject): JSONObject {
        val con = URL(url(c, "/api/$comando")).openConnection() as HttpURLConnection
        try {
            con.requestMethod = "POST"
            con.connectTimeout = 5000
            con.readTimeout = 20000
            con.doOutput = true
            con.setRequestProperty("Authorization", "Bearer ${c.codigo.trim()}")
            con.setRequestProperty(VERSAO, c.versao)
            con.setRequestProperty("Content-Type", "application/json")
            con.outputStream.use { it.write(corpo.toString().toByteArray()) }
            val ok = con.responseCode in 200..299
            // Quem compara as versões é o PC. O que não diz a dele é de antes da 2.0.
            if (con.getHeaderField(VERSAO) == null) throw Exception("Atualize o Crivo do PC.")
            val resposta = (if (ok) con.inputStream else con.errorStream)?.bufferedReader()?.use { it.readText() } ?: ""
            if (!ok) {
                val msg = try { JSONObject(resposta).optString("erro") } catch (e: Exception) { "" }
                throw Exception(msg.ifBlank { "O PC respondeu com erro ${con.responseCode}." })
            }
            return JSONObject(resposta)
        } finally {
            con.disconnect()
        }
    }

    /** Busca o resumo do projeto aberto por último no app. */
    fun dados(context: Context): Dados {
        val c = conexao(context) ?: return Dados(null, "Abra o Crivo e conecte ao PC.", null)
        val contexto = lerJson(context, "widget.json")
        val pasta = texto(contexto, "pasta") ?: return Dados(null, "Abra um projeto no app Crivo.", null)
        return try {
            // O idioma do celular: o PC traduz os textos do resumo (etapas, histórico).
            val idioma = java.util.Locale.getDefault().language
            Dados(post(c, "painel_do_projeto", JSONObject().put("pasta", pasta).put("idioma", idioma)), "", texto(contexto, "task_id"))
        } catch (e: Exception) {
            Dados(null, e.message ?: "Não alcancei o PC.", null)
        }
    }

    /** A task que o widget de etapas mostra: a aberta no app, se estiver em andamento; senão a mais recente. */
    fun taskEscolhida(d: Dados): JSONObject? {
        val tasks = d.painel?.optJSONArray("tasks") ?: return null
        for (i in 0 until tasks.length()) {
            if (tasks.getJSONObject(i).optString("id") == d.taskAberta) return tasks.getJSONObject(i)
        }
        return if (tasks.length() > 0) tasks.getJSONObject(0) else null
    }

    /** Avança a task escolhida (só quando o gate passou: sem gate, é no app, com o motivo). */
    fun avancar(context: Context): String? {
        val c = conexao(context) ?: return "Conecte ao PC no app."
        val d = dados(context)
        val t = taskEscolhida(d) ?: return d.erro.ifBlank { "Nenhuma task em andamento." }
        if (!t.optBoolean("gate_passou")) return "O gate não passou: avance pelo app."
        return try {
            post(c, "avancar", JSONObject().put("pasta", d.painel!!.optString("pasta")).put("task_id", t.optString("id")).put("justificativa", ""))
            null
        } catch (e: Exception) {
            e.message ?: "Não consegui avançar."
        }
    }

    /** Toque no corpo do widget: abre o app. */
    fun abrirApp(context: Context): PendingIntent {
        val intent = context.packageManager.getLaunchIntentForPackage(context.packageName) ?: Intent()
        return PendingIntent.getActivity(context, 0, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    }

    /** Um botão do widget que manda uma ação para o próprio widget. */
    fun acao(context: Context, classe: Class<*>, acao: String): PendingIntent {
        val intent = Intent(context, classe).setAction(acao)
        return PendingIntent.getBroadcast(context, acao.hashCode() + classe.name.hashCode(), intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    }

    /** Pede a todos os widgets do Crivo que se atualizem (o app chama quando algo muda). */
    fun atualizarTodos(context: Context) {
        for (classe in listOf(ProgressoWidget::class.java, EtapasWidget::class.java, HistoricoWidget::class.java)) {
            context.sendBroadcast(Intent(context, classe).setAction(ACAO_ATUALIZAR))
        }
    }

    /** "2026-12-20T10:45:00-03:00" → "20/12 10:45". */
    fun dataCurta(iso: String): String =
        if (iso.length >= 16) "${iso.substring(8, 10)}/${iso.substring(5, 7)} ${iso.substring(11, 16)}" else iso
}
