package com.lalocf.funkvault

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import java.io.File
import java.io.FileOutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLDecoder
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.ConcurrentLinkedQueue

/** Una descarga de la cola. */
class DownloadJob(
    val id: String,
    var url: String,
    val fileName: String?,
    val title: String,
    val destDir: String,
) {
    @Volatile var status: String = "queued" // queued | running | done | error | cancelled
    @Volatile var done: Long = 0
    @Volatile var total: Long = 0
    @Volatile var path: String = ""
    @Volatile var name: String = ""
    @Volatile var error: String = ""
    @Volatile var cancelled: Boolean = false
    @Volatile var partPath: String = ""
    val created: Long = System.currentTimeMillis()
}

/**
 * Servicio en primer plano: descarga en segundo plano aunque salgas de la app,
 * una descarga a la vez, con notificación de progreso.
 */
class DownloadService : Service() {

    companion object {
        const val CHANNEL = "funkvault_downloads"
        const val CHANNEL_DONE = "funkvault_done"
        const val ONGOING_ID = 4200
        const val EXTRA_OPEN = "fv_open_path"

        val jobs = ConcurrentHashMap<String, DownloadJob>()
        private val queue = ConcurrentLinkedQueue<DownloadJob>()
        @Volatile private var worker: Thread? = null

        fun enqueue(ctx: Context, job: DownloadJob) {
            jobs[job.id] = job
            queue.add(job)
            val intent = Intent(ctx, DownloadService::class.java)
            ContextCompat.startForegroundService(ctx, intent)
        }

        fun cancel(id: String) {
            jobs[id]?.let {
                it.cancelled = true
                if (it.status == "queued") it.status = "cancelled"
            }
        }

        fun clearFinished() {
            jobs.values.removeAll { it.status == "done" || it.status == "error" || it.status == "cancelled" }
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        createChannels(this)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val notif = progressNotification("Preparando descarga…", 0, 0, true)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(ONGOING_ID, notif, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC)
        } else {
            startForeground(ONGOING_ID, notif)
        }
        synchronized(DownloadService::class.java) {
            if (worker?.isAlive != true) {
                worker = Thread { runQueue() }.also { it.start() }
            }
        }
        return START_NOT_STICKY
    }

    private fun runQueue() {
        while (true) {
            val job = queue.poll() ?: break
            if (job.cancelled) {
                job.status = "cancelled"
                continue
            }
            job.status = "running"
            try {
                download(job)
            } catch (e: Exception) {
                job.status = if (job.cancelled) "cancelled" else "error"
                job.error = e.message ?: "Error desconocido"
                if (job.partPath.isNotEmpty()) File(job.partPath).delete()
            }
            notifyFinished(job)
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) {
            stopForeground(STOP_FOREGROUND_REMOVE)
        } else {
            @Suppress("DEPRECATION")
            stopForeground(true)
        }
        stopSelf()
    }

    // ---------- Descarga ----------

    private fun open(urlStr: String): HttpURLConnection {
        var url = urlStr
        repeat(10) {
            val c = URL(url).openConnection() as HttpURLConnection
            c.instanceFollowRedirects = false
            c.connectTimeout = 20000
            c.readTimeout = 60000
            c.setRequestProperty(
                "User-Agent",
                "Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Mobile Safari/537.36 FunkVault/0.3"
            )
            val code = c.responseCode
            if (code in 300..399) {
                val loc = c.getHeaderField("Location") ?: throw Exception("Redirección sin destino")
                url = URL(URL(url), loc).toString()
                c.disconnect()
            } else {
                return c
            }
        }
        throw Exception("Demasiadas redirecciones")
    }

    private fun nameFrom(c: HttpURLConnection, job: DownloadJob): String {
        val cd = c.getHeaderField("Content-Disposition") ?: ""
        Regex("filename\\*=(?:UTF-8'')?\"?([^\";]+)", RegexOption.IGNORE_CASE).find(cd)?.let {
            return URLDecoder.decode(it.groupValues[1], "UTF-8")
        }
        Regex("filename=\"?([^\";]+)", RegexOption.IGNORE_CASE).find(cd)?.let { return it.groupValues[1] }
        job.fileName?.takeIf { it.isNotBlank() }?.let { return it }
        val last = c.url.path.substringAfterLast('/')
        if (last.contains('.')) return URLDecoder.decode(last, "UTF-8")
        return job.title.ifBlank { "mod" } + ".zip"
    }

    private fun clean(name: String): String =
        name.replace(Regex("[\\\\/:*?\"<>|]"), "_").trim().trim('.').ifBlank { "archivo" }.take(150)

    /** Google Drive a veces responde con una página para confirmar; armamos el enlace del botón. */
    private fun driveConfirmUrl(html: String, original: String): String? {
        if (!original.contains("drive.usercontent.google.com") && !original.contains("drive.google.com")) return null
        val id = Regex("[?&]id=([a-zA-Z0-9_-]+)").find(original)?.groupValues?.get(1) ?: return null
        val action = Regex("<form[^>]+action=[\"']([^\"']+)[\"']", RegexOption.IGNORE_CASE).find(html)
            ?.groupValues?.get(1)?.replace("&amp;", "&")
            ?: return null
        val params = linkedMapOf("id" to id, "export" to "download", "confirm" to "t")
        Regex("<input[^>]+name=[\"']([^\"']+)[\"'][^>]+value=[\"']([^\"']*)[\"']", RegexOption.IGNORE_CASE)
            .findAll(html).forEach { params[it.groupValues[1]] = it.groupValues[2] }
        val base = if (action.startsWith("http")) action else "https://drive.usercontent.google.com/download"
        val query = params.entries.joinToString("&") {
            it.key + "=" + java.net.URLEncoder.encode(it.value, "UTF-8")
        }
        return base + (if (base.contains("?")) "&" else "?") + query
    }

    private fun download(job: DownloadJob, attempt: Int = 0) {
        val c = open(job.url)
        val code = c.responseCode
        if (code >= 400) throw Exception("El servidor respondió $code")
        val type = c.contentType ?: ""
        job.total = c.contentLengthLong.coerceAtLeast(0)

        // ¿Página web en vez de archivo?
        if (type.startsWith("text/html")) {
            val html = c.inputStream.bufferedReader().use { it.readText().take(3_000_000) }
            c.disconnect()
            val next = driveConfirmUrl(html, job.url)
            if (next != null && attempt < 2) {
                job.url = next
                return download(job, attempt + 1)
            }
            val lower = html.lowercase()
            throw Exception(
                when {
                    lower.contains("quota") || lower.contains("too many users") ->
                        "Google Drive dice que el archivo superó su límite de descargas. Intenta más tarde."
                    lower.contains("accounts.google.com") -> "El archivo de Drive es privado."
                    else -> "El enlace abrió una página web en vez del archivo. Descárgalo desde el navegador y ábrelo con FunkVault."
                }
            )
        }

        val dir = File(job.destDir)
        dir.mkdirs()
        val base = clean(nameFrom(c, job))
        var out = File(dir, base)
        var n = 1
        while (out.exists()) {
            val dot = base.lastIndexOf('.')
            out = if (dot > 0) File(dir, base.substring(0, dot) + " ($n)" + base.substring(dot)) else File(dir, "$base ($n)")
            n++
        }
        val part = File(dir, ".${out.name}.part")
        job.partPath = part.absolutePath
        job.name = out.name
        job.path = out.absolutePath

        var lastUpdate = 0L
        c.inputStream.use { input ->
            FileOutputStream(part).use { output ->
                val buf = ByteArray(256 * 1024)
                while (true) {
                    if (job.cancelled) throw Exception("Descarga cancelada")
                    val r = input.read(buf)
                    if (r < 0) break
                    output.write(buf, 0, r)
                    job.done += r
                    val now = System.currentTimeMillis()
                    if (now - lastUpdate > 600) {
                        lastUpdate = now
                        updateProgress(job)
                    }
                }
            }
        }
        c.disconnect()
        if (!part.renameTo(out)) {
            part.copyTo(out, overwrite = true)
            part.delete()
        }
        if (job.total <= 0) job.total = job.done
        job.status = "done"
    }

    // ---------- Notificaciones ----------

    private fun openAppIntent(path: String?, requestCode: Int): PendingIntent {
        val intent = Intent(this, MainActivity::class.java)
        intent.flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP
        if (path != null) intent.putExtra(EXTRA_OPEN, path)
        return PendingIntent.getActivity(
            this, requestCode, intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
    }

    private fun progressNotification(title: String, done: Long, total: Long, indeterminate: Boolean) =
        NotificationCompat.Builder(this, CHANNEL)
            .setSmallIcon(android.R.drawable.stat_sys_download)
            .setContentTitle(title)
            .setContentText(
                if (total > 0) "${mb(done)} de ${mb(total)} · ${(done * 100 / total)}%"
                else if (done > 0) mb(done) else "En cola"
            )
            .setProgress(100, if (total > 0) (done * 100 / total).toInt() else 0, indeterminate || total <= 0)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setContentIntent(openAppIntent(null, 1))
            .build()

    private fun mb(b: Long): String = String.format("%.1f MB", b / 1048576.0)

    private fun updateProgress(job: DownloadJob) {
        val pending = jobs.values.count { it.status == "queued" }
        val title = job.title + if (pending > 0) " (+$pending en cola)" else ""
        try {
            NotificationManagerCompat.from(this)
                .notify(ONGOING_ID, progressNotification(title, job.done, job.total, false))
        } catch (e: SecurityException) {
            // Sin permiso de notificaciones: la descarga sigue igual.
        }
    }

    private fun notifyFinished(job: DownloadJob) {
        if (job.status == "cancelled") return
        val ok = job.status == "done"
        val n = NotificationCompat.Builder(this, CHANNEL_DONE)
            .setSmallIcon(if (ok) android.R.drawable.stat_sys_download_done else android.R.drawable.stat_notify_error)
            .setContentTitle(if (ok) "Descarga lista: ${job.title}" else "Falló la descarga: ${job.title}")
            .setContentText(if (ok) "Toca para instalar ${job.name}" else job.error)
            .setAutoCancel(true)
            .setContentIntent(openAppIntent(if (ok) job.path else null, job.id.hashCode()))
            .build()
        try {
            NotificationManagerCompat.from(this).notify(job.id.hashCode(), n)
        } catch (e: SecurityException) {
            // Sin permiso de notificaciones.
        }
    }

    private fun createChannels(ctx: Context) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        val nm = ctx.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        nm.createNotificationChannel(
            NotificationChannel(CHANNEL, "Descargas en curso", NotificationManager.IMPORTANCE_LOW)
        )
        nm.createNotificationChannel(
            NotificationChannel(CHANNEL_DONE, "Descargas terminadas", NotificationManager.IMPORTANCE_DEFAULT)
        )
    }
}
