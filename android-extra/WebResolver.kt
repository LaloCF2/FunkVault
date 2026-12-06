package com.lalocf.funkvault

import android.annotation.SuppressLint
import android.content.Context
import android.os.Handler
import android.os.Looper
import android.webkit.CookieManager
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * Abre una página (MediaFire) en un navegador invisible, igual que si la abrieras tú,
 * y toca el botón de descarga de verdad. El enlace que sale de ese toque es el mismo
 * que usaría Chrome (con sus cookies), así MediaFire no lo regresa a su página.
 */
object WebResolver {
    class Result(val url: String, val cookie: String, val userAgent: String, val referer: String)

    /** Busca el botón; si lo encuentra lo toca (una vez) y devuelve el enlace que tenga. */
    private val JS = """
        (function(){
          try {
            var a = document.getElementById('downloadButton')
              || document.querySelector('a[aria-label="Download file"]')
              || document.querySelector('a.input.popsok')
              || document.querySelector('a[href*="download"][href*=".mediafire.com/"]');
            var out = '';
            if (a) {
              var s = a.getAttribute('data-scrambled-url');
              if (s) { try { out = atob(s); } catch (e) {} }
              if (!/^https?:/.test(out)) out = a.href || '';
            }
            if (!/^https?:\/\/download/.test(out)) {
              var m = document.documentElement.innerHTML.match(/https?:\/\/download\d*\.mediafire\.com\/[^"'\s<>\\]+/);
              if (m) out = m[0];
            }
            var err = '';
            var t = (document.title || '') + ' ' + (document.body ? document.body.innerText.slice(0, 3000) : '');
            if (/invalid or deleted|file removed|has been deleted|ha sido eliminado/i.test(t)) err = 'deleted';
            if (/dangerous|blocked for violation/i.test(t)) err = 'blocked';
            var clicked = false;
            if (a && !window.__fvClicked) {
              window.__fvClicked = true;
              clicked = true;
              try { a.click(); } catch (e) {}
            }
            return JSON.stringify({ url: /^https?:/.test(out) ? out : '', err: err, clicked: clicked });
          } catch (e) { return JSON.stringify({ url: '', err: '', clicked: false }); }
        })()
    """.trimIndent()

    private val DIRECT = Regex("^https?://download\\d*\\.mediafire\\.com/", RegexOption.IGNORE_CASE)

    @SuppressLint("SetJavaScriptEnabled")
    fun resolve(ctx: Context, page: String, timeoutMs: Long, done: (Result?, String?) -> Unit) {
        val main = Handler(Looper.getMainLooper())
        main.post {
            var finished = false
            val wv = try {
                WebView(ctx)
            } catch (e: Exception) {
                done(null, "No se pudo abrir el navegador invisible")
                return@post
            }
            // Enlace que vimos en el botón (por si el toque no arranca la descarga).
            var seen: String? = null
            var clickedAt = 0L

            fun finish(r: Result?, err: String?) {
                if (finished) return
                finished = true
                try {
                    wv.stopLoading()
                    wv.destroy()
                } catch (e: Exception) { }
                done(r, err)
            }

            wv.settings.javaScriptEnabled = true
            wv.settings.domStorageEnabled = true
            wv.settings.loadsImagesAutomatically = false
            wv.settings.javaScriptCanOpenWindowsAutomatically = false
            wv.settings.setSupportMultipleWindows(false)
            val ua = wv.settings.userAgentString
            val cm = CookieManager.getInstance()
            cm.setAcceptCookie(true)
            cm.setAcceptThirdPartyCookies(wv, true)

            fun result(u: String): Result {
                cm.flush()
                return Result(u, cm.getCookie(u) ?: "", ua, wv.url ?: page)
            }

            fun check() {
                if (finished) return
                wv.evaluateJavascript(JS) { raw ->
                    if (finished) return@evaluateJavascript
                    try {
                        // evaluateJavascript devuelve el texto entre comillas: hay que "desempacarlo".
                        val json = org.json.JSONObject(org.json.JSONTokener(raw).nextValue() as String)
                        val url = json.optString("url")
                        val err = json.optString("err")
                        if (json.optBoolean("clicked")) clickedAt = System.currentTimeMillis()
                        when {
                            err == "deleted" -> finish(null, "El archivo de MediaFire fue borrado o el enlace ya no sirve.")
                            err == "blocked" -> finish(null, "MediaFire bloqueó este archivo.")
                            url.isNotEmpty() -> {
                                seen = url
                                // Le damos unos segundos al toque para que arranque la descarga real;
                                // si no arranca, usamos el enlace del botón.
                                if (clickedAt > 0 && System.currentTimeMillis() - clickedAt > 6000) {
                                    finish(result(url), null)
                                } else {
                                    main.postDelayed({ check() }, 1000)
                                }
                            }
                            else -> main.postDelayed({ check() }, 1200)
                        }
                    } catch (e: Exception) {
                        main.postDelayed({ check() }, 1200)
                    }
                }
            }

            wv.webViewClient = object : WebViewClient() {
                override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
                    val u = request.url.toString()
                    // Dejamos que cargue: si es el archivo, el DownloadListener nos da el enlace final.
                    if (DIRECT.containsMatchIn(u)) seen = u
                    return false
                }

                override fun onPageFinished(view: WebView, url: String) {
                    main.postDelayed({ check() }, 400)
                }
            }
            wv.setDownloadListener { url, _, _, _, _ ->
                // Esto es exactamente lo que Chrome bajaría.
                finish(result(url), null)
            }
            main.postDelayed({
                val s = seen
                if (s != null) finish(result(s), null)
                else finish(null, "MediaFire tardó demasiado en responder.")
            }, timeoutMs)
            wv.loadUrl(page)
        }
    }

    /** Igual que resolve pero esperando aquí (para usarlo desde el hilo de descargas). */
    fun resolveBlocking(ctx: Context, page: String, timeoutMs: Long): Pair<Result?, String?> {
        val latch = CountDownLatch(1)
        var out: Pair<Result?, String?> = null to null
        resolve(ctx.applicationContext, page, timeoutMs) { r, e ->
            out = r to e
            latch.countDown()
        }
        latch.await(timeoutMs + 5000, TimeUnit.MILLISECONDS)
        return out
    }
}
