package org.orcaport.mobile.ui

import bench.parts.overKeys
import android.annotation.SuppressLint
import android.net.Uri
import android.webkit.CookieManager
import android.webkit.URLUtil
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import org.orcaport.mobile.AppState
import org.orcaport.mobile.ModelDownload
import org.orcaport.mobile.ModelLinks
import org.orcaport.mobile.ModelPageScript

/**
 * The Models tab: the model sites themselves, where the user signs in and searches as in any browser. A file downloaded
 * there, or an "open in slicer" button, opens on the plate. The pages get no access to the app; the only thing
 * they can hand over is a download they announced (ModelPageScript).
 */
@SuppressLint("SetJavaScriptEnabled")
@Composable
fun ModelsScreen(app: AppState) {
    val ctx = androidx.compose.ui.platform.LocalContext.current
    val prefs = remember { ctx.getSharedPreferences("models", android.content.Context.MODE_PRIVATE) }
    var site by remember { mutableIntStateOf(prefs.getInt("site", 0).coerceIn(ModelLinks.SITES.indices)) }
    var view by remember { mutableStateOf<WebView?>(null) }
    var canBack by remember { mutableStateOf(false) }
    var loading by remember { mutableIntStateOf(100) }
    var hideAds by remember { mutableStateOf(prefs.getBoolean("hide_ads", true)) }
    var popup by remember { mutableStateOf<WebView?>(null) }   // a sign-in window the page opened
    LaunchedEffect(Unit) { app.loadAfterDownload() }
    fun browser(u: String) { runCatching { ctx.startActivity(android.content.Intent(android.content.Intent.ACTION_VIEW, Uri.parse(u))) } }

    // a print button of the page was tapped and its download began in its place (ModelPageScript.PRINT)
    var printTap by remember { mutableLongStateOf(-1L) }
    fun toPrint() = (printTap >= 0 && android.os.SystemClock.elapsedRealtime() - printTap < 60_000).also { printTap = -1 }
    var incoming by remember { mutableStateOf<ModelDownload.FromPage?>(null) }
    fun take(url: String, page: String?, agent: String?, disposition: String?, mime: String?) {
        android.util.Log.i("models", "download from ${page?.let { Uri.parse(it).host }}: ${url.substringBefore(':')} ${Uri.parse(url).host ?: ""} $mime")
        when (Uri.parse(url).scheme?.lowercase()) {
            "https" -> app.downloadModel(Uri.parse(url), page, agent, URLUtil.guessFileName(url, disposition, mime), toPrint())
            "blob", "data" -> {
                incoming?.drop(); incoming = ModelDownload.FromPage(java.io.File(ctx.cacheDir, "models")); app.progress = "Downloading…"
                view?.evaluateJavascript("window.__oneSlicerRead ? (window.__oneSlicerRead(${org.json.JSONObject.quote(url)}), 1) : 0") {
                    if (it != "1") { incoming = null; app.progress = null; app.toast = "This download can't be opened here. Use \"Open in browser\"." }
                }
            }
            else -> app.toast = "This download can't be opened here. Use \"Open in browser\"."
        }
    }

    BackHandler(canBack || popup != null) { val p = popup; if (p == null) view?.goBack() else if (p.canGoBack()) p.goBack() else { popup = null; p.destroy() } }
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().background(FrameColors.topbar).height(48.dp).horizontalScroll(rememberScrollState()).padding(horizontal = 8.dp),
            verticalAlignment = Alignment.CenterVertically) {
            @Composable
            fun Chip(label: String, on: Boolean = false, enabled: Boolean = true, click: () -> Unit) =
                Text(label, Modifier.padding(horizontal = 4.dp).clip(RoundedCornerShape(Skin.corner(18.dp))).background(if (on) FrameColors.tabSelected else FrameColors.tabbar)
                    .clickable(enabled = enabled, onClick = click).padding(horizontal = 16.dp, vertical = 9.dp),
                    color = if (enabled) FrameColors.text else FrameColors.textDim, fontSize = 14.sp, maxLines = 1)
            Chip("‹  " + tr("Back"), enabled = canBack) { view?.goBack() }
            ModelLinks.SITES.forEachIndexed { i, s ->
                Chip(s.name, on = i == site) { site = i; prefs.edit().putInt("site", i).apply(); view?.loadUrl(s.home) }
            }
            Chip(tr("Reload")) { view?.reload() }
            Chip("Hide ads", on = hideAds) { hideAds = !hideAds; prefs.edit().putBoolean("hide_ads", hideAds).apply(); app.modelsPage++ }
            // what happens with a downloaded model; asked with the first one
            if (app.afterDownload.isNotEmpty()) Chip(tr(when (app.afterDownload) { "print" -> "Downloads: get ready to print"; "edit" -> "Downloads: edit first"; else -> "Downloads: put on the plate" }), on = true) { app.afterDownload(when (app.afterDownload) { "print" -> "edit"; "edit" -> "plate"; else -> "print" }) }
            Chip(tr("Open in browser")) { view?.url?.let(::browser) }
        }
        if (loading < 100) LinearProgressIndicator({ loading / 100f }, Modifier.fillMaxWidth().height(3.dp), color = FrameColors.tabSelected)
        org.orcaport.mobile.examples.ExamplesBar(app)
        Box(Modifier.weight(1f).fillMaxWidth()) {
        AndroidView(modifier = Modifier.fillMaxSize(), onRelease = { it.stopLoading(); it.destroy(); view = null }, factory = { c ->
            WebView(c).apply {
                layoutParams = android.view.ViewGroup.LayoutParams(android.view.ViewGroup.LayoutParams.MATCH_PARENT, android.view.ViewGroup.LayoutParams.MATCH_PARENT)
                settings.javaScriptEnabled = true
                settings.domStorageEnabled = true
                if (org.orcaport.mobile.BuildConfig.DEBUG) WebView.setWebContentsDebuggingEnabled(true)   // for the tests
                settings.allowFileAccess = false
                settings.allowContentAccess = false
                settings.mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
                settings.builtInZoomControls = true; settings.displayZoomControls = false
                settings.useWideViewPort = true; settings.loadWithOverviewMode = true
                settings.setSupportMultipleWindows(true); settings.javaScriptCanOpenWindowsAutomatically = true
                webChromeClient = object : WebChromeClient() {
                    override fun onProgressChanged(v: WebView, p: Int) { loading = p }
                    /** a link that wants a window of its own, or a sign-in window that has to be able to answer the page */
                    override fun onCreateWindow(v: WebView, isDialog: Boolean, isUserGesture: Boolean, result: android.os.Message): Boolean {
                        val main = v
                        val w = WebView(v.context).apply {
                            settings.javaScriptEnabled = true; settings.domStorageEnabled = true
                            settings.allowFileAccess = false; settings.allowContentAccess = false; settings.mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
                            CookieManager.getInstance().setAcceptThirdPartyCookies(this, true)
                            webChromeClient = object : WebChromeClient() { override fun onCloseWindow(x: WebView) { popup = null; x.destroy() } }
                            webViewClient = object : WebViewClient() {
                                override fun shouldOverrideUrlLoading(x: WebView, req: WebResourceRequest): Boolean {
                                    // the sites' own pages and files go on in the tab, only foreign sign-in pages stay in the window
                                    if (req.url.scheme == "https" && !ModelLinks.trusted(req.url)) return false
                                    if (popup === x) return req.url.scheme != "https"
                                    if (!app.takeLink(req.url.toString(), main.url, main.settings.userAgentString) { main.loadUrl(it) }) main.loadUrl(req.url.toString())
                                    x.post { x.destroy() }; return true
                                }
                                override fun onPageStarted(x: WebView, url: String?, icon: android.graphics.Bitmap?) {
                                    if (url == null || !url.startsWith("https") || popup === x) return
                                    if (ModelLinks.trusted(Uri.parse(url))) { x.stopLoading(); main.loadUrl(url); x.post { x.destroy() } } else if (popup == null) popup = x
                                }
                                override fun onRenderProcessGone(x: WebView, d: android.webkit.RenderProcessGoneDetail): Boolean { popup = null; return true }
                            }
                            setDownloadListener { url, agent, disposition, mime, _ ->
                                if (popup === this) popup = null
                                take(url, main.url, agent, disposition, mime); post { destroy() }
                            }
                        }
                        (result.obj as WebView.WebViewTransport).webView = w; result.sendToTarget()
                        return true
                    }
                }
                webViewClient = object : WebViewClient() {
                    override fun shouldOverrideUrlLoading(v: WebView, req: WebResourceRequest): Boolean {
                        // a frame inside the page, an ad for example, cannot hand over anything by itself
                        if (!req.isForMainFrame && !req.hasGesture()) return req.url.scheme?.lowercase() !in listOf("https", "about", "data", "blob")
                        return app.takeLink(req.url.toString(), v.url, v.settings.userAgentString) { v.loadUrl(it) }
                    }
                    override fun doUpdateVisitedHistory(v: WebView, url: String?, isReload: Boolean) { canBack = v.canGoBack(); if (url == null) return
                        if (app.visited(url)) { if (v.canGoBack()) v.goBack() } else if (ModelLinks.trusted(Uri.parse(url))) lastPage = url }
                    /** Android ended the page's process (low memory): the page is loaded again instead of ending the app */
                    override fun onRenderProcessGone(v: WebView, d: android.webkit.RenderProcessGoneDetail): Boolean { app.modelsPage++; return true }
                }
                setDownloadListener { url, agent, disposition, mime, _ -> take(url, this.url, agent, disposition, mime) }
                // the pages reach the app only here, and only while a download they announced is running
                if (WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER) && WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_ARRAY_BUFFER))
                    WebViewCompat.addWebMessageListener(this, "oneSlicerFile", ORIGINS) { _, m, _, _, _ ->
                        if (m.type == androidx.webkit.WebMessageCompat.TYPE_STRING && m.data == "print") { printTap = android.os.SystemClock.elapsedRealtime(); return@addWebMessageListener }
                        val f = incoming ?: return@addWebMessageListener
                        try {
                            if (m.type == androidx.webkit.WebMessageCompat.TYPE_ARRAY_BUFFER) f.add(m.arrayBuffer)
                            else when (val t = m.data) {
                                "end" -> { incoming = null; app.progress = null; app.openFromPage(f.end(), view?.url, toPrint()) }
                                "failed", null -> throw java.io.IOException("The page couldn't hand over the file. Try \"Open in browser\".")
                                else -> f.begin(org.json.JSONObject(t))
                            }
                        } catch (e: Exception) { incoming = null; f.drop(); app.progress = null; app.toast = e.message ?: "The download failed" }
                    }
                if (WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) {
                    WebViewCompat.addDocumentStartJavaScript(this, ModelPageScript.DOWNLOADS, ORIGINS)
                    WebViewCompat.addDocumentStartJavaScript(this, ModelPageScript.PRINT, ORIGINS)
                    if (hideAds) WebViewCompat.addDocumentStartJavaScript(this, ModelPageScript.HIDE_ADS, ORIGINS)
                }
                CookieManager.getInstance().setAcceptThirdPartyCookies(this, true)   // signing in at some sites runs over a second address
                view = this
                loadUrl(lastPage ?: ModelLinks.SITES[site].home)
            }
        })
        // the shelf lies over the sites, which stay as they were
        if (!app.examples.folded) Box(Modifier.fillMaxSize().background(org.orcaport.mobile.ui.desk().panel).overKeys().verticalScroll(rememberScrollState())) { org.orcaport.mobile.examples.ExamplesContent(app) }
        popup?.let { p -> androidx.compose.runtime.key(p) {
            Column(Modifier.fillMaxSize().background(Color(0x99000000)).padding(horizontal = 24.dp, vertical = 12.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                Row(Modifier.widthIn(max = 640.dp).fillMaxWidth().background(FrameColors.topbar).height(48.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(p.url?.let { Uri.parse(it).host } ?: "", Modifier.weight(1f).padding(horizontal = 16.dp), color = Color.White, fontSize = 14.sp, maxLines = 1)
                    Text("✕", Modifier.clickable { popup = null; p.destroy() }.padding(horizontal = 18.dp, vertical = 12.dp), color = Color.White, fontSize = 16.sp)
                }
                AndroidView({ (p.parent as? android.view.ViewGroup)?.removeView(p); p }, Modifier.widthIn(max = 640.dp).fillMaxWidth().weight(1f))
            }
        } }
        }
    }
}

/** the addresses whose pages may hand over a file */
private val ORIGINS: Set<String> = ModelLinks.SITES.flatMap { s -> s.domains.flatMap { listOf("https://$it", "https://*.$it") } }.toSet()

/** where the user was, for coming back to the tab */
private var lastPage: String? = null
