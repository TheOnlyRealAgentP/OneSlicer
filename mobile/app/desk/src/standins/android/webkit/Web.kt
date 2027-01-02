package android.webkit

import android.content.Context
import android.net.Uri
import android.view.ViewGroup
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import desk.Kit
import org.json.JSONObject
import java.io.File
import java.io.InputStream

annotation class JavascriptInterface
fun interface ValueCallback<T> { fun onReceiveValue(v: T?) }
fun interface DownloadListener { fun onDownloadStart(url: String, agent: String?, disposition: String?, mime: String?, length: Long) }
class WebResourceRequest(val url: Uri, val isForMainFrame: Boolean)
class WebResourceResponse(val mimeType: String?, val encoding: String?, val data: InputStream?) {
    constructor(mime: String?, encoding: String?, status: Int, reason: String, headers: Map<String, String>?, data: InputStream?) : this(mime, encoding, data)
}
class RenderProcessGoneDetail
class ConsoleMessage { fun message() = ""; fun sourceId() = ""; fun lineNumber() = 0 }

open class WebViewClient {
    open fun shouldInterceptRequest(view: WebView, req: WebResourceRequest): WebResourceResponse? = null
    open fun shouldOverrideUrlLoading(view: WebView, req: WebResourceRequest): Boolean = false
    open fun onPageStarted(view: WebView, u: String?, favicon: android.graphics.Bitmap?) {}
    open fun onPageFinished(view: WebView, u: String?) {}
    open fun doUpdateVisitedHistory(v: WebView, url: String?, isReload: Boolean) {}
    open fun onRenderProcessGone(v: WebView, d: RenderProcessGoneDetail): Boolean = false
}
open class WebChromeClient {
    open fun onConsoleMessage(m: ConsoleMessage): Boolean = false
    open fun onProgressChanged(v: WebView, p: Int) {}
    open fun onCreateWindow(v: WebView, isDialog: Boolean, isUserGesture: Boolean, result: android.os.Message): Boolean = false
    open fun onCloseWindow(x: WebView) {}
    open fun getDefaultVideoPoster(): android.graphics.Bitmap? = null
    open fun onShowFileChooser(view: WebView, callback: ValueCallback<Array<Uri>>, params: FileChooserParams): Boolean = false
    class FileChooserParams { val mode = 0; fun createIntent() = android.content.Intent()
        companion object { const val MODE_OPEN_MULTIPLE = 1; fun parseResult(code: Int, data: android.content.Intent?): Array<Uri>? = data?.data?.let { arrayOf(it) } } }
}
class WebSettings {
    var javaScriptEnabled = false; var domStorageEnabled = false; var allowFileAccess = false; var allowContentAccess = false
    var allowFileAccessFromFileURLs = false; var allowUniversalAccessFromFileURLs = false; var userAgentString = "Mozilla/5.0 (X11; Linux x86_64)"
    var mixedContentMode = 0; var builtInZoomControls = false; var displayZoomControls = false; var useWideViewPort = false; var loadWithOverviewMode = false
    var javaScriptCanOpenWindowsAutomatically = false; var mediaPlaybackRequiresUserGesture = true
    fun setSupportMultipleWindows(on: Boolean) {}
    companion object { const val MIXED_CONTENT_NEVER_ALLOW = 1 }
}

/** The browser has its own cookies; the program never sees them. */
class CookieManager { fun getCookie(url: String): String? = null; fun setAcceptThirdPartyCookies(v: WebView, on: Boolean) {}; fun removeAllCookies(then: ValueCallback<Boolean>?) {}
    companion object { private val one = CookieManager(); fun getInstance() = one } }
class WebStorage { fun deleteAllData() {}; companion object { private val one = WebStorage(); fun getInstance() = one } }
class MimeTypeMap { fun getMimeTypeFromExtension(e: String): String? = java.net.URLConnection.guessContentTypeFromName("x.$e"); companion object { private val one = MimeTypeMap(); fun getSingleton() = one } }

object URLUtil {
    fun guessFileName(url: String, disposition: String?, mime: String?): String {
        val d = disposition.orEmpty()
        val named = Regex("""filename\*\s*=\s*[\w-]+'[^']*'([^;]+)""", RegexOption.IGNORE_CASE).find(d)?.groupValues?.get(1)?.let(Uri::decode)
            ?: Regex("""filename\s*=\s*"((?:\\.|[^"\\])*)"""", RegexOption.IGNORE_CASE).find(d)?.groupValues?.get(1)?.replace(Regex("""\\(.)"""), "$1")
            ?: Regex("""filename\s*=\s*([^;"]+)""", RegexOption.IGNORE_CASE).find(d)?.groupValues?.get(1)?.trim()
        return (named ?: Uri.parse(url).lastPathSegment ?: "").substringAfterLast('/').ifEmpty { "downloadfile" }
    }
}

/**
 * A web page. There is no browser inside the program: a page of the web opens in the user's own one, and the program's own
 * pages (plugins, their dialogs) are lent to it by a small server only this computer reaches (deskkit/src/pages.rs). Here
 * stands what is open there, with a button to open it.
 */
class WebView(c: Context) : ViewGroup(c) {
    class WebViewTransport { var webView: WebView? = null }
    val settings = WebSettings()
    var webViewClient = WebViewClient(); var webChromeClient: WebChromeClient? = null
    var url: String? by mutableStateOf(null); private set
    private var said by mutableStateOf<String?>(null)
    private var opened by mutableStateOf(false)
    private var page = 0L; private var pageUrl: String? = null; private var text: String? = null
    private var bridge: ((String) -> Unit)? = null
    private val answers = mutableMapOf<Long, ValueCallback<String>>()

    fun addJavascriptInterface(o: Any, name: String) {
        val m = o.javaClass.getMethod("postMessage", String::class.java).apply { isAccessible = true }
        bridge = { m.invoke(o, it) }
    }
    fun setDownloadListener(l: DownloadListener?) {}
    fun setBackgroundColor(c: Int) {}
    fun canGoBack() = false
    fun goBack() {}
    fun stopLoading() {}
    fun reload() { opened = false }
    fun loadUrl(u: String) = load(u, null)
    fun loadDataWithBaseURL(base: String?, html: String, mime: String, encoding: String, history: String?) = load(base.orEmpty(), html)

    private fun load(u: String, html: String?) { close(); url = u; text = html; opened = false; webChromeClient?.onProgressChanged(this, 100) }

    /** the page's address for the browser */
    private fun address(): String? {
        val u = url ?: return null
        val at = Uri.parse(u)
        if (at.scheme == "http" || at.scheme == "https") return u
        pageUrl?.let { return it }
        val root = File(context.filesDir, "resources").canonicalFile
        val f = at.path?.let { File(it).canonicalFile }
        val query = at.encodedQuery?.let { "?$it" } ?: ""
        val a = Kit.ask("page_open", "root" to root.path, "file" to (f?.let { it.path + (if (it.isDirectory) "/" else "") } ?: "${root.path}/") + query, "html" to text, "agent" to settings.userAgentString)
        said = a.optString("error").ifEmpty { null }
        page = a.optLong("id"); if (page > 0) synchronized(open) { open[page] = this }
        listen(); pageUrl = a.optString("url").ifEmpty { null }
        return pageUrl
    }
    fun openInBrowser() { address()?.let { opened = true; context.startActivity(android.content.Intent(android.content.Intent.ACTION_VIEW, Uri.parse(it))) } }

    private var calls = 0L
    fun evaluateJavascript(js: String, then: ValueCallback<String>?) {
        if (page == 0L) return
        val n = if (then == null) 0L else ++calls
        if (then != null) answers[n] = then
        Kit.ask("page_run", "id" to page, "js" to js, "call" to n)
    }
    private fun close() { if (page > 0) { synchronized(open) { open.remove(page) }; Kit.ask("page_close", "id" to page) }; page = 0; pageUrl = null; answers.clear() }
    fun destroy() = close()
    override fun gone() = close()

    private fun said(m: JSONObject) {
        when {
            m.has("message") -> bridge?.invoke(m.getString("message"))
            m.has("result") -> answers.remove(m.getLong("result"))?.onReceiveValue(m.optString("value"))
            m.has("want") -> {
                val r = webViewClient.shouldInterceptRequest(this, WebResourceRequest(Uri.fromFile(File(m.getString("path"))), true))
                Kit.ask("page_give", "want" to m.getLong("want"), "html" to r?.data?.use { it.readBytes().decodeToString() })
            }
        }
    }

    @Composable
    override fun Draw(modifier: Modifier) {
        val c = org.orcaport.mobile.ui.desk()
        Column(modifier.background(c.panel).padding(24.dp), Arrangement.Center, Alignment.CenterHorizontally) {
            Text(if (opened) "This page is open in your browser." else "This page opens in your browser.", color = c.text, fontSize = 16.sp, textAlign = TextAlign.Center)
            Uri.parse(url.orEmpty()).takeIf { it.scheme == "http" || it.scheme == "https" }?.host?.let { Text(it, Modifier.padding(top = 4.dp), color = c.textDim, fontSize = 13.sp) }
            Spacer(Modifier.height(16.dp))
            Text(if (opened) "Open it again" else "Open in browser", Modifier.clip(RoundedCornerShape(8.dp)).background(org.orcaport.mobile.ui.OrcaColors.accent).clickable { openInBrowser() }
                .padding(horizontal = 20.dp, vertical = 10.dp), color = org.orcaport.mobile.ui.OrcaColors.onAccent, fontSize = 14.sp)
            said?.let { Text(it, Modifier.padding(top = 12.dp), color = org.orcaport.mobile.ui.OrcaColors.error, fontSize = 13.sp) }
        }
    }

    companion object {
        fun setWebContentsDebuggingEnabled(on: Boolean) {}
        /** there is no browser inside this program */
        fun getCurrentWebViewPackage(): Any? = null
        private val open = mutableMapOf<Long, WebView>()
        private var ear: Thread? = null
        private fun listen() { if (ear == null) ear = Kit.aside("pages") { while (true) {
            val m = Kit.ask("page_next"); if (m.has("error") || m.has("none")) return@aside
            val v = synchronized(open) { open[m.optLong("id")] } ?: continue
            javax.swing.SwingUtilities.invokeLater { runCatching { v.said(m) }.onFailure { System.err.println("page: $it") } }
        } } }
    }
}
