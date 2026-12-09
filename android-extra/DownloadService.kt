package com.lalocf.funkvault

import android.annotation.SuppressLint
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.wifi.WifiManager
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import android.util.Base64
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import org.json.JSONArray
import org.json.JSONObject
import java.io.BufferedOutputStream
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
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicLong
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
    /** Enlace original (por si MediaFire/Drive lo cambian a uno temporal). */
    val original: String = url,
    val created: Long = System.currentTimeMillis(),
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
    /** Conexiones abiertas ahora mismo (para mostrar "6 conexiones"). */
    @Volatile var conns: Int = 0
    /** Página desde la que se llegó (MediaFire la pide como Referer). */
    @Volatile var referer: String? = null

    fun toJson(): JSONObject = JSONObject().apply {
        put("id", id); put("url", url); put("original", original); put("fileName", fileName ?: "")
        put("title", title); put("destDir", destDir); put("cookie", cookie ?: ""); put("userAgent", userAgent ?: "")
        put("referer", referer ?: ""); put("status", status); put("done", done); put("total", total)
        put("path", path); put("name", name); put("error", error); put("partPath", partPath)
        put("created", created); put("wifiOnly", wifiOnly); put("noSplit", noSplit)
    }

    companion object {
        fun fromJson(o: JSONObject): DownloadJob {
            val j = DownloadJob(
                id = o.getString("id"),
                url = o.optString("url"),
                fileName = o.optString("fileName").ifEmpty { null },
                title = o.optString("title", "Mod"),
                destDir = o.optString("destDir"),
                cookie = o.optString("cookie").ifEmpty { null },
                userAgent = o.optString("userAgent").ifEmpty { null },
                original = o.optString("original").ifEmpty { o.optString("url") },
                created = o.optLong("created", System.currentTimeMillis()),
            )
            j.referer = o.optString("referer").ifEmpty { null }
            j.status = o.optString("status", "paused")
            j.done = o.optLong("done")
            j.total = o.optLong("total")
            j.path = o.optString("path")
            j.name = o.optString("name")
            j.error = o.optString("error")
            j.partPath = o.optString("partPath")
            j.wifiOnly = o.optBoolean("wifiOnly")
            j.noSplit = o.optBoolean("noSplit")
            return j
        }
    }
}

private class PausedException : Exception("En pausa")

/** El enlace temporal caducó (403/410): hay que volver a sacarlo de su página. */
private class LinkExpired(val code: Int) : IOException("El enlace caducó ($code)")

/** El servidor no deja pedir pedazos del archivo. */
private class RangesRefused : IOException("El servidor no dejó continuar")

/** El archivo del servidor ya no es el mismo (otro tamaño): se empieza de cero. */
private class FileChanged : IOException("El archivo cambió en el servidor")

/** Un pedazo del archivo que baja una conexión. */
private class Seg(var start: Long, var end: Long, var flushed: Long = 0) {
    /** Bytes leídos que todavía no se escriben al archivo. */
    var pending: Long = 0
    var owned: Boolean = false
    fun pos() = start + flushed + pending
    fun left() = end - pos() + 1
    fun complete() = start + flushed > end
}

/**
 * Servicio en primer plano: descarga en segundo plano aunque salgas de la app,
 * varias a la vez, con notificación de progreso.
 * Se puede pausar, cancelar y reintentar: continúa donde se quedó aunque cierres la app.
 */
class DownloadService : Service() {

    companion object {
        const val CHANNEL = "funkvault_downloads"
        const val CHANNEL_DONE = "funkvault_done"
        const val ONGOING_ID = 4200
        const val EXTRA_OPEN = "fv_open_path"

        /** Desde este tamaño se baja en varias partes a la vez. */
        private const val SPLIT_MIN = 1L * 1048576
        /** Una conexión libre le quita la mitad a otra si a esa le falta al menos esto. */
        private const val STEAL_MIN = 768L * 1024

        private const val UA =
            "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36"

        val jobs = ConcurrentHashMap<String, DownloadJob>()
        private val queue = ConcurrentLinkedQueue<DownloadJob>()
        private val lock = Any()
        private val running = AtomicInteger(0)
        @Volatile private var appCtx: Context? = null
        @Volatile private var restored = false

        /** Cuántas descargas a la vez (se cambia en Ajustes). */
        @Volatile var slots: Int = 2

        init {
            // MediaFire (y a veces Drive) ponen una cookie y redirigen a la misma página:
            // sin guardar cookies se queda dando vueltas y nunca da el archivo.
            if (CookieHandler.getDefault() == null) {
                CookieHandler.setDefault(CookieManager(null, CookiePolicy.ACCEPT_ALL))
            }
        }

        private fun start(ctx: Context) {
            appCtx = ctx.applicationContext
            val intent = Intent(ctx, DownloadService::class.java)
            ContextCompat.startForegroundService(ctx, intent)
        }

        // ---------- Guardar la lista (para seguir aunque se cierre la app) ----------

        private fun stateFile(ctx: Context) = File(ctx.filesDir, "descargas.json")

        fun persist() {
            val ctx = appCtx ?: return
            try {
                val arr = JSONArray()
                for (j in jobs.values.sortedBy { it.created }) {
                    if (j.status == "done") continue
                    arr.put(j.toJson())
                }
                val f = stateFile(ctx)
                val tmp = File(f.path + ".tmp")
                tmp.writeText(arr.toString())
                tmp.renameTo(f)
            } catch (e: Exception) { }
        }

        /** Al abrir la app: las descargas que iban quedan en pausa, listas para seguir. */
        fun restore(ctx: Context) {
            appCtx = ctx.applicationContext
            if (restored) return
            restored = true
            try {
                val f = stateFile(ctx)
                if (!f.exists()) return
                val arr = JSONArray(f.readText())
                for (i in 0 until arr.length()) {
                    val j = DownloadJob.fromJson(arr.getJSONObject(i))
                    if (jobs.containsKey(j.id)) continue
                    if (j.status == "running" || j.status == "queued" || j.status == "waiting") j.status = "paused"
                    j.done = savedBytes(j)
                    jobs[j.id] = j
                }
            } catch (e: Exception) { }
        }

        /** Cuánto lleva bajado una descarga a medias (según lo que hay en el celular). */
        private fun savedBytes(j: DownloadJob): Long {
            if (j.partPath.isEmpty()) return 0
            val part = File(j.partPath)
            if (!part.exists()) return 0
            val seg = File(j.partPath + ".seg")
            if (seg.exists()) {
                return try {
                    seg.readText().trim().split(';').sumOf { it.split(',')[2].trim().toLong() }
                } catch (e: Exception) { 0 }
            }
            return part.length()
        }

        private fun dropPartFiles(path: String) {
            if (path.isEmpty()) return
            File(path).delete()
            File("$path.seg").delete()
        }

        fun enqueue(ctx: Context, job: DownloadJob) {
            restore(ctx)
            jobs[job.id] = job
            queue.add(job)
            persist()
            start(ctx)
        }

        /** Cancelar: se para, pero lo bajado se guarda por si le das Reintentar. */
        fun cancel(id: String) {
            jobs[id]?.let {
                it.cancelled = true
                if (it.status == "queued" || it.status == "paused" || it.status == "error" || it.status == "waiting") {
                    queue.remove(it)
                    if (it.status != "waiting") it.status = "cancelled"
                }
                persist()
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
                persist()
            }
        }

        /** Quitar "solo con Wi-Fi": baja ya aunque sea con datos. */
        fun now(ctx: Context, id: String) {
            val j = jobs[id] ?: return
            j.wifiOnly = false
            if (j.status == "paused" || j.status == "error" || j.status == "cancelled") resume(ctx, id)
        }

        /** Reanudar una pausada o reintentar una que falló o se canceló: sigue donde se quedó. */
        fun resume(ctx: Context, id: String) {
            restore(ctx)
            val j = jobs[id] ?: return
            if (j.status != "paused" && j.status != "error" && j.status != "cancelled") return
            j.pauseRequested = false
            j.cancelled = false
            j.error = ""
            j.webTried = false
            j.status = "queued"
            if (!queue.contains(j)) queue.add(j)
            persist()
            start(ctx)
        }

        /** Empezar de cero (borra lo que llevaba). */
        fun restart(ctx: Context, id: String) {
            restore(ctx)
            val j = jobs[id] ?: return
            if (j.status == "running" || j.status == "waiting") return
            dropPartFiles(j.partPath)
            j.partPath = ""
            j.done = 0
            j.total = 0
            j.noSplit = false
            j.url = j.original
            j.status = "error"
            resume(ctx, id)
        }

        /** Quitar de la lista y borrar lo que llevaba. */
        fun discard(id: String) {
            val j = jobs[id] ?: return
            if (j.status == "running" || j.status == "waiting") {
                j.cancelled = true
                return
            }
            queue.remove(j)
            if (j.status != "done") dropPartFiles(j.partPath)
            jobs.remove(id)
            persist()
        }

        /** Limpiar terminadas: las fallidas y canceladas borran lo que llevaban. */
        fun clearFinished() {
            for (j in jobs.values.toList()) {
                if (j.status == "error" || j.status == "cancelled") dropPartFiles(j.partPath)
            }
            jobs.values.removeAll { it.status == "done" || it.status == "error" || it.status == "cancelled" }
            persist()
        }
    }

    private var wifiLock: WifiManager.WifiLock? = null
    private var wifiLock2: WifiManager.WifiLock? = null
    private var wakeLock: PowerManager.WakeLock? = null
    @Volatile private var lastNotify = 0L

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        appCtx = applicationContext
        createChannels(this)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val notif = progressNotification("Preparando descarga…", 0, 0, true)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(ONGOING_ID, notif, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC)
        } else {
            startForeground(ONGOING_ID, notif)
        }
        synchronized(lock) {
            holdLocks()
            val want = slots.coerceIn(1, 4)
            while (running.get() < want && queue.isNotEmpty()) {
                running.incrementAndGet()
                Thread { worker() }.start()
            }
            if (running.get() == 0) stopAll()
        }
        return START_NOT_STICKY
    }

    /**
     * Sin esto, con la pantalla apagada el Wi-Fi se va a "ahorro de energía"
     * y la descarga se arrastra.
     */
    @SuppressLint("WakelockTimeout")
    private fun holdLocks() {
        try {
            if (wifiLock == null) {
                val wm = applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
                @Suppress("DEPRECATION")
                wifiLock = wm.createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "FunkVault:descargas").apply { setReferenceCounted(false); acquire() }
                if (Build.VERSION.SDK_INT >= 29) {
                    wifiLock2 = wm.createWifiLock(WifiManager.WIFI_MODE_FULL_LOW_LATENCY, "FunkVault:rapido").apply { setReferenceCounted(false); acquire() }
                }
            }
        } catch (e: Exception) { }
        try {
            if (wakeLock == null) {
                val pm = getSystemService(Context.POWER_SERVICE) as PowerManager
                wakeLock = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "FunkVault:descargas").apply { setReferenceCounted(false); acquire() }
            }
        } catch (e: Exception) { }
    }

    private fun releaseLocks() {
        try { wifiLock?.release() } catch (e: Exception) { }
        try { wifiLock2?.release() } catch (e: Exception) { }
        wifiLock2 = null
        try { wakeLock?.release() } catch (e: Exception) { }
        wifiLock = null
        wakeLock = null
    }

    private fun stopAll() {
        releaseLocks()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) {
            stopForeground(STOP_FOREGROUND_REMOVE)
        } else {
            @Suppress("DEPRECATION")
            stopForeground(true)
        }
        stopSelf()
    }

    private fun worker() {
        try {
            runQueue()
        } finally {
            synchronized(lock) {
                if (running.decrementAndGet() == 0) {
                    if (queue.isEmpty()) stopAll()
                    else {
                        running.incrementAndGet()
                        Thread { worker() }.start()
                    }
                }
            }
        }
    }

    private fun runQueue() {
        while (true) {
            val job = queue.poll() ?: break
            if (job.cancelled) {
                job.status = "cancelled"
                persist()
                continue
            }
            if (job.status == "paused") continue
            if (job.wifiOnly && !waitForWifi(job)) {
                if (job.cancelled) job.status = "cancelled"
                persist()
                continue
            }
            job.status = "running"
            job.speed = 0
            persist()
            var tries = 0
            while (true) {
                try {
                    download(job)
                    break
                } catch (p: PausedException) {
                    job.status = if (job.cancelled) "cancelled" else "paused"
                    job.pauseRequested = false
                    break
                } catch (e: IOException) {
                    // Se cortó el internet: unos reintentos solitos, continuando donde iba.
                    if (!job.cancelled && !job.pauseRequested && tries < 4) {
                        tries++
                        try { Thread.sleep(1500L * tries) } catch (i: InterruptedException) { }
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
            job.conns = 0
            persist()
            notifyFinished(job)
        }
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

    /** Falló o se canceló: lo bajado se queda guardado para Reintentar. */
    private fun fail(job: DownloadJob, e: Exception) {
        job.status = if (job.cancelled) "cancelled" else "error"
        job.error = if (job.cancelled) "" else (e.message ?: "Error desconocido")
    }

    // ---------- Conexión ----------

    private fun open(urlStr: String, referer: String? = null, from: Long = 0, job: DownloadJob? = null, to: Long = -1): HttpURLConnection {
        var url = urlStr
        repeat(12) {
            val c = URL(url).openConnection() as HttpURLConnection
            c.instanceFollowRedirects = false
            c.connectTimeout = 20000
            c.readTimeout = 45000
            c.setRequestProperty("User-Agent", job?.userAgent?.takeIf { it.isNotBlank() } ?: UA)
            if (job != null && url.contains("mediafire.com")) {
                // Las mismas cookies que tiene el navegador invisible (como Chrome).
                val web = try { android.webkit.CookieManager.getInstance().getCookie(url) } catch (e: Throwable) { null }
                val ck = web?.takeIf { it.isNotBlank() } ?: job.cookie
                if (!ck.isNullOrBlank()) c.setRequestProperty("Cookie", ck)
            }
            c.setRequestProperty("Accept", "text/html,application/xhtml+xml,application/octet-stream,*/*;q=0.8")
            c.setRequestProperty("Accept-Language", "es-MX,es;q=0.9,en;q=0.8")
            // Sin comprimir: los .zip ya vienen comprimidos y así los pedazos cuadran.
            c.setRequestProperty("Accept-Encoding", "identity")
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

    private fun segFile(part: File) = File(part.path + ".seg")

    private fun dropPart(path: String) = dropPartFiles(path)

    /** Total que dice el servidor en Content-Range ("bytes 0-99/1234" → 1234). */
    private fun rangeTotal(c: HttpURLConnection): Long? =
        (c.getHeaderField("Content-Range") ?: "").substringAfter('/', "").trim().toLongOrNull()

    private fun rangeStart(c: HttpURLConnection): Long? =
        (c.getHeaderField("Content-Range") ?: "").substringAfter("bytes ", "").substringBefore('-').trim().toLongOrNull()

    /** Hasta cuántas conexiones puede subir la rampa (solo si es la única descarga activa). */
    private fun maxConns(total: Long): Int = when {
        total >= 150L * 1048576 -> 16
        total >= 48L * 1048576 -> 12
        total >= 12L * 1048576 -> 8
        else -> connCount(total)
    }

    /** Cuántas conexiones usar según el tamaño. */
    private fun connCount(total: Long): Int {
        val n = when {
            total >= 48L * 1048576 -> 8
            total >= 12L * 1048576 -> 6
            else -> 4
        }
        return n.coerceAtMost((total / (512L * 1024)).toInt().coerceAtLeast(1))
    }

    private fun download(job: DownloadJob, attempt: Int = 0) {
        if (attempt > 5) throw Exception("El enlace abrió una página web en vez del archivo. Descárgalo desde el navegador y ábrelo con FunkVault.")

        // MediaFire: primero sacamos el enlace real de la página.
        if (isMediafirePage(job.url)) {
            resolveMediafire(job, null)
        }

        val part0 = if (job.partPath.isNotEmpty()) File(job.partPath) else null

        // Continuar una descarga que iba en partes.
        if (part0 != null && segFile(part0).exists()) {
            val segs = if (job.total > 0 && part0.exists()) loadSegs(segFile(part0), job.total) else null
            if (segs != null) {
                try {
                    parallel(job, part0, segs, null)
                } catch (e: LinkExpired) {
                    // El enlace temporal caducó: sacamos uno nuevo y seguimos donde iba.
                    if (isMediafirePage(job.original) || job.original.contains("drive.google") || job.original.contains("drive.usercontent")) {
                        job.url = job.original
                        return download(job, attempt + 1)
                    }
                    throw Exception("El enlace ya no responde (${e.code}). Lo bajado se guardó: vuelve a intentar más tarde o empieza de cero.")
                } catch (e: RangesRefused) {
                    // El servidor ya no deja continuar: empezamos de cero.
                    dropPart(part0.path)
                    job.partPath = ""
                    return download(job, attempt + 1)
                } catch (e: FileChanged) {
                    dropPart(part0.path)
                    job.partPath = ""
                    return download(job, attempt + 1)
                }
                finish(job, part0)
                return
            }
            dropPart(part0.path)
        }

        val resumeFrom = if (part0 != null && part0.exists()) part0.length() else 0L

        val c = open(job.url, job.referer, resumeFrom, job)
        val code = c.responseCode
        if (code == 416 && part0 != null) {
            c.disconnect()
            // El servidor dice que ya está todo (si cuadra el tamaño).
            if (job.total > 0 && part0.length() == job.total) {
                finish(job, part0)
                return
            }
            dropPart(part0.path)
            job.partPath = ""
            return download(job, attempt + 1)
        }
        if (code >= 400) {
            c.disconnect()
            // Los enlaces temporales de MediaFire caducan: volvemos a sacar uno nuevo.
            if ((code == 403 || code == 410) && isMediafirePage(job.original) && attempt < 3) {
                job.url = job.original
                return download(job, attempt + 1)
            }
            if ((code == 403 || code == 410) && mediafireByWeb(job)) return download(job, attempt + 1)
            if (code == 429 || code >= 500) throw IOException("El servidor está ocupado ($code)")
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

        var resuming = code == 206 && resumeFrom > 0 && part0 != null
        if (resuming) {
            val full = rangeTotal(c)
            // Otro archivo u otro tamaño: no se puede pegar a lo que llevaba.
            if ((job.total > 0 && full != null && full != job.total) || (rangeStart(c) ?: resumeFrom) != resumeFrom) {
                c.disconnect()
                dropPart(part0!!.path)
                job.partPath = ""
                return download(job, attempt + 1)
            }
        }
        val part: File
        if (resuming) {
            part = part0!!
            job.done = resumeFrom
            job.total = rangeTotal(c) ?: (resumeFrom + c.contentLengthLong.coerceAtLeast(0))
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
            job.total = if (code == 206) (rangeTotal(c) ?: c.contentLengthLong.coerceAtLeast(0)) else c.contentLengthLong.coerceAtLeast(0)
        }
        persist()

        // Archivo de más de 1 MB: varias conexiones a la vez (como hace Chrome).
        // Esta primera conexión no se tira: baja el primer pedazo (y sigue si las demás no pueden).
        if (!resuming && (code == 200 || (code == 206 && resumeFrom == 0L)) && job.total >= SPLIT_MIN && !job.noSplit) {
            job.url = c.url.toString()
            val segs = splitSegs(job.total)
            try {
                parallel(job, part, segs, c)
            } catch (e: FileChanged) {
                dropPart(part.path)
                job.partPath = ""
                return download(job, attempt + 1)
            }
            finish(job, part)
            return
        }

        // De corrido (archivos chicos o sin tamaño conocido).
        job.conns = 1
        var lastUpdate = 0L
        var speedMark = System.currentTimeMillis()
        var speedBytes = 0L
        try {
            c.inputStream.use { input ->
                BufferedOutputStream(FileOutputStream(part, resuming), 512 * 1024).use { output ->
                    val buf = ByteArray(64 * 1024)
                    while (true) {
                        if (job.cancelled) throw PausedException()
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
                        if (now - lastUpdate > 800) {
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

    private fun splitSegs(total: Long): MutableList<Seg> {
        val n = connCount(total)
        val size = total / n
        return MutableList(n) { i ->
            val start = i * size
            val end = if (i == n - 1) total - 1 else start + size - 1
            Seg(start, end)
        }
    }

    private fun saveSegs(f: File, segs: List<Seg>) {
        try {
            val txt = synchronized(segs) { segs.sortedBy { it.start }.joinToString(";") { "${it.start},${it.end},${it.flushed}" } }
            val tmp = File(f.path + ".tmp")
            tmp.writeText(txt)
            tmp.renameTo(f)
        } catch (e: Exception) { }
    }

    /** Lee los pedazos guardados; null si no cuadran (entonces se empieza de cero). */
    private fun loadSegs(f: File, total: Long): MutableList<Seg>? = try {
        val segs = f.readText().trim().split(';').map { p ->
            val v = p.split(',').map { it.trim().toLong() }
            Seg(v[0], v[1], v[2].coerceIn(0, v[1] - v[0] + 1))
        }.sortedBy { it.start }.toMutableList()
        var ok = segs.isNotEmpty() && segs.first().start == 0L && segs.last().end == total - 1
        for (i in 1 until segs.size) if (segs[i].start != segs[i - 1].end + 1) ok = false
        if (ok) segs else null
    } catch (e: Exception) {
        null
    }

    /**
     * Baja el archivo con varias conexiones. Cuando una termina su pedazo, le quita
     * la mitad al pedazo más grande que falte, así todas trabajan hasta el final.
     * first: conexión ya abierta desde el byte 0 (si la hay).
     */
    private fun parallel(job: DownloadJob, part: File, segs: MutableList<Seg>, first: HttpURLConnection?) {
        val sf = segFile(part)
        RandomAccessFile(part, "rw").use { if (it.length() != job.total) it.setLength(job.total) }
        job.partPath = part.absolutePath
        saveSegs(sf, segs)
        persist()

        val failure = AtomicReference<Exception?>(null)
        val anyOk = AtomicBoolean(first != null)
        val expired = AtomicInteger(0)
        val refused = AtomicInteger(0)
        val live = AtomicLong(segs.sumOf { it.flushed })
        val active = AtomicInteger(0)
        val url = job.url
        val referer = job.referer

        fun claim(): Seg? = synchronized(segs) {
            segs.firstOrNull { !it.owned && !it.complete() && it.pending == 0L }?.let {
                it.owned = true
                return@synchronized it
            }
            // Robar: la mitad de lo que le falta al pedazo más grande.
            val big = segs.filter { it.owned }.maxByOrNull { it.left() } ?: return@synchronized null
            if (big.left() < STEAL_MIN * 2) return@synchronized null
            val mid = big.pos() + big.left() / 2
            val n = Seg(mid, big.end)
            big.end = mid - 1
            n.owned = true
            segs.add(n)
            n
        }

        fun runWorker(startSeg: Seg?, conn: HttpURLConnection?) {
            var seg: Seg? = startSeg
            var c = conn
            try {
                while (failure.get() == null) {
                    val s = seg ?: claim() ?: break
                    var tries = 0
                    while (true) {
                        try {
                            pullSegment(job, part, url, referer, s, segs, c, anyOk, live, failure)
                            break
                        } catch (e: RangesRefused) {
                            // Esta conexión no pudo (límite de conexiones o sin partes): la soltamos.
                            refused.incrementAndGet()
                            synchronized(segs) { s.owned = false }
                            return
                        } catch (e: LinkExpired) {
                            expired.incrementAndGet()
                            synchronized(segs) { s.owned = false }
                            return
                        } catch (e: FileChanged) {
                            failure.compareAndSet(null, e)
                            return
                        } catch (e: PausedException) {
                            failure.compareAndSet(null, e)
                            return
                        } catch (e: IOException) {
                            c = null
                            if (tries < 5 && !job.cancelled && !job.pauseRequested && failure.get() == null) {
                                tries++
                                try { Thread.sleep(700L * tries) } catch (i: InterruptedException) { }
                                continue
                            }
                            synchronized(segs) { s.owned = false }
                            return
                        } catch (e: Exception) {
                            failure.compareAndSet(null, e)
                            return
                        } finally {
                            c = null
                        }
                    }
                    synchronized(segs) { s.owned = false }
                    seg = null
                }
            } finally {
                active.decrementAndGet()
            }
        }

        val threads = mutableListOf<Thread>()
        val firstSeg: Seg? = if (first != null) synchronized(segs) { segs.first().also { it.owned = true } } else null
        val n = connCount(job.total).coerceAtLeast(1)
        for (i in 0 until n) {
            active.incrementAndGet()
            val t = if (i == 0 && first != null) Thread { runWorker(firstSeg, first) } else Thread { runWorker(null, null) }
            threads.add(t)
            t.start()
            // Un poquito de espacio entre conexiones para no parecer ataque.
            if (i < n - 1) try { Thread.sleep(60) } catch (e: InterruptedException) { }
        }

        var lastSave = 0L
        var mark = System.currentTimeMillis()
        var markDone = live.get()
        job.done = markDone
        // Rampa: si sumar una conexión sube la velocidad, se suma otra; cuando ya no gana, se queda así.
        val maxConns = maxConns(job.total)
        var started = n
        var plateau = maxConns <= n
        var lastAdd = mark + 3000
        var speedAtAdd = 0L
        while (threads.any { it.isAlive }) {
            try { Thread.sleep(300) } catch (i: InterruptedException) { }
            val now = System.currentTimeMillis()
            job.done = live.get().coerceAtMost(job.total)
            job.conns = active.get()
            if (now - mark >= 1000) {
                val inst = (job.done - markDone) * 1000 / (now - mark)
                job.speed = if (job.speed == 0L) inst else (job.speed * 2 + inst) / 3
                mark = now
                markDone = job.done
                updateProgress(job)
            }
            if (!plateau && now - lastAdd >= 2500 && failure.get() == null) {
                lastAdd = now
                val left = job.total - job.done
                val healthy = refused.get() == 0 && expired.get() == 0 && active.get() >= started
                if (!healthy || left < 8L * 1048576 || started >= maxConns || running.get() > 1) {
                    plateau = true
                } else if (speedAtAdd == 0L || job.speed > speedAtAdd + speedAtAdd / 10) {
                    speedAtAdd = job.speed
                    active.incrementAndGet()
                    val t = Thread { runWorker(null, null) }
                    threads.add(t)
                    t.start()
                    started++
                } else {
                    plateau = true
                }
            }
            if (now - lastSave > 2000) {
                lastSave = now
                saveSegs(sf, segs)
            }
            // Si todas las conexiones se fueron y queda algo sin dueño, una nueva lo intenta.
            if (failure.get() == null && active.get() == 0 && anyOk.get() && synchronized(segs) { segs.any { !it.complete() } }) {
                break
            }
        }
        threads.forEach { it.join(3000) }
        job.done = synchronized(segs) { segs.sumOf { it.flushed } }
        job.conns = 0
        saveSegs(sf, segs)
        persist()
        failure.get()?.let { throw it }
        if (synchronized(segs) { segs.any { !it.complete() } }) {
            if (!anyOk.get()) {
                if (expired.get() > 0) throw LinkExpired(403)
                throw RangesRefused()
            }
            throw IOException("La descarga se cortó")
        }
        sf.delete()
    }

    private fun pullSegment(
        job: DownloadJob, part: File, url: String, referer: String?, seg: Seg, segs: MutableList<Seg>,
        conn: HttpURLConnection?, anyOk: AtomicBoolean, live: AtomicLong, failure: AtomicReference<Exception?>,
    ) {
        val from = synchronized(segs) { seg.pos() }
        if (synchronized(segs) { seg.left() } <= 0) return
        // La primera conexión viene desde el byte 0 y puede seguir con los pedazos que nadie tomó.
        val sequential = conn != null
        val c = conn ?: open(url, referer, from, job, synchronized(segs) { seg.end })
        try {
            if (!sequential) {
                val code = c.responseCode
                if (code == 403 || code == 410 || code == 404) throw LinkExpired(code)
                if (code != 206 || (c.contentType ?: "").startsWith("text/html")) throw RangesRefused()
                if ((rangeStart(c) ?: from) != from) throw RangesRefused()
                val t = rangeTotal(c)
                if (t != null && t != job.total) throw FileChanged()
                anyOk.set(true)
            }
            RandomAccessFile(part, "rw").use { raf ->
                c.inputStream.use { input ->
                    val buf = ByteArray(128 * 1024)
                    val acc = ByteArray(1024 * 1024)
                    var accLen = 0
                    fun flush() {
                        if (accLen == 0) return
                        val at = synchronized(segs) { seg.start + seg.flushed }
                        raf.seek(at)
                        raf.write(acc, 0, accLen)
                        synchronized(segs) {
                            seg.flushed += accLen.toLong()
                            seg.pending -= accLen.toLong()
                        }
                        accLen = 0
                    }
                    try {
                        while (true) {
                            if (job.cancelled || job.pauseRequested) throw PausedException()
                            if (failure.get() != null) return
                            var want = synchronized(segs) { seg.left() }
                            if (want <= 0 && sequential) {
                                // Seguimos con el siguiente pedazo si nadie lo ha empezado.
                                flush()
                                want = synchronized(segs) {
                                    val next = segs.firstOrNull { it.start == seg.end + 1 }
                                    if (next != null && !next.owned && next.flushed == 0L && next.pending == 0L) {
                                        seg.end = next.end
                                        segs.remove(next)
                                    }
                                    seg.left()
                                }
                            }
                            if (want <= 0) break
                            val r = input.read(buf, 0, minOf(buf.size.toLong(), want).toInt())
                            if (r < 0) break
                            val take = synchronized(segs) {
                                val t = minOf(r.toLong(), seg.left()).toInt()
                                seg.pending += t.toLong()
                                t
                            }
                            if (take <= 0) break
                            if (accLen + take > acc.size) flush()
                            System.arraycopy(buf, 0, acc, accLen, take)
                            accLen += take
                            live.addAndGet(take.toLong())
                            if (take < r) break
                        }
                    } finally {
                        flush()
                    }
                }
            }
            if (synchronized(segs) { seg.left() } > 0) throw IOException("Una parte se cortó")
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
        segFile(part).delete()
        job.partPath = ""
        if (job.total <= 0) job.total = job.done
        job.status = "done"
        persist()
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
        val now = System.currentTimeMillis()
        if (now - lastNotify < 900) return
        lastNotify = now
        val run = jobs.values.filter { it.status == "running" }
        val pending = jobs.values.count { it.status == "queued" }
        val notif = if (run.size > 1) {
            progressNotification(
                "Bajando ${run.size} mods" + if (pending > 0) " (+$pending en cola)" else "",
                run.sumOf { it.done }, if (run.all { it.total > 0 }) run.sumOf { it.total } else 0,
                false, run.sumOf { it.speed },
            )
        } else {
            progressNotification(job.title + if (pending > 0) " (+$pending en cola)" else "", job.done, job.total, false, job.speed)
        }
        try {
            NotificationManagerCompat.from(this).notify(ONGOING_ID, notif)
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
