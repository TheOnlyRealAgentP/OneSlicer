package org.orcaport.mobile

import android.content.ContentProvider
import android.content.ContentValues
import android.net.LocalServerSocket
import android.net.LocalSocket
import android.net.Uri
import kotlinx.coroutines.runBlocking
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.engine.EngineException
import org.orcaport.mobile.engine.Native
import kotlin.concurrent.thread

/**
 * Debug builds only: lets a test script on the computer give the engine commands, read its events and answer its
 * questions, over `adb forward tcp:N localabstract:slicer-test`. One JSON object per line in both directions. It is a
 * provider because those start with the app, without a change to the app itself.
 */
class TestBridge : ContentProvider() {
    private val events = ArrayDeque<Pair<Long, JSONObject>>()
    private var count = 0L

    override fun onCreate(): Boolean {
        val app = context?.applicationContext as? OrcaApp ?: return true
        org.orcaport.mobile.engine.Host.tap = { kind, data ->
            synchronized(events) {
                events.addLast(++count to JSONObject().put("kind", kind).put("data", if (data.length < 20000) data else runCatching { JSONObject(data).also { o -> for (k in o.keys().asSequence().toList()) (o.opt(k) as? String)?.let { if (it.length > 2000) o.put(k, it.take(2000)) } }.toString().let { if (it.length < 200000) it else "{}" } }.getOrDefault("{}")))
                while (events.size > 5000) events.removeFirst()
            }
        }
        thread(name = "test-bridge", isDaemon = true) {
            val server = LocalServerSocket("slicer-test")
            while (true) { val s = server.accept(); thread(isDaemon = true) { runCatching { serve(app, s) } } }
        }
        return true
    }

    private fun serve(app: OrcaApp, s: LocalSocket) {
        val out = s.outputStream.bufferedWriter()
        for (line in s.inputStream.bufferedReader().lineSequence()) {
            val q = JSONObject(line)
            val a = JSONObject().put("id", q.opt("id"))
            try { a.put("ok", answer(app, q) ?: JSONObject.NULL) } catch (e: Throwable) { a.put("error", (e as? EngineException)?.message ?: e.toString()) }
            out.write(a.toString()); out.write("\n"); out.flush()
        }
    }

    private fun answer(app: OrcaApp, q: JSONObject): Any? {
        val state = app.state
        val args = q.optJSONObject("args") ?: JSONObject()
        return when (q.optString("op")) {
            "ready" -> JSONObject().put("ready", state.ready).put("error", state.startupError ?: "").put("startup", state.startup).put("pid", android.os.Process.myPid())
            // like the app does it: on the engine's thread
            "call" -> runBlocking { state.engine.call(q.getString("cmd"), args) }
            // on this thread, without waiting for the engine
            "direct" -> unwrap(Native.call(q.getString("cmd"), args.toString()))
            "pure" -> unwrap(Native.pure(q.getString("cmd"), args.toString()))
            "events" -> synchronized(events) {
                val since = q.optLong("since")
                JSONObject().put("last", count).put("events", JSONArray().apply { events.filter { it.first > since }.forEach { put(it.second.put("n", it.first)) } })
            }
            "asks" -> JSONArray().apply { state.engine.host.asks.value.forEach { put(it.request) } }
            "answer" -> { state.engine.host.asks.value.firstOrNull()?.reply(args) != null }
            "memory" -> android.os.Debug.MemoryInfo().let { android.os.Debug.getMemoryInfo(it); JSONObject().put("pss_kb", it.totalPss) }
            "plugins" -> runBlocking(kotlinx.coroutines.Dispatchers.Main) { state.plugins.open = args.optBoolean("open", true); true }
            "tab" -> { runBlocking(kotlinx.coroutines.Dispatchers.Main) { state.tab = MainTab.valueOf(args.getString("tab")) }; true }
            else -> error("unknown op")
        }
    }

    private fun unwrap(r: String): Any? {
        val j = JSONObject(r)
        if (j.has("error")) throw EngineException(j.getString("error"))
        return j.opt("ok")
    }

    override fun query(u: Uri, p: Array<String>?, s: String?, a: Array<String>?, o: String?) = null
    override fun getType(u: Uri) = null
    override fun insert(u: Uri, v: ContentValues?) = null
    override fun delete(u: Uri, s: String?, a: Array<String>?) = 0
    override fun update(u: Uri, v: ContentValues?, s: String?, a: Array<String>?) = 0
}
