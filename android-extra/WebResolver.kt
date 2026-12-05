package com.lalocf.funkvault

import android.annotation.SuppressLint
import android.app.Activity
import android.os.Handler
import android.os.Looper
import android.webkit.CookieManager
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient

/**
 * Abre una página (MediaFire) en un navegador invisible, igual que si la abrieras tú,
 * y saca el enlace real del botón de descarga. Sirve aunque MediaFire cambie su página
 * o pida pasar una revisión de "no eres robot" que solo se resuelve con un navegador.
 */
object WebResolver {
    class Result(val url: String, val cookie: String, val userAgent: String, val referer: String)

    private val JS = """
        (function(){
          try {
            var a = document.getElementById('downloadButton')
              || document.querySelector('a[aria-label="Download file"]')
              || document.querySelector('a.input.popsok');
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
            return JSON.stringify({ url: /^https?:/.test(out) ? out : '', err: err, title: document.title || '' });
          } catch (e) { return JSON.stringify({ url: '', err: '', title: '' }); }
        })()
    """.trimIndent()

    @SuppressLint("SetJavaScriptEnabled")
    fun resolve(activity: Activity, page: String, timeoutMs: Long, done: (Result?, String?) -> Unit) {
        val main = Handler(Looper.getMainLooper())
        main.post {
            var finished = false
            val wv = WebView(activity)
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
            val ua = wv.settings.userAgentString
            CookieManager.getInstance().setAcceptCookie(true)
            CookieManager.getInstance().setAcceptThirdPartyCookies(wv, true)

            var tries = 0
            fun check() {
                if (finished) return
                wv.evaluateJavascript(JS) { raw ->
                    if (finished) return@evaluateJavascript
                    try {
                        // evaluateJavascript devuelve el texto entre comillas: hay que "desempacarlo".
                        val json = org.json.JSONObject(org.json.JSONTokener(raw).nextValue() as String)
                        val url = json.optString("url")
                        val err = json.optString("err")
                        when {
                            err == "deleted" -> finish(null, "El archivo de MediaFire fue borrado o el enlace ya no sirve.")
                            err == "blocked" -> finish(null, "MediaFire bloqueó este archivo.")
                            url.isNotEmpty() -> {
                                val cookie = CookieManager.getInstance().getCookie(url) ?: ""
                                finish(Result(url, cookie, ua, wv.url ?: page), null)
                            }
                            else -> {
                                tries++
                                // Puede estar pasando la revisión del navegador: esperamos un poco más.
                                main.postDelayed({ check() }, 1200)
                            }
                        }
                    } catch (e: Exception) {
                        tries++
                        main.postDelayed({ check() }, 1200)
                    }
                }
            }

            wv.webViewClient = object : WebViewClient() {
                override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
                    val u = request.url.toString()
                    // Si la página manda directo al archivo, ya lo tenemos.
                    if (Regex("^https?://download\\d*\\.mediafire\\.com/", RegexOption.IGNORE_CASE).containsMatchIn(u)) {
                        val cookie = CookieManager.getInstance().getCookie(u) ?: ""
                        finish(Result(u, cookie, ua, view.url ?: page), null)
                        return true
                    }
                    return false
                }

                override fun onPageFinished(view: WebView, url: String) {
                    main.postDelayed({ check() }, 500)
                }
            }
            wv.setDownloadListener { url, _, _, _, _ ->
                val cookie = CookieManager.getInstance().getCookie(url) ?: ""
                finish(Result(url, cookie, ua, wv.url ?: page), null)
            }
            main.postDelayed({ finish(null, "MediaFire tardó demasiado en responder.") }, timeoutMs)
            wv.loadUrl(page)
        }
    }
}
