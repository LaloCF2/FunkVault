package com.lalocf.funkvault

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.Canvas
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.OpenableColumns
import android.provider.Settings
import android.util.Base64
import android.webkit.WebView
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.core.content.FileProvider
import androidx.core.content.pm.ShortcutInfoCompat
import androidx.core.content.pm.ShortcutManagerCompat
import androidx.core.graphics.drawable.IconCompat
import androidx.core.app.NotificationManagerCompat
import androidx.activity.result.ActivityResult
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.provider.DocumentsContract
import android.content.Context
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import org.json.JSONArray
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.FileOutputStream

@InvokeArg
class LaunchArgs {
    var packageName: String? = null
}

@InvokeArg
class DownloadArgs {
    var id: String? = null
    var url: String? = null
    var fileName: String? = null
    var title: String? = null
    var destDir: String? = null
    var cookie: String? = null
    var userAgent: String? = null
    var referer: String? = null
    var wifiOnly: Boolean = false
}

@InvokeArg
class SafArgs {
    var pkg: String? = null
    var rel: String? = null
    var to: String? = null
    var name: String? = null
    var local: String? = null
    var text: String? = null
    var b64: String? = null
    var max: Long = 0
    var dirs: Array<String>? = null
}

@InvokeArg
class IdArgs {
    var id: String? = null
}

@InvokeArg
class PathArgs {
    var path: String? = null
}

@InvokeArg
class UrlArgs {
    var url: String? = null
}

/**
 * Código Android de FunkVault:
 *  - Permiso de "acceso a todos los archivos".
 *  - Lista de apps instaladas (nombre, versión e ícono) para los motores.
 *  - Abrir un juego.
 *  - Recibir archivos/enlaces con "Abrir con" y "Compartir".
 *
 * El workflow de GitHub copia este archivo dentro del proyecto Android
 * que genera Tauri (src-tauri/gen/android).
 */
@TauriPlugin
class FunkVaultPlugin(private val activity: Activity) : Plugin(activity) {

    // Lo último que llegó con "Abrir con" / "Compartir".
    @Volatile
    private var pending: JSObject? = null

    private var web: WebView? = null
    private var backCallback: OnBackPressedCallback? = null

    override fun load(webView: WebView) {
        super.load(webView)
        web = webView
        handleIntent(activity.intent)
        publishShareShortcut()
        armBackHandler()
    }

    // ---------- Botón atrás ----------
    // Le preguntamos a la interfaz si tiene algo abierto (window.__fvBack).
    // Si no, la app se manda al fondo (sin cerrarse, así las descargas siguen).

    private fun armBackHandler() {
        val act = activity as? ComponentActivity ?: return
        activity.runOnUiThread {
            backCallback?.remove()
            val cb = object : OnBackPressedCallback(true) {
                override fun handleOnBackPressed() {
                    val wv = web
                    if (wv == null) {
                        activity.moveTaskToBack(true)
                        return
                    }
                    wv.evaluateJavascript(
                        "(function(){try{return window.__fvBack?window.__fvBack()===true:false}catch(e){return false}})()"
                    ) { res ->
                        if (res != "true") activity.moveTaskToBack(true)
                    }
                }
            }
            // El último callback agregado tiene prioridad sobre el de Tauri.
            act.onBackPressedDispatcher.addCallback(act, cb)
            backCallback = cb
        }
    }

    /** La interfaz lo llama al arrancar, cuando ya cargaron todos los plugins. */
    @Command
    fun armBack(invoke: Invoke) {
        armBackHandler()
        invoke.resolve(JSObject())
    }

    @Command
    fun openUrl(invoke: Invoke) {
        try {
            val a = invoke.parseArgs(UrlArgs::class.java)
            val url = a.url ?: throw Exception("Falta el enlace")
            if (!url.startsWith("https://") && !url.startsWith("http://") && !url.startsWith("tg://")) {
                throw Exception("Enlace no permitido")
            }
            val i = Intent(Intent.ACTION_VIEW, Uri.parse(url))
            i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            activity.startActivity(i)
            invoke.resolve(JSObject())
        } catch (e: Exception) {
            invoke.reject(e.message ?: "No se pudo abrir el enlace")
        }
    }

    /** Atajo de "Compartir directo" para que FunkVault aparezca arriba al compartir enlaces. */
    private fun publishShareShortcut() {
        try {
            val intent = Intent(activity, activity.javaClass)
            intent.action = Intent.ACTION_SEND
            intent.type = "text/plain"
            val shortcut = ShortcutInfoCompat.Builder(activity, "funkvault_share")
                .setShortLabel("FunkVault")
                .setLongLabel("Instalar con FunkVault")
                .setIcon(IconCompat.createWithResource(activity, R.mipmap.ic_launcher))
                .setIntent(intent)
                .setLongLived(true)
                .setCategories(setOf("com.lalocf.funkvault.category.SHARE_TARGET"))
                .build()
            ShortcutManagerCompat.pushDynamicShortcut(activity, shortcut)
        } catch (e: Exception) {
            // No es grave si el móvil no lo soporta.
        }
    }

    override fun onNewIntent(intent: Intent) {
        handleIntent(intent)
    }

    // ---------- Permiso de archivos ----------

    private fun hasAccess(): Boolean {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            Environment.isExternalStorageManager()
        } else {
            activity.checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) ==
                PackageManager.PERMISSION_GRANTED
        }
    }

    @Suppress("DEPRECATION")
    private fun storageRoot(): String {
        return Environment.getExternalStorageDirectory().absolutePath
    }

    @Command
    fun checkAccess(invoke: Invoke) {
        val ret = JSObject()
        ret.put("granted", hasAccess())
        ret.put("root", storageRoot())
        invoke.resolve(ret)
    }

    @Command
    fun requestAccess(invoke: Invoke) {
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                try {
                    val intent = Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION)
                    intent.data = Uri.parse("package:" + activity.packageName)
                    activity.startActivity(intent)
                } catch (e: Exception) {
                    activity.startActivity(Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION))
                }
            } else {
                activity.requestPermissions(
                    arrayOf(
                        Manifest.permission.READ_EXTERNAL_STORAGE,
                        Manifest.permission.WRITE_EXTERNAL_STORAGE
                    ),
                    4100
                )
            }
            val ret = JSObject()
            ret.put("opened", true)
            invoke.resolve(ret)
        } catch (e: Exception) {
            invoke.reject(e.message ?: "No se pudo abrir la pantalla de permisos")
        }
    }

    // ---------- Apps instaladas ----------

    private fun iconToDataUrl(pm: PackageManager, info: ApplicationInfo): String {
        return try {
            val drawable = pm.getApplicationIcon(info)
            val size = 96
            val bmp = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
            val canvas = Canvas(bmp)
            drawable.setBounds(0, 0, size, size)
            drawable.draw(canvas)
            val out = ByteArrayOutputStream()
            bmp.compress(Bitmap.CompressFormat.PNG, 100, out)
            bmp.recycle()
            "data:image/png;base64," + Base64.encodeToString(out.toByteArray(), Base64.NO_WRAP)
        } catch (e: Exception) {
            ""
        }
    }

    @Command
    fun listApps(invoke: Invoke) {
        Thread {
            try {
                val pm = activity.packageManager
                @Suppress("DEPRECATION")
                val apps = pm.getInstalledApplications(0)
                val arr = JSONArray()
                for (info in apps) {
                    if ((info.flags and ApplicationInfo.FLAG_SYSTEM) != 0) continue
                    if (info.packageName == activity.packageName) continue
                    if (pm.getLaunchIntentForPackage(info.packageName) == null) continue
                    val version = try {
                        @Suppress("DEPRECATION")
                        pm.getPackageInfo(info.packageName, 0).versionName ?: ""
                    } catch (e: Exception) {
                        ""
                    }
                    val o = JSObject()
                    o.put("package", info.packageName)
                    o.put("label", pm.getApplicationLabel(info).toString())
                    o.put("version", version)
                    o.put("icon", iconToDataUrl(pm, info))
                    arr.put(o)
                }
                val ret = JSObject()
                ret.put("apps", arr)
                invoke.resolve(ret)
            } catch (e: Exception) {
                invoke.reject(e.message ?: "No se pudo leer la lista de apps")
            }
        }.start()
    }

    @Command
    fun launchApp(invoke: Invoke) {
        try {
            val args = invoke.parseArgs(LaunchArgs::class.java)
            val pkg = args.packageName ?: ""
            val intent = activity.packageManager.getLaunchIntentForPackage(pkg)
            if (intent == null) {
                invoke.reject("No encontré la app $pkg (¿está instalada?)")
                return
            }
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            activity.startActivity(intent)
            val ret = JSObject()
            ret.put("opened", true)
            invoke.resolve(ret)
        } catch (e: Exception) {
            invoke.reject(e.message ?: "No se pudo abrir el juego")
        }
    }

    // ---------- "Abrir con" y "Compartir" ----------

    @Command
    fun takePendingImport(invoke: Invoke) {
        val current = pending
        val ret = JSObject()
        if (current == null) {
            ret.put("kind", "none")
        } else {
            val kind = current.optString("kind")
            // Si todavía se está copiando, no lo borramos.
            if (kind != "copying") pending = null
            ret.put("kind", kind)
            ret.put("path", current.optString("path"))
            ret.put("name", current.optString("name"))
            ret.put("text", current.optString("text"))
            ret.put("error", current.optString("error"))
        }
        invoke.resolve(ret)
    }

    private fun handleIntent(intent: Intent?) {
        if (intent == null) return
        // Toque en la notificación de "Descarga lista".
        intent.getStringExtra(DownloadService.EXTRA_OPEN)?.let { path ->
            val o = JSObject()
            o.put("kind", "download")
            o.put("path", path)
            o.put("name", File(path).name)
            pending = o
            intent.removeExtra(DownloadService.EXTRA_OPEN)
            return
        }
        try {
            when (intent.action) {
                Intent.ACTION_VIEW -> {
                    val uri = intent.data ?: return
                    val scheme = uri.scheme ?: ""
                    if (scheme == "http" || scheme == "https") {
                        setText(uri.toString())
                    } else {
                        copyUri(uri)
                    }
                }
                Intent.ACTION_SEND -> {
                    @Suppress("DEPRECATION")
                    val stream = intent.getParcelableExtra<Uri>(Intent.EXTRA_STREAM)
                    val text = intent.getStringExtra(Intent.EXTRA_TEXT)
                    if (stream != null) {
                        copyUri(stream)
                    } else if (!text.isNullOrBlank()) {
                        setText(text)
                    } else {
                        return
                    }
                }
                else -> return
            }
            // Evita procesar el mismo archivo dos veces.
            activity.intent = Intent()
        } catch (e: Exception) {
            val o = JSObject()
            o.put("kind", "error")
            o.put("error", e.message ?: "No se pudo recibir el archivo")
            pending = o
        }
    }

    private fun setText(text: String) {
        val o = JSObject()
        o.put("kind", "text")
        o.put("text", text)
        pending = o
    }

    private fun displayName(uri: Uri): String {
        var name: String? = null
        try {
            activity.contentResolver.query(uri, null, null, null, null)?.use { cursor ->
                val idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                if (idx >= 0 && cursor.moveToFirst()) name = cursor.getString(idx)
            }
        } catch (e: Exception) {
            // Algunos gestores no dan el nombre.
        }
        if (name.isNullOrBlank()) name = uri.lastPathSegment?.substringAfterLast('/')
        if (name.isNullOrBlank()) name = "mod.zip"
        return name!!.replace(Regex("[\\\\/:*?\"<>|]"), "_")
    }

    private fun copyUri(uri: Uri) {
        val name = displayName(uri)
        val copying = JSObject()
        copying.put("kind", "copying")
        copying.put("name", name)
        pending = copying
        Thread {
            try {
                val dir = File(activity.cacheDir, "imports")
                dir.mkdirs()
                val out = File(dir, System.currentTimeMillis().toString() + "-" + name)
                val input = activity.contentResolver.openInputStream(uri)
                    ?: throw Exception("No se pudo abrir el archivo")
                input.use { inp -> FileOutputStream(out).use { o -> inp.copyTo(o, 256 * 1024) } }
                val done = JSObject()
                done.put("kind", "file")
                done.put("path", out.absolutePath)
                done.put("name", name)
                pending = done
            } catch (e: Exception) {
                val err = JSObject()
                err.put("kind", "error")
                err.put("name", name)
                err.put("error", e.message ?: "No se pudo copiar el archivo")
                pending = err
            }
        }.start()
    }

    // ---------- Descargas en segundo plano ----------

    @Command
    fun enqueueDownload(invoke: Invoke) {
        try {
            val a = invoke.parseArgs(DownloadArgs::class.java)
            val job = DownloadJob(
                id = a.id ?: System.currentTimeMillis().toString(),
                url = a.url ?: throw Exception("Falta el enlace"),
                fileName = a.fileName,
                title = a.title ?: "Mod",
                destDir = a.destDir ?: throw Exception("Falta la carpeta de destino"),
                cookie = a.cookie,
                userAgent = a.userAgent,
            )
            job.referer = a.referer
            job.wifiOnly = a.wifiOnly
            DownloadService.enqueue(activity, job)
            val ret = JSObject()
            ret.put("id", job.id)
            invoke.resolve(ret)
        } catch (e: Exception) {
            invoke.reject(e.message ?: "No se pudo agregar la descarga")
        }
    }

    @Command
    fun downloadStatus(invoke: Invoke) {
        DownloadService.restore(activity)
        val arr = JSONArray()
        for (j in DownloadService.jobs.values.sortedBy { it.created }) {
            val o = JSObject()
            o.put("id", j.id)
            o.put("title", j.title)
            o.put("url", j.url)
            o.put("status", j.status)
            o.put("done", j.done)
            o.put("total", j.total)
            o.put("path", j.path)
            o.put("name", j.name)
            o.put("error", j.error)
            o.put("speed", j.speed)
            o.put("wifiOnly", j.wifiOnly)
            o.put("created", j.created)
            o.put("conns", j.conns)
            arr.put(o)
        }
        val ret = JSObject()
        ret.put("jobs", arr)
        invoke.resolve(ret)
    }

    @Command
    fun cancelDownload(invoke: Invoke) {
        val a = invoke.parseArgs(IdArgs::class.java)
        a.id?.let { DownloadService.cancel(it) }
        invoke.resolve(JSObject())
    }

    @Command
    fun pauseDownload(invoke: Invoke) {
        val a = invoke.parseArgs(IdArgs::class.java)
        a.id?.let { DownloadService.pause(it) }
        invoke.resolve(JSObject())
    }

    @Command
    fun resumeDownload(invoke: Invoke) {
        val a = invoke.parseArgs(IdArgs::class.java)
        a.id?.let { DownloadService.resume(activity, it) }
        invoke.resolve(JSObject())
    }

    /** Empezar una descarga de cero (borra lo que llevaba). */
    @Command
    fun restartDownload(invoke: Invoke) {
        val a = invoke.parseArgs(IdArgs::class.java)
        a.id?.let { DownloadService.restart(activity, it) }
        invoke.resolve(JSObject())
    }

    /** Quitarla de la lista y borrar lo que llevaba. */
    @Command
    fun discardDownload(invoke: Invoke) {
        val a = invoke.parseArgs(IdArgs::class.java)
        a.id?.let { DownloadService.discard(it) }
        invoke.resolve(JSObject())
    }

    /** Cuántas descargas a la vez (1 a 4). */
    @Command
    fun setDownloadSlots(invoke: Invoke) {
        val a = invoke.parseArgs(IdArgs::class.java)
        DownloadService.slots = (a.id?.toIntOrNull() ?: 2).coerceIn(1, 4)
        invoke.resolve(JSObject())
    }

    @Command
    fun downloadNow(invoke: Invoke) {
        val a = invoke.parseArgs(IdArgs::class.java)
        a.id?.let { DownloadService.now(activity, it) }
        invoke.resolve(JSObject())
    }

    /** Vibración cortita al tocar (no necesita permiso). */
    @Command
    fun haptic(invoke: Invoke) {
        val a = invoke.parseArgs(IdArgs::class.java)
        activity.runOnUiThread {
            val kind = when (a.id) {
                "heavy" -> android.view.HapticFeedbackConstants.LONG_PRESS
                "confirm" -> if (Build.VERSION.SDK_INT >= 30) android.view.HapticFeedbackConstants.CONFIRM
                    else android.view.HapticFeedbackConstants.VIRTUAL_KEY
                else -> android.view.HapticFeedbackConstants.KEYBOARD_TAP
            }
            web?.performHapticFeedback(kind)
        }
        invoke.resolve(JSObject())
    }

    @Command
    fun clearFinishedDownloads(invoke: Invoke) {
        DownloadService.clearFinished()
        invoke.resolve(JSObject())
    }

    // ---------- Notificaciones ----------

    @Command
    fun notificationsEnabled(invoke: Invoke) {
        val ret = JSObject()
        ret.put("enabled", NotificationManagerCompat.from(activity).areNotificationsEnabled())
        invoke.resolve(ret)
    }

    @Command
    fun requestNotifications(invoke: Invoke) {
        if (Build.VERSION.SDK_INT >= 33 &&
            activity.checkSelfPermission("android.permission.POST_NOTIFICATIONS") != PackageManager.PERMISSION_GRANTED
        ) {
            activity.requestPermissions(arrayOf("android.permission.POST_NOTIFICATIONS"), 4101)
        }
        invoke.resolve(JSObject())
    }

    // ---------- Instalar APK ----------

    private fun canInstall(): Boolean =
        Build.VERSION.SDK_INT < Build.VERSION_CODES.O || activity.packageManager.canRequestPackageInstalls()

    @Command
    fun canInstallApks(invoke: Invoke) {
        val ret = JSObject()
        ret.put("allowed", canInstall())
        invoke.resolve(ret)
    }

    @Command
    fun openInstallSettings(invoke: Invoke) {
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                val i = Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES)
                i.data = Uri.parse("package:" + activity.packageName)
                activity.startActivity(i)
            }
            invoke.resolve(JSObject())
        } catch (e: Exception) {
            invoke.reject(e.message ?: "No se pudo abrir el ajuste")
        }
    }

    private fun uriFor(file: File): Uri =
        FileProvider.getUriForFile(activity, activity.packageName + ".fvprovider", file)

    /** Crea (si no existen) las carpetas propias de la app en Android/data, obb y media y devuelve sus rutas. */
    @Command
    fun appDirs(invoke: Invoke) {
        try {
            val r = JSObject()
            r.put("data", activity.getExternalFilesDir(null)?.absolutePath ?: "")
            r.put("obb", activity.obbDir?.absolutePath ?: "")
            @Suppress("DEPRECATION")
            r.put("media", activity.externalMediaDirs.firstOrNull()?.absolutePath ?: "")
            invoke.resolve(r)
        } catch (e: Exception) {
            invoke.reject(e.message ?: "No se pudieron preparar las carpetas")
        }
    }

    /** Qué es un APK antes de instalarlo: nombre, paquete, versión, ícono y si ya está instalado. */
    @Command
    fun apkInfo(invoke: Invoke) {
        Thread {
            try {
                val a = invoke.parseArgs(PathArgs::class.java)
                val path = a.path ?: throw Exception("Falta el archivo")
                if (!File(path).exists()) throw Exception("No encontré el APK")
                val pm = activity.packageManager
                @Suppress("DEPRECATION")
                val info = pm.getPackageArchiveInfo(path, 0) ?: throw Exception("El APK está dañado o incompleto")
                val ai = info.applicationInfo
                val ret = JSObject()
                ret.put("package", info.packageName)
                ret.put("version", info.versionName ?: "")
                if (ai != null) {
                    ai.sourceDir = path
                    ai.publicSourceDir = path
                    ret.put("label", pm.getApplicationLabel(ai).toString())
                    ret.put("icon", iconToDataUrl(pm, ai))
                } else {
                    ret.put("label", File(path).nameWithoutExtension)
                }
                val installed = try {
                    @Suppress("DEPRECATION")
                    pm.getPackageInfo(info.packageName, 0).versionName ?: "?"
                } catch (e: Exception) {
                    null
                }
                if (installed != null) ret.put("installed", installed)
                invoke.resolve(ret)
            } catch (e: Exception) {
                invoke.reject(e.message ?: "No se pudo leer el APK")
            }
        }.start()
    }

    @Command
    fun installApk(invoke: Invoke) {
        try {
            val a = invoke.parseArgs(PathArgs::class.java)
            val file = File(a.path ?: throw Exception("Falta el archivo"))
            if (!file.exists()) throw Exception("No encontré el APK")
            val ret = JSObject()
            if (!canInstall()) {
                ret.put("needsPermission", true)
                invoke.resolve(ret)
                return
            }
            val i = Intent(Intent.ACTION_VIEW)
            i.setDataAndType(uriFor(file), "application/vnd.android.package-archive")
            i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
            activity.startActivity(i)
            ret.put("started", true)
            invoke.resolve(ret)
        } catch (e: Exception) {
            invoke.reject(e.message ?: "No se pudo instalar el APK")
        }
    }

    @Command
    fun shareFile(invoke: Invoke) {
        try {
            val a = invoke.parseArgs(PathArgs::class.java)
            val file = File(a.path ?: throw Exception("Falta el archivo"))
            val i = Intent(Intent.ACTION_SEND)
            val low = file.name.lowercase()
            i.type = when {
                low.endsWith(".zip") -> "application/zip"
                low.endsWith(".txt") || low.endsWith(".log") -> "text/plain"
                low.endsWith(".json") -> "application/json"
                else -> "application/octet-stream"
            }
            i.putExtra(Intent.EXTRA_STREAM, uriFor(file))
            i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            val chooser = Intent.createChooser(i, "Compartir ${file.name}")
            chooser.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            activity.startActivity(chooser)
            invoke.resolve(JSObject())
        } catch (e: Exception) {
            invoke.reject(e.message ?: "No se pudo compartir")
        }
    }

    // ---------- Internet: ¿Wi-Fi o datos? ----------

    @Command
    fun netInfo(invoke: Invoke) {
        val ret = JSObject()
        try {
            val cm = activity.getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
            val net = if (Build.VERSION.SDK_INT >= 23) cm.activeNetwork else null
            val caps = if (net != null) cm.getNetworkCapabilities(net) else null
            ret.put("online", caps != null || (Build.VERSION.SDK_INT < 23 && cm.activeNetworkInfo?.isConnected == true))
            ret.put("wifi", caps?.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) == true ||
                caps?.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET) == true)
            ret.put("cellular", caps?.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) == true)
            ret.put("metered", cm.isActiveNetworkMetered)
        } catch (e: Exception) {
            ret.put("online", true)
            ret.put("wifi", true)
            ret.put("cellular", false)
            ret.put("metered", false)
        }
        invoke.resolve(ret)
    }

    // ---------- MediaFire con navegador invisible ----------

    @Command
    fun resolveWeb(invoke: Invoke) {
        val a = invoke.parseArgs(UrlArgs::class.java)
        val url = a.url ?: return invoke.reject("Falta el enlace")
        if (!url.startsWith("https://") && !url.startsWith("http://")) return invoke.reject("Enlace no permitido")
        WebResolver.resolve(activity, url, 35000) { r, err ->
            if (r == null) {
                invoke.reject(err ?: "No se pudo sacar el enlace")
            } else {
                val o = JSObject()
                o.put("url", r.url)
                o.put("cookie", r.cookie)
                o.put("userAgent", r.userAgent)
                o.put("referer", r.referer)
                invoke.resolve(o)
            }
        }
    }

    // ---------- Elegir un comprimido del móvil ----------

    @Command
    fun pickArchive(invoke: Invoke) {
        try {
            val i = Intent(Intent.ACTION_OPEN_DOCUMENT)
            i.addCategory(Intent.CATEGORY_OPENABLE)
            i.type = "*/*"
            i.putExtra(
                Intent.EXTRA_MIME_TYPES,
                arrayOf(
                    "application/zip", "application/x-zip-compressed", "application/x-7z-compressed",
                    "application/x-rar-compressed", "application/vnd.rar", "application/octet-stream",
                    "application/vnd.android.package-archive"
                )
            )
            startActivityForResult(invoke, i, "pickArchiveResult")
        } catch (e: Exception) {
            invoke.reject(e.message ?: "No se pudo abrir el selector de archivos")
        }
    }

    @ActivityCallback
    fun pickArchiveResult(invoke: Invoke, result: ActivityResult) {
        val uri = result.data?.data
        if (result.resultCode != Activity.RESULT_OK || uri == null) {
            val r = JSObject()
            r.put("cancelled", true)
            invoke.resolve(r)
            return
        }
        val name = displayName(uri)
        Thread {
            try {
                val dir = File(activity.cacheDir, "imports")
                dir.mkdirs()
                val out = File(dir, System.currentTimeMillis().toString() + "-" + name)
                val input = activity.contentResolver.openInputStream(uri) ?: throw Exception("No se pudo abrir el archivo")
                input.use { inp -> FileOutputStream(out).use { o -> inp.copyTo(o, 256 * 1024) } }
                val r = JSObject()
                r.put("path", out.absolutePath)
                r.put("name", name)
                invoke.resolve(r)
            } catch (e: Exception) {
                invoke.reject(e.message ?: "No se pudo copiar el archivo")
            }
        }.start()
    }

    // ---------- Carpetas de Android/data (FNF oficial) ----------

    private fun saf(invoke: Invoke): SafArgs {
        val a = invoke.parseArgs(SafArgs::class.java)
        if (a.pkg.isNullOrBlank() || a.pkg!!.contains('/')) throw Exception("Paquete no válido")
        return a
    }

    private fun safRun(invoke: Invoke, block: (SafArgs) -> JSObject) {
        Thread {
            try {
                invoke.resolve(block(saf(invoke)))
            } catch (e: Exception) {
                invoke.reject(e.message ?: "Error con la carpeta")
            }
        }.start()
    }

    @Command
    fun safStatus(invoke: Invoke) {
        try {
            val a = saf(invoke)
            val r = JSObject()
            r.put("granted", Saf.granted(activity, a.pkg!!))
            r.put("provider", Saf.providerAuthority(activity, a.pkg!!) != null)
            r.put("sdk", Build.VERSION.SDK_INT)
            invoke.resolve(r)
        } catch (e: Exception) {
            invoke.reject(e.message ?: "Error")
        }
    }

    private var safPending: String? = null

    @Command
    fun safRequest(invoke: Invoke) {
        try {
            val a = saf(invoke)
            safPending = a.pkg
            val i = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE)
            i.addFlags(
                Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION or
                    Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION or Intent.FLAG_GRANT_PREFIX_URI_PERMISSION
            )
            if (Build.VERSION.SDK_INT >= 26) i.putExtra(DocumentsContract.EXTRA_INITIAL_URI, Saf.initialUri(activity, a.pkg!!))
            startActivityForResult(invoke, i, "safResult")
        } catch (e: Exception) {
            invoke.reject(e.message ?: "No se pudo abrir el selector de carpetas")
        }
    }

    @ActivityCallback
    fun safResult(invoke: Invoke, result: ActivityResult) {
        val pkg = safPending ?: ""
        val r = JSObject()
        val uri = result.data?.data
        if (result.resultCode != Activity.RESULT_OK || uri == null) {
            r.put("granted", false)
            r.put("reason", "cancel")
            invoke.resolve(r)
            return
        }
        // Primero se toma el permiso (si no, no se puede ver qué trae la carpeta).
        try {
            Saf.takePermission(activity, uri)
        } catch (e: Exception) { }
        val picked = try { DocumentsContract.getTreeDocumentId(uri) } catch (e: Exception) { "" }
        if (!Saf.accepts(activity, uri, pkg)) {
            Saf.releasePermission(activity, uri)
            r.put("granted", false)
            r.put("reason", "wrong")
            r.put("picked", picked)
            invoke.resolve(r)
            return
        }
        Saf.remember(activity, pkg, uri)
        r.put("granted", true)
        r.put("picked", picked)
        r.put("authority", uri.authority ?: "")
        invoke.resolve(r)
    }

    /** Lista los mods de V-Slice de una vez (nombre, meta, ícono y datos de FunkVault). */
    @Command
    fun safListMods(invoke: Invoke) = safRun(invoke) { a ->
        val pkg = a.pkg!!
        val arr = JSONArray()
        for (dir in a.dirs ?: arrayOf("files/mods")) {
            val items = Saf.list(activity, pkg, dir) ?: continue
            for (it in items) {
                if (!it.dir) continue
                val base = "$dir/${it.name}"
                val children = Saf.list(activity, pkg, base) ?: emptyList()
                val names = children.associateBy { c -> c.name }
                val o = JSObject()
                o.put("id", it.name)
                o.put("dir", dir)
                o.put("modified", it.modified)
                o.put("children", JSONArray(children.map { c -> c.name + if (c.dir) "/" else "" }))
                names["_polymod_meta.json"]?.let { _ ->
                    Saf.readBytes(activity, pkg, "$base/_polymod_meta.json", 200_000)?.let { b -> o.put("polymod", String(b)) }
                }
                names["pack.json"]?.let { _ ->
                    Saf.readBytes(activity, pkg, "$base/pack.json", 200_000)?.let { b -> o.put("pack", String(b)) }
                }
                names[".funkvault.json"]?.let { _ ->
                    Saf.readBytes(activity, pkg, "$base/.funkvault.json", 200_000)?.let { b -> o.put("fv", String(b)) }
                }
                val icon = names["_polymod_icon.png"] ?: names["pack.png"]
                if (icon != null && icon.size in 1..400_000) {
                    Saf.readBytes(activity, pkg, "$base/${icon.name}", 400_000)?.let { b -> o.put("icon", "data:image/png;base64," + Saf.b64(b)) }
                }
                arr.put(o)
            }
        }
        val r = JSObject()
        r.put("mods", arr)
        r
    }

    @Command
    fun safList(invoke: Invoke) = safRun(invoke) { a ->
        val items = Saf.list(activity, a.pkg!!, a.rel ?: "")
        val r = JSObject()
        r.put("exists", items != null)
        r.put("items", JSONArray((items ?: emptyList()).map { i ->
            val o = JSObject()
            o.put("name", i.name)
            o.put("dir", i.dir)
            o.put("size", i.size)
            o.put("modified", i.modified)
            o
        }))
        r
    }

    @Command
    fun safRead(invoke: Invoke) = safRun(invoke) { a ->
        val b = Saf.readBytes(activity, a.pkg!!, a.rel ?: "", if (a.max > 0) a.max else 5_000_000)
        val r = JSObject()
        r.put("exists", b != null)
        if (b != null) {
            if (a.name == "b64") r.put("b64", Saf.b64(b)) else r.put("text", String(b))
        }
        r
    }

    @Command
    fun safWrite(invoke: Invoke) = safRun(invoke) { a ->
        val data = a.b64?.let { android.util.Base64.decode(it, android.util.Base64.DEFAULT) } ?: (a.text ?: "").toByteArray()
        Saf.writeBytes(activity, a.pkg!!, a.rel ?: throw Exception("Falta la ruta"), data)
        JSObject()
    }

    @Command
    fun safMkdirs(invoke: Invoke) = safRun(invoke) { a ->
        Saf.mkdirs(activity, a.pkg!!, a.rel ?: "")
        JSObject()
    }

    @Command
    fun safDelete(invoke: Invoke) = safRun(invoke) { a ->
        Saf.delete(activity, a.pkg!!, a.rel ?: throw Exception("Falta la ruta"))
        JSObject()
    }

    @Command
    fun safRename(invoke: Invoke) = safRun(invoke) { a ->
        Saf.rename(activity, a.pkg!!, a.rel ?: throw Exception("Falta la ruta"), a.name ?: throw Exception("Falta el nombre"))
        JSObject()
    }

    @Command
    fun safMove(invoke: Invoke) = safRun(invoke) { a ->
        Saf.move(activity, a.pkg!!, a.rel ?: throw Exception("Falta la ruta"), a.to ?: "")
        JSObject()
    }

    @Command
    fun safCopyIn(invoke: Invoke) = safRun(invoke) { a ->
        val f = File(a.local ?: throw Exception("Falta el archivo"))
        if (!f.exists()) throw Exception("No existe ${f.name}")
        val n = Saf.copyIn(activity, a.pkg!!, f, a.to ?: "")
        val r = JSObject()
        r.put("files", n)
        r
    }

    @Command
    fun safCopyOut(invoke: Invoke) = safRun(invoke) { a ->
        val dir = File(a.local ?: throw Exception("Falta la carpeta"))
        dir.mkdirs()
        val out = Saf.copyOut(activity, a.pkg!!, a.rel ?: throw Exception("Falta la ruta"), dir)
        val r = JSObject()
        r.put("path", out.absolutePath)
        r
    }

    @Command
    fun safUsage(invoke: Invoke) = safRun(invoke) { a ->
        val u = Saf.usage(activity, a.pkg!!, a.rel ?: "")
        val r = JSObject()
        r.put("size", u[0])
        r.put("files", u[1])
        r
    }
}
