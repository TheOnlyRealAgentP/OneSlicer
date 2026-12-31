package org.orcaport.mobile.ui

import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.toArgb
import android.annotation.SuppressLint
import android.net.Uri
import android.webkit.JavascriptInterface
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.viewinterop.AndroidView
import java.io.ByteArrayInputStream
import java.io.File

/** Runs JavaScript in a page created by [OrcaWebPage]. */
class WebPageHandle { var view: WebView? = null; fun run(js: String) { view?.post { view?.evaluateJavascript(js, null) } } }

/**
 * One of Orca's HTML pages (resources/web) with the desktop's host contract: window.wx.postMessage() reaches
 * [onMessage], the user agent carries "BBL-Slicer" (the pages only talk to a slicer that does), and [startScript]
 * runs before the page's own scripts (wxWebView::AddUserScript on the desktop).
 */
@SuppressLint("SetJavaScriptEnabled", "JavascriptInterface")
@Composable
fun OrcaWebPage(url: String, startScript: String, modifier: Modifier, handle: WebPageHandle, remote: Boolean = false,
                keepOrigin: Boolean = false, html: String? = null, onMessage: (String) -> Unit) {
    val bridge = remember { object { @JavascriptInterface fun postMessage(s: String) = onMessage(s) } }
    // WebView::RecreateAll's user agent: Orca's pages take their dark style from "(dark)" (globalapi.js ExecuteDarkMode)
    val dark = org.orcaport.mobile.ui.darkNow()
    fun agent(stock: String) = stock + " BBL-Slicer/v01.09.00 (" + (if (dark) "dark" else "light") + ") BBL-Language/" +
        Tr.language + " OrcaSlicer"
    AndroidView(modifier = modifier.clipToBounds(), update = { v ->
        // the system theme changed: the new agent, and a reload so navigator.userAgent has it
        val stock = v.tag as? String ?: return@AndroidView
        if (v.settings.userAgentString != agent(stock)) { v.settings.userAgentString = agent(stock); v.reload() }
    }, factory = { ctx ->
        WebView.setWebContentsDebuggingEnabled(org.orcaport.mobile.BuildConfig.DEBUG)
        WebView(ctx).apply {
            // WRAP_CONTENT (AndroidView's default) makes Chromium lay pages out with a zero-height viewport
            layoutParams = android.view.ViewGroup.LayoutParams(android.view.ViewGroup.LayoutParams.MATCH_PARENT, android.view.ViewGroup.LayoutParams.MATCH_PARENT)
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            settings.allowFileAccess = true
            @Suppress("DEPRECATION") settings.allowFileAccessFromFileURLs = html == null   // a plugin's page cannot read the app's files
            @Suppress("DEPRECATION") settings.allowUniversalAccessFromFileURLs = html == null
            tag = settings.userAgentString
            settings.userAgentString = agent(settings.userAgentString)
            addJavascriptInterface(bridge, "OrcaHost")
            webChromeClient = object : android.webkit.WebChromeClient() {
                override fun onConsoleMessage(m: android.webkit.ConsoleMessage): Boolean {
                    android.util.Log.i("orca-web", "${m.message()} (${m.sourceId()}:${m.lineNumber()})"); return true
                }
            }
            val bridgeJs = "window.wx={postMessage:function(s){OrcaHost.postMessage(typeof s==='string'?s:JSON.stringify(s));}};"
            val inject = "<script>" + bridgeJs + startScript.replace("</", "<\\/") + "</script>" + schemeScript()
            // a web page of a service (the OrcaCloud login): the bridge goes in before the page's scripts on every load
            val documentStart = remote && androidx.webkit.WebViewFeature.isFeatureSupported(androidx.webkit.WebViewFeature.DOCUMENT_START_SCRIPT)
            if (documentStart) androidx.webkit.WebViewCompat.addDocumentStartJavaScript(this, bridgeJs + startScript, setOf("*"))
            webViewClient = object : WebViewClient() {
                // the top-level HTML gets the bridge and the start script in front of its own scripts
                override fun shouldInterceptRequest(view: WebView, req: WebResourceRequest): WebResourceResponse? {
                    val u = req.url
                    val f = File(u.path ?: return null)
                    // the style sheets and drawings of these pages in the colors of the scheme
                    if (u.scheme == "file" && Skin.on && !req.isForMainFrame && f.extension in setOf("css", "svg") && f.exists()) return WebResourceResponse(if (f.extension == "css") "text/css" else "image/svg+xml", "utf-8", ByteArrayInputStream(inScheme(f.readText()).toByteArray()))
                    if (!req.isForMainFrame || u.scheme != "file") return null
                    if (!f.exists() || !f.name.endsWith(".html")) return null
                    var html = if (Skin.on) inScheme(f.readText(), page = true) else f.readText()
                    val i = html.indexOf("<head>", ignoreCase = true)
                    html = if (i >= 0) html.substring(0, i + 6) + inject + html.substring(i + 6) else inject + html
                    return WebResourceResponse("text/html", "utf-8", ByteArrayInputStream(html.toByteArray()))
                }
                override fun onPageStarted(view: WebView, u: String?, favicon: android.graphics.Bitmap?) {
                    if (remote && !documentStart) view.evaluateJavascript(bridgeJs + startScript, null)
                }
                override fun shouldOverrideUrlLoading(view: WebView, req: WebResourceRequest): Boolean {
                    // the OrcaCloud pane (WebViewPanel::OnCloudWebViewEvent): its own site stays, other sites open in the browser
                    if (remote && keepOrigin) {
                        val here = view.url?.let { Uri.parse(it) }
                        val sameSite = here != null && here.scheme == req.url.scheme && here.host == req.url.host && here.port == req.url.port
                        if (sameSite || req.url.scheme !in setOf("http", "https") || !req.isForMainFrame) return false
                        runCatching { ctx.startActivity(android.content.Intent(android.content.Intent.ACTION_VIEW, req.url)) }
                        return true
                    }
                    if (remote) return false   // the service's own pages (sign in, providers) stay in the dialog
                    val s = req.url.scheme
                    if (s == "http" || s == "https") {   // external links open in the browser
                        runCatching { ctx.startActivity(android.content.Intent(android.content.Intent.ACTION_VIEW, req.url)) }
                        return true
                    }
                    return false
                }
            }
            handle.view = this
            // a plugin's page (wxWebView::SetPage): its HTML against the resources base URL, the scripts in front
            if (html != null) loadDataWithBaseURL(url, inject + html, "text/html", "utf-8", null)
            else loadUrl(url)
        }
    })
}

private val WEB_TEAL = Regex("#(009688|00967d|26a69a)\\b|rgb\\(0, ?150, ?136\\)", RegexOption.IGNORE_CASE)
private val WEB_RULE = Regex("\\{[^{}]*\\}")
private val WEB_ON = Regex("(?<![-\\w])color\\s*:\\s*(#fff(?:fff)?|white|#fefefe|#efeff0)\\b", RegexOption.IGNORE_CASE)

/** Orca's own pages: their teal becomes the main color of the scheme, what stands on it stays readable, dark grays become the scheme's. */
private fun inScheme(text: String, page: Boolean = false): String {
    val p = Skin.colors ?: return text
    fun hex(c: androidx.compose.ui.graphics.Color) = "#%06x".format(c.toArgb() and 0xFFFFFF)
    // in a page only its style blocks have rules; the braces of its scripts are something else
    fun rules(css: String) = WEB_RULE.replace(css) { m ->
        val fills = Regex("background[^;}]*", RegexOption.IGNORE_CASE).findAll(m.value).any { WEB_TEAL.containsMatchIn(it.value) }
        if (!fills) m.value else if (WEB_ON.containsMatchIn(m.value)) WEB_ON.replace(m.value, "color:${hex(p.onMain)}") else m.value.dropLast(1).trimEnd().trimEnd(';') + ";color:${hex(p.onMain)}}"
    }
    var s = WEB_TEAL.replace(if (page) Regex("<style[^>]*>.*?</style>", setOf(RegexOption.IGNORE_CASE, RegexOption.DOT_MATCHES_ALL)).replace(text) { rules(it.value) } else rules(text), hex(p.main))
    val map = mutableMapOf("#00675b" to p.mainPress, "#008172" to p.mainPress, "#00897b" to p.mainPress, "#bfe1de" to p.mainSoft, "#e5f0ee" to p.mainSoft, "#223c3c" to p.mainSoft)
    if (Skin.dark == true) map += mapOf("#2d2d31" to p.panel, "#242428" to p.panel, "#161817" to p.ground, "#2d2d30" to p.panel, "#36363b" to p.raised, "#36363c" to p.raised, "#4d4d54" to p.edge, "#4c4c55" to p.edge, "#efeff0" to p.ink, "#b2b3b5" to p.ink2)
    for ((from, to) in map) s = s.replace(from, hex(to), ignoreCase = true)
    return s
}

/** What style sheets cannot say: white letters on the main color become readable ones, Orca's teal pictures lose their color. */
private fun schemeScript(): String {
    val p = Skin.colors ?: return ""
    val m = p.main.toArgb(); val on = "#%06x".format(p.onMain.toArgb() and 0xFFFFFF)
    return "<style>img[src*=\"img/i\"]{filter:grayscale(1) brightness(1.7)}</style><script>(function(){var M='rgb(${m shr 16 and 255}, ${m shr 8 and 255}, ${m and 255})';" +
        "function f(){document.querySelectorAll('button,div,span,a,label').forEach(function(e){var c=getComputedStyle(e);if(c.backgroundColor===M&&/^rgb\\(2[3-5]\\d, 2[3-5]\\d, 2[3-5]\\d\\)$/.test(c.color))e.style.color='$on'})}" +
        "addEventListener('load',function(){f();setTimeout(f,400)});document.addEventListener('click',function(){setTimeout(f,60)},true)})()</script>"
}

fun fileUrl(f: File): String = Uri.fromFile(f).toString()
