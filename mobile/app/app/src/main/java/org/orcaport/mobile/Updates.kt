package org.orcaport.mobile

import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import bench.platform.Lookkit
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import org.orcaport.mobile.engine.jobj
import org.orcaport.mobile.ui.tr

/**
 * Looks for a newer OneSlicer when the program starts, and when it is asked to. Where it looks and what counts is Rust
 * (lookkit/src/updates.rs): OneSlicer's own releases on GitHub, nobody else's. Nothing about the person or the device is sent,
 * and nothing is downloaded or installed here: the person gets the file through the browser.
 * A copy from Google Play is kept up to date by Google Play and never looks by itself.
 */
class Updates(private val app: AppState) {
    private val prefs = app.appContext?.getSharedPreferences("updates", Context.MODE_PRIVATE)
    /** look at every start */
    var on by mutableStateOf(prefs?.getBoolean("on", true) ?: false); private set
    /** the newer version there is: `{version, page, file: {name, from, mb}, points}` */
    var found by mutableStateOf<JSONObject?>(null); private set
    /** "apk"; the desktop program says what it is itself */
    var kind = "apk"
    /** how an address is read; the tests answer themselves */
    var read: (address: String, host: String) -> String = ::get
    /** it is asking right now */
    var busy = false; private set
    /** the person waits for the answer, also when the question was already on its way */
    private var byHand = false

    val fromPlay: Boolean by lazy {
        val c = app.appContext
        c != null && runCatching {
            if (android.os.Build.VERSION.SDK_INT >= 30) c.packageManager.getInstallSourceInfo(c.packageName).installingPackageName
            else @Suppress("DEPRECATION") c.packageManager.getInstallerPackageName(c.packageName)
        }.getOrNull() == "com.android.vending"
    }

    fun look(atStart: Boolean) { on = atStart; prefs?.edit()?.putBoolean("on", atStart)?.apply() }
    fun later() { found = null }
    fun skip() { found?.let { prefs?.edit()?.putString("skip", it.optString("version"))?.apply() }; found = null }
    fun download() { found?.optJSONObject("file")?.let { open(it.optString("from")) }; found = null }
    fun page() { found?.let { open(it.optString("page")) } }

    fun check(byHand: Boolean) = app.scope.launch {
        if (fromPlay) { if (byHand) store(); return@launch }
        if (!byHand && (busy || !on)) return@launch
        this@Updates.byHand = byHand
        if (busy) return@launch
        busy = true
        try { ask() } finally { busy = false }
    }

    private suspend fun ask() {
        try {
            val q = jobj("version" to BuildConfig.VERSION_NAME, "kind" to kind, "cpu" to System.getProperty("os.arch"), "by_hand" to byHand,
                "now" to System.currentTimeMillis(), "last" to (prefs?.getLong("asked", 0L) ?: 0L), "skip" to prefs?.getString("skip", ""))
            fun ask(what: String) = JSONObject(Lookkit.ask("update", q.put("do", what).toString()))
            val where = ask("where")
            if (where.isNull("ask")) { if (byHand) app.toast = tr("There is no update check for this device."); return }
            // a start without a network doesn't count as asked
            fun asked() = prefs?.edit()?.putLong("asked", System.currentTimeMillis())?.apply()
            q.put("answer", withContext(Dispatchers.IO) { try { read(where.getString("ask"), where.getString("host")) } catch (e: Told) { asked(); throw e } })
            asked()
            q.put("by_hand", byHand)
            val a = ask("read")
            found = a.optJSONObject("found")
            if (byHand && found == null) app.toast = a.optString("error").ifEmpty { tr("%s is the newest version.").replace("%s", "${bench.APP_NAME} ${BuildConfig.VERSION_NAME}") }
        } catch (e: Exception) {
            // without a network a start says nothing
            if (byHand) app.toast = (e as? Told)?.message ?: tr("No connection to GitHub. Try again later.")
        }
    }

    private class Told(text: String) : IOException(text)

    /** One page of text from that host, over https, and from no other, also when it points somewhere else. */
    private fun get(address: String, host: String): String {
        var url = URL(address)
        repeat(4) {
            if (url.protocol != "https" || url.host != host) throw IOException("another address")
            val c = url.openConnection() as HttpURLConnection
            try {
                c.instanceFollowRedirects = false; c.connectTimeout = 5000; c.readTimeout = 10000
                c.setRequestProperty("User-Agent", bench.APP_NAME); c.setRequestProperty("Accept", "application/vnd.github+json")
                when (val code = c.responseCode) {
                    200 -> return c.inputStream.use { i ->
                        val out = java.io.ByteArrayOutputStream(); val b = ByteArray(1 shl 14)
                        while (true) { val n = i.read(b); if (n < 0) break; out.write(b, 0, n); if (out.size() > 4_000_000) throw IOException("too long") }
                        out.toString("UTF-8")
                    }
                    301, 302, 307, 308 -> url = URL(url, c.getHeaderField("Location") ?: throw IOException("nowhere"))
                    403, 429 -> throw Told(tr("GitHub was asked too often from this network. Try again in an hour."))
                    else -> throw Told(tr("GitHub gave no answer (%s). Try again later.").replace("%s", "$code"))
                }
            } finally { c.disconnect() }
        }
        throw IOException("in circles")
    }

    private fun open(address: String): Boolean = runCatching { app.appContext!!.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(address)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }.isSuccess
    private fun store() { val id = app.appContext?.packageName; if (!open("market://details?id=$id")) open("https://play.google.com/store/apps/details?id=$id") }
}
