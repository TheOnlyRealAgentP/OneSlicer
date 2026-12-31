package androidx.webkit

import android.webkit.WebView

/** newer abilities of Android's web view: none of them here */
object WebViewFeature { const val DOCUMENT_START_SCRIPT = ""; const val WEB_MESSAGE_LISTENER = ""; const val WEB_MESSAGE_ARRAY_BUFFER = ""; fun isFeatureSupported(f: String) = false }
object WebViewCompat {
    fun addDocumentStartJavaScript(v: WebView, js: String, where: Set<String>) {}
}
