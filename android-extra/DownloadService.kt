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
import android.util.Base64
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.io.RandomAccessFile
import java.net.CookieHandler
import java.net.CookieManager
import java.net.CookiePolicy
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLDecoder
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.ConcurrentLinkedQueue
import java.util.concurrent.atomic.AtomicReference

/** Una descarga de la cola. */
class DownloadJob(
    val id: String,
    var url: String,
    val fileName: String?,
    val title: String,
    val destDir: String,
    /** Cookies y navegador con que se sacó el enlace (MediaFire con navegador invisible). */
    @Volatile var cookie: String? = null,
    @Volatile var userAgent: String? = null,
) {
    /** Ya se intentó sacar el enlace con el navegador invisible desde el servicio. */
    @Volatile var webTried: Boolean = false
    /** El servidor no dejó bajar en partes: se baja de corrido. */
    @Volatile var noSplit: Boolean = false
    /** Esperar a tener Wi-Fi antes de bajar (para no gastar datos). */
    @Volatile var wifiOnly: Boolean = false
    /** queued | waiting (esperando Wi-Fi) | running | paused | done | error | cancelled */
    @Volatile var status: String = "queued"
    @Volatile var done: Long = 0
    @Volatile var total: Long = 0
    @Volatile var path: String = ""
    @Volatile var name: String = ""
    @Volatile var error: String = ""
    @Volatile var cancelled: Boolean = false
    @Volatile var pauseRequested: Boolean = false
    @Volatile var partPath: String = ""
    /** Bytes por segundo (promedio de los últimos segundos). */
    @Volatile var speed: Long = 0
    /** Enlace original (por si MediaFire/Drive lo cambian a uno temporal). */
    val original: String = url
    /** Página desde la que se llegó (MediaFire la pide como Referer). */
    @Volatile var referer: String? = null
    val created: Long = System.currentTimeMillis()
}

private class PausedException : Exception("En pausa")

/**
 * Servicio en primer plano: descarga en segundo plano aunque salgas de la app,
 * una descarga a la vez, con notificación de progreso.
 * Se puede pausar, reanudar y reintentar (continúa donde se quedó si el servidor lo permite).
 */
class DownloadService : Service() {

    companion object {
        const val CHANNEL = "funkvault_downloads"
        const val CHANNEL_DONE = "funkvault_done"
        const val ONGOING_ID = 4200
        const val EXTRA_OPEN = "fv_open_path"

        /** Desde este tamaño se baja en varias partes a la vez. */
        private const val SPLIT_MIN = 4L * 1048576

        private const val UA =
            "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36"

        val jobs = ConcurrentHashMap<String, DownloadJob>()
        private val queue = ConcurrentLinkedQueue<DownloadJob>()
        @Volatile private var worker: Thread? = null

        init {
            // MediaFire (y a veces Drive) ponen una cookie y redirigen a la misma página:
            // sin guardar cookies se queda dando vueltas y nunca da el archivo.
            if (CookieHandler.getDefault() == null) {
                CookieHandler.setDefault(CookieManager(null, CookiePolicy.ACCEPT_ALL))
            }
        }

        private fun start(ctx: Context) {
            val intent = Intent(ctx, DownloadService::class.java)
            ContextCompat.startForegroundService(ctx, intent)
        }

        fun enqueue(ctx: Context, job: DownloadJob) {
            jobs[job.id] = job
            queue.add(job)
            start(ctx)
        }

        fun cancel(id: String) {
            jobs[id]?.let {
                it.cancelled = true
                if (it.status == "queued" || it.status == "paused" || it.status == "error") {
                    it.status = "cancelled"
                    if (it.partPath.isNotEmpty()) {
                        File(it.partPath).delete()
                        File(it.partPath + ".seg").delete()
                    }
                }
            }
        }

        fun pause(id: String) {
            jobs[id]?.let {
                when (it.status) {
                    "running", "waiting" -> it.pauseRequested = true
                    "queued" -> {
                        queue.remove(it)
                        it.status = "paused"
                    }
                }
            }
        }

        /** Quitar "solo con Wi-Fi": baja ya aunque sea con datos. */
        fun now(ctx: Context, id: String) {
            val j = jobs[id] ?: return
            j.wifiOnly = false
            if (j.status == "paused" || j.status == "error") resume(ctx, id)
        }

        /** Reanudar una pausada o reintentar una que falló. */
        fun resume(ctx: Context, id: String) {
            val j = jobs[id] ?: return
            if (j.status != "paused" && j.status != "error") return
            j.pauseRequested = false
            j.cancelled = false
            j.error = ""
            j.status = "queued"
            if (!queue.contains(j)) queue.add(j)
            start(ctx)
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
            if (job.status == "paused") continue
            if (job.wifiOnly && !waitForWifi(job)) {
                if (job.cancelled) job.status = "cancelled"
                continue
            }
            job.status = "running"
            job.speed = 0
            var tries = 0
            while (true) {
                try {
                    download(job)
                    break
                } catch (p: PausedException) {
                    job.status = "paused"
                    job.pauseRequested = false
                    break
                } catch (e: IOException) {
                    // Se cortó el internet: hasta 3 reintentos solitos, continuando donde iba.
                    if (!job.cancelled && tries < 3) {
                        tries++
                        Thread.sleep(1500L * tries)
                        continue
                    }
                    fail(job, e)
                    break
                } catch (e: Exception) {
                    fail(job, e)
                    break
                }
            }
            job.speed = 0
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

    private fun metered(): Boolean = try {
        (getSystemService(Context.CONNECTIVITY_SERVICE) as android.net.ConnectivityManager).isActiveNetworkMetered
    } catch (e: Exception) {
        false
    }

    /** Espera a que haya Wi-Fi. false si la cancelaron o pausaron mientras esperaba. */
    private fun waitForWifi(job: DownloadJob): Boolean {
        if (!metered()) return true
        job.status = "waiting"
        try {
            NotificationManagerCompat.from(this).notify(
                ONGOING_ID,
                NotificationCompat.Builder(this, CHANNEL)
                    .setSmallIcon(android.R.drawable.stat_sys_download)
                    .setContentTitle(job.title)
                    .setContentText("Esperando Wi-Fi para no gastar tus datos")
                    .setOngoing(true)
                    .setOnlyAlertOnce(true)
                    .setContentIntent(openAppIntent(null, 1))
                    .build()
            )
        } catch (e: SecurityException) { }
        while (metered()) {
            if (job.cancelled) return false
            if (job.pauseRequested || !job.wifiOnly) {
                if (!job.wifiOnly) return true
                job.pauseRequested = false
                job.status = "paused"
                return false
            }
            Thread.sleep(3000)
        }
        return true
    }

    private fun fail(job: DownloadJob, e: Exception) {
        job.status = if (job.cancelled) "cancelled" else "error"
        job.error = e.message ?: "Error desconocido"
        // Si se canceló se borra lo descargado; si falló se guarda para poder reintentar.
        if (job.cancelled) dropPart(job.partPath)
    }

    // ---------- Conexión ----------

    private fun open(urlStr: String, referer: String? = null, from: Long = 0, job: DownloadJob? = null, to: Long = -1): HttpURLConnection {
        var url = urlStr
        repeat(12) {
            val c = URL(url).openConnection() as HttpURLConnection
            c.instanceFollowRedirects = false
            c.connectTimeout = 20000
            c.readTimeout = 60000
            c.setRequestProperty("User-Agent", job?.userAgent?.takeIf { it.isNotBlank() } ?: UA)
            if (job != null && url.contains("mediafire.com")) {
                // Las mismas cookies que tiene el navegador invisible (como Chrome).
                val web = try { android.webkit.CookieManager.getInstance().getCookie(url) } catch (e: Throwable) { null }
                val ck = web?.takeIf { it.isNotBlank() } ?: job.cookie
                if (!ck.isNullOrBlank()) c.setRequestProperty("Cookie", ck)
            }
            c.setRequestProperty("Accept", "text/html,application/xhtml+xml,application/octet-stream,*/*;q=0.8")
            c.setRequestProperty("Accept-Language", "es-MX,es;q=0.9,en;q=0.8")
            if (referer != null) c.setRequestProperty("Referer", referer)
            if (to >= 0) c.setRequestProperty("Range", "bytes=$from-$to")
            else if (from > 0) c.setRequestProperty("Range", "bytes=$from-")
            val code = c.responseCode
            if (code in 300..399) {
                val loc = c.getHeaderField("Location") ?: throw Exception("Redirección sin destino")
                url = URL(URL(url), loc).toString()
                c.disconnect()
            } else {
                return c
            }
        }
        throw Exception("El enlace redirige demasiadas veces. Ábrelo en el navegador.")
    }

    private fun readHtml(c: HttpURLConnection): String {
        val stream = if (c.responseCode >= 400) c.errorStream else c.inputStream
        val html = stream?.bufferedReader()?.use { it.readText().take(3_000_000) } ?: ""
        c.disconnect()
        return html
    }

    private fun nameFrom(c: HttpURLConnection, job: DownloadJob): String {
        val cd = c.getHeaderField("Content-Disposition") ?: ""
        Regex("filename\\*=(?:UTF-8'')?\"?([^\";]+)", RegexOption.IGNORE_CASE).find(cd)?.let {
            return safeDecode(it.groupValues[1])
        }
        Regex("filename=\"?([^\";]+)", RegexOption.IGNORE_CASE).find(cd)?.let { return it.groupValues[1] }
        job.fileName?.takeIf { it.isNotBlank() }?.let { return it }
        val last = c.url.path.substringAfterLast('/')
        if (last.contains('.')) return safeDecode(last)
        // MediaFire: …/file/<clave>/<nombre.zip>/file
        Regex("/file/[^/]+/([^/]+\\.[a-z0-9]{2,4})", RegexOption.IGNORE_CASE).find(job.original)?.let {
            return safeDecode(safeDecode(it.groupValues[1]))
        }
        return job.title.ifBlank { "mod" } + ".zip"
    }

    private fun safeDecode(s: String): String =
        try { URLDecoder.decode(s.replace("+", "%2B"), "UTF-8") } catch (e: Exception) { s }

    private fun clean(name: String): String =
        name.replace(Regex("[\\\\/:*?\"<>|]"), "_").trim().trim('.').ifBlank { "archivo" }.take(150)

    // ---------- Google Drive ----------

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

    // ---------- MediaFire ----------

    private fun isMediafirePage(url: String): Boolean {
        val u = try { URL(url) } catch (e: Exception) { return false }
        val host = u.host.lowercase()
        // Los servidores de descarga (download1234.mediafire.com) ya son el archivo.
        return (host == "mediafire.com" || host == "www.mediafire.com" || host == "m.mediafire.com")
    }

    private fun mediafireKey(url: String): String? =
        Regex("mediafire\\.com/(?:file|file_premium|download|view)/([a-zA-Z0-9]+)", RegexOption.IGNORE_CASE)
            .find(url)?.groupValues?.get(1)
            ?: Regex("mediafire\\.com/\\?([a-zA-Z0-9]+)", RegexOption.IGNORE_CASE).find(url)?.groupValues?.get(1)
            ?: Regex("[?&]quickkey=([a-zA-Z0-9]+)", RegexOption.IGNORE_CASE).find(url)?.groupValues?.get(1)

    /** Busca el enlace real dentro de la página de MediaFire. */
    private fun mediafireFromHtml(raw: String): String? {
        val html = raw.replace("&amp;", "&").replace("\\/", "/")
        val patterns = listOf(
            Regex("id=[\"']downloadButton[\"'][^>]*href=[\"'](https?://[^\"']+)[\"']", RegexOption.IGNORE_CASE),
            Regex("href=[\"'](https?://[^\"']+)[\"'][^>]*id=[\"']downloadButton[\"']", RegexOption.IGNORE_CASE),
            Regex("aria-label=[\"']Download file[\"'][^>]*href=[\"'](https?://[^\"']+)[\"']", RegexOption.IGNORE_CASE),
            Regex("href=[\"'](https?://[^\"']+)[\"'][^>]*aria-label=[\"']Download file[\"']", RegexOption.IGNORE_CASE),
            Regex("(https?://download\\d*\\.mediafire\\.com/[^\"'\\s<>]+)", RegexOption.IGNORE_CASE),
        )
        for (p in patterns) {
            p.find(html)?.groupValues?.get(1)?.let { return it }
        }
        // Enlace "revuelto" en base64 (data-scrambled-url).
        Regex("data-scrambled-url=[\"']([^\"']+)[\"']", RegexOption.IGNORE_CASE).find(html)?.let {
            try {
                val decoded = String(Base64.decode(it.groupValues[1], Base64.DEFAULT))
                if (decoded.startsWith("http")) return decoded
            } catch (e: Exception) { }
        }
        // Redirección por JavaScript.
        Regex("window\\.location(?:\\.href)?\\s*=\\s*[\"'](https?://download[^\"']+)[\"']", RegexOption.IGNORE_CASE)
            .find(html)?.let { return it.groupValues[1] }
        return null
    }

    /** API pública de MediaFire (no necesita cuenta para archivos públicos). */
    private fun mediafireFromApi(key: String): String? {
        return try {
            val c = open(
                "https://www.mediafire.com/api/1.5/file/get_links.php?quick_key=$key&link_type=direct_download&response_format=json"
            )
            if (c.responseCode >= 400) { c.disconnect(); return null }
            val body = c.inputStream.bufferedReader().use { it.readText() }
            c.disconnect()
            val links = JSONObject(body).optJSONObject("response")?.optJSONArray("links") ?: return null
            if (links.length() == 0) return null
            links.getJSONObject(0).optString("direct_download").takeIf { it.startsWith("http") }
        } catch (e: Exception) {
            null
        }
    }

    private fun mediafireError(html: String): String? {
        val l = html.lowercase()
        return when {
            l.contains("invalid quickkey") || l.contains("file removed") || l.contains("has been deleted") ||
                l.contains("error.php?errno=320") || l.contains("errno=378") ->
                "El archivo de MediaFire fue borrado o el enlace ya no sirve."
            l.contains("/folder/") && !l.contains("downloadbutton") ->
                "Es una carpeta de MediaFire; comparte el archivo directamente."
            l.contains("dangerous") || l.contains("errno=386") -> "MediaFire bloqueó este archivo."
            else -> null
        }
    }

    /** Convierte la página de MediaFire en el enlace directo del archivo. */
    private fun resolveMediafire(job: DownloadJob, firstHtml: String?) {
        val page = job.url
        val html = firstHtml ?: readHtml(open(page))
        mediafireError(html)?.let { throw Exception(it) }
        val direct = mediafireFromHtml(html)
            ?: mediafireKey(page)?.let { mediafireFromApi(it) }
            ?: mediafireKey(job.original)?.let { mediafireFromApi(it) }
            ?: throw Exception("No encontré el botón de descarga de MediaFire. Ábrelo en el navegador y luego compártelo a FunkVault.")
        job.referer = page
        job.url = direct
    }

    // ---------- Descarga ----------

    private fun segFile(part: File) = File(part.path + ".seg")

    private fun dropPart(path: String) {
        if (path.isEmpty()) return
        File(path).delete()
        File("$path.seg").delete()
    }

    /**
     * MediaFire nos regresó a su página: sacamos el enlace con el navegador invisible
     * (tocando el botón como en Chrome). Solo una vez por descarga.
     */
    private fun mediafireByWeb(job: DownloadJob): Boolean {
        if (job.webTried || !isMediafirePage(job.original)) return false
        job.webTried = true
        val (r, err) = WebResolver.resolveBlocking(this, job.original, 30000)
        if (r == null) {
            if (err != null && (err.contains("borrado") || err.contains("bloqueó"))) throw Exception(err)
            return false
        }
        job.url = r.url
        job.referer = r.referer
        if (r.cookie.isNotBlank()) job.cookie = r.cookie
        if (r.userAgent.isNotBlank()) job.userAgent = r.userAgent
        return true
    }

    private fun download(job: DownloadJob, attempt: Int = 0) {
        if (attempt > 4) throw Exception("El enlace abrió una página web en vez del archivo. Descárgalo desde el navegador y ábrelo con FunkVault.")

        // MediaFire: primero sacamos el enlace real de la página.
        if (isMediafirePage(job.url)) {
            resolveMediafire(job, null)
        }

        val part0 = if (job.partPath.isNotEmpty()) File(job.partPath) else null

        // Continuar una descarga que iba en partes.
        if (part0 != null && segFile(part0).exists()) {
            val segs = if (!job.noSplit && job.total > 0 && part0.exists()) loadSegs(segFile(part0), job.total) else null
            if (segs != null) {
                parallel(job, part0, segs)
                finish(job, part0)
                return
            }
            dropPart(part0.path)
        }

        val resumeFrom = if (part0 != null && part0.exists()) part0.length() else 0L

        val c = open(job.url, job.referer, resumeFrom, job)
        val code = c.responseCode
        if (code == 416 && part0 != null) {
            // El servidor dice que ya está todo.
            c.disconnect()
            finish(job, part0)
            return
        }
        if (code >= 400) {
            c.disconnect()
            // Los enlaces temporales de MediaFire caducan: volvemos a sacar uno nuevo.
            if ((code == 403 || code == 410) && isMediafirePage(job.original) && attempt < 2) {
                job.url = job.original
                return download(job, attempt + 1)
            }
            if ((code == 403 || code == 410) && mediafireByWeb(job)) return download(job, attempt + 1)
            throw Exception("El servidor respondió $code")
        }
        val type = c.contentType ?: ""

        // ¿Página web en vez de archivo?
        if (type.startsWith("text/html")) {
            val html = readHtml(c)
            val next = driveConfirmUrl(html, job.url)
            if (next != null) {
                job.url = next
                return download(job, attempt + 1)
            }
            if (isMediafirePage(job.original) || job.url.contains("mediafire.com")) {
                mediafireError(html)?.let { throw Exception(it) }
                val direct = mediafireFromHtml(html)
                if (direct != null && direct != job.url && attempt < 2) {
                    job.referer = job.url
                    job.url = direct
                    return download(job, attempt + 1)
                }
                // Nos regresó a la misma página: lo sacamos como lo haría Chrome.
                if (mediafireByWeb(job)) return download(job, attempt + 1)
                throw Exception("MediaFire no dejó bajar el archivo desde la app. Ábrelo en el navegador, descárgalo y luego ábrelo con FunkVault.")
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

        val resuming = code == 206 && resumeFrom > 0 && part0 != null
        val part: File
        if (resuming) {
            part = part0!!
            job.done = resumeFrom
            val range = c.getHeaderField("Content-Range") ?: ""
            val full = range.substringAfter('/', "").toLongOrNull()
            job.total = full ?: (resumeFrom + c.contentLengthLong.coerceAtLeast(0))
        } else {
            // Empezamos de cero (el servidor no deja continuar o es la primera vez).
            part0?.let { dropPart(it.path) }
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
            part = File(dir, ".${out.name}.part")
            job.partPath = part.absolutePath
            job.name = out.name
            job.path = out.absolutePath
            job.done = 0
            job.total = c.contentLengthLong.coerceAtLeast(0)
        }

        // Archivo grande y el servidor deja pedir pedazos: varias conexiones a la vez
        // (como hace Chrome). Así una conexión lenta no frena toda la descarga.
        val ranges = (c.getHeaderField("Accept-Ranges") ?: "").contains("bytes", ignoreCase = true)
        if (!resuming && code == 200 && ranges && job.total >= SPLIT_MIN && !job.noSplit) {
            job.url = c.url.toString()
            c.disconnect()
            parallel(job, part, splitSegs(job.total))
            finish(job, part)
            return
        }

        var lastUpdate = 0L
        var speedMark = System.currentTimeMillis()
        var speedBytes = 0L
        try {
            c.inputStream.use { input ->
                FileOutputStream(part, resuming).use { output ->
                    val buf = ByteArray(256 * 1024)
                    while (true) {
                        if (job.cancelled) throw Exception("Descarga cancelada")
                        if (job.pauseRequested) throw PausedException()
                        val r = input.read(buf)
                        if (r < 0) break
                        output.write(buf, 0, r)
                        job.done += r
                        speedBytes += r
                        val now = System.currentTimeMillis()
                        if (now - speedMark >= 1000) {
                            val inst = speedBytes * 1000 / (now - speedMark)
                            job.speed = if (job.speed == 0L) inst else (job.speed * 2 + inst) / 3
                            speedMark = now
                            speedBytes = 0
                        }
                        if (now - lastUpdate > 600) {
                            lastUpdate = now
                            updateProgress(job)
                        }
                    }
                }
            }
        } finally {
            c.disconnect()
        }
        if (job.total > 0 && job.done < job.total) throw IOException("La descarga se cortó")
        finish(job, part)
    }

    // ---------- Descarga en partes ----------

    /** Error de una parte que no vale la pena reintentar con la misma conexión. */
    private class SplitRefused(msg: String) : IOException(msg)

    private fun splitSegs(total: Long): Array<LongArray> {
        val n = when {
            total >= 96L * 1048576 -> 6
            total >= 24L * 1048576 -> 5
            else -> 4
        }
        val size = total / n
        return Array(n) { i ->
            val start = i * size
            val end = if (i == n - 1) total - 1 else start + size - 1
            longArrayOf(start, end, 0L)
        }
    }

    private fun saveSegs(f: File, segs: Array<LongArray>) {
        try {
            f.writeText(segs.joinToString(";") { "${it[0]},${it[1]},${it[2]}" })
        } catch (e: Exception) { }
    }

    private fun loadSegs(f: File, total: Long): Array<LongArray>? = try {
        val segs = f.readText().trim().split(';').map { p ->
            val v = p.split(',').map { it.trim().toLong() }
            longArrayOf(v[0], v[1], v[2])
        }.toTypedArray()
        if (segs.isEmpty() || segs.last()[1] != total - 1) null else segs
    } catch (e: Exception) {
        null
    }

    private fun parallel(job: DownloadJob, part: File, segs: Array<LongArray>) {
        val sf = segFile(part)
        RandomAccessFile(part, "rw").use { if (it.length() != job.total) it.setLength(job.total) }
        job.partPath = part.absolutePath
        saveSegs(sf, segs)
        val failure = AtomicReference<Exception?>(null)
        val url = job.url
        val referer = job.referer
        val workers = segs.filter { it[0] + it[2] <= it[1] }.map { seg ->
            Thread {
                var tries = 0
                while (failure.get() == null) {
                    try {
                        pullSegment(job, part, url, referer, seg, failure)
                        break
                    } catch (e: SplitRefused) {
                        failure.compareAndSet(null, e)
                        break
                    } catch (e: IOException) {
                        if (tries < 4 && !job.cancelled && !job.pauseRequested && failure.get() == null) {
                            tries++
                            try { Thread.sleep(800L * tries) } catch (i: InterruptedException) { }
                            continue
                        }
                        failure.compareAndSet(null, e)
                        break
                    } catch (e: Exception) {
                        failure.compareAndSet(null, e)
                        break
                    }
                }
            }.also { it.start() }
        }
        var lastSave = 0L
        var mark = System.currentTimeMillis()
        var markDone = segs.sumOf { it[2] }
        job.done = markDone
        while (workers.any { it.isAlive }) {
            try { Thread.sleep(350) } catch (i: InterruptedException) { }
            val now = System.currentTimeMillis()
            job.done = segs.sumOf { it[2] }
            if (now - mark >= 1000) {
                val inst = (job.done - markDone) * 1000 / (now - mark)
                job.speed = if (job.speed == 0L) inst else (job.speed * 2 + inst) / 3
                mark = now
                markDone = job.done
                updateProgress(job)
            }
            if (now - lastSave > 2000) {
                lastSave = now
                saveSegs(sf, segs)
            }
        }
        job.done = segs.sumOf { it[2] }
        saveSegs(sf, segs)
        failure.get()?.let { throw it }
        if (segs.any { it[0] + it[2] <= it[1] }) throw IOException("La descarga se cortó")
        sf.delete()
    }

    private fun pullSegment(
        job: DownloadJob, part: File, url: String, referer: String?, seg: LongArray,
        failure: AtomicReference<Exception?>,
    ) {
        val from = seg[0] + seg[2]
        if (from > seg[1]) return
        val c = open(url, referer, from, job, seg[1])
        try {
            val code = c.responseCode
            if (code != 206 || (c.contentType ?: "").startsWith("text/html")) {
                // El servidor no quiere partes (o el enlace caducó): se baja de corrido.
                job.noSplit = true
                if (code in 400..499 && isMediafirePage(job.original)) job.url = job.original
                if (code >= 500) throw IOException("El servidor respondió $code")
                throw SplitRefused("El servidor no dejó bajar en partes")
            }
            RandomAccessFile(part, "rw").use { raf ->
                raf.seek(from)
                c.inputStream.use { input ->
                    val buf = ByteArray(128 * 1024)
                    while (true) {
                        if (job.cancelled) throw Exception("Descarga cancelada")
                        if (job.pauseRequested) throw PausedException()
                        if (failure.get() != null) return
                        val left = seg[1] - (seg[0] + seg[2]) + 1
                        if (left <= 0) break
                        val r = input.read(buf, 0, minOf(buf.size.toLong(), left).toInt())
                        if (r < 0) break
                        raf.write(buf, 0, r)
                        seg[2] = seg[2] + r.toLong()
                    }
                }
            }
            if (seg[0] + seg[2] <= seg[1]) throw IOException("Una parte se cortó")
        } finally {
            c.disconnect()
        }
    }

    private fun finish(job: DownloadJob, part: File) {
        val out = File(job.path)
        if (!part.renameTo(out)) {
            part.copyTo(out, overwrite = true)
            part.delete()
        }
        job.partPath = ""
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

    private fun progressNotification(title: String, done: Long, total: Long, indeterminate: Boolean, speed: Long = 0) =
        NotificationCompat.Builder(this, CHANNEL)
            .setSmallIcon(android.R.drawable.stat_sys_download)
            .setContentTitle(title)
            .setContentText(
                (if (total > 0) "${mb(done)} de ${mb(total)} · ${(done * 100 / total)}%"
                else if (done > 0) mb(done) else "En cola") +
                    (if (speed > 0) " · ${mb(speed)}/s" else "")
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
                .notify(ONGOING_ID, progressNotification(title, job.done, job.total, false, job.speed))
        } catch (e: SecurityException) {
            // Sin permiso de notificaciones: la descarga sigue igual.
        }
    }

    private fun notifyFinished(job: DownloadJob) {
        if (job.status == "cancelled" || job.status == "paused") return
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
