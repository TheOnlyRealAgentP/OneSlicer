package org.orcaport.mobile.printers

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.engine.Engine
import org.orcaport.mobile.engine.jobj
import org.orcaport.mobile.ui.tr

/**
 * The person's own Spoolman, and "My spools" in step with it. How it is asked is Rust (src/printers/src/spoolman.rs), what its
 * answers mean for the spools too (lookkit/src/spoolman.rs, asked with [shelf]). Here is only the order of things: what
 * Spoolman was told is first written down in "My spools" and then confirmed, one after the other, or it could count twice.
 */
class Spoolman(private val engine: Engine, private val scope: CoroutineScope, private val shelf: suspend (JSONObject) -> JSONObject) {
    /** `{address, printer, version}` */
    var place by mutableStateOf(JSONObject()); private set
    val on get() = !place.isNull("address") || !place.isNull("printer")
    var busy by mutableStateOf(false); private set
    var error by mutableStateOf<JSONObject?>(null); private set
    /** when its list was read last, in milliseconds */
    var read by mutableStateOf(0L); private set
    /** its page is open */
    var shown by mutableStateOf(false)
    /** the address was set or taken away */
    var onPlace: () -> Unit = {}

    private val events = Channel<JSONObject>(Channel.UNLIMITED)
    private var fresh = true
    private var soon: Job? = null

    private suspend fun run(cmd: String, args: JSONObject = JSONObject()): JSONObject {
        val r = try { engine.pure(cmd, args) } catch (e: Exception) { jobj("failed" to jobj("text" to (e.message ?: e.toString()))) }
        return r as? JSONObject ?: JSONObject()
    }

    /** Once, when the program has started and "My spools" can be asked. */
    fun begin() = scope.launch {
        place = run("printers.spoolman").takeIf { !it.has("failed") } ?: JSONObject()
        launch { for (e in events) take(e) }
        onPlace()
        sync()
    }

    /** Tries it; only kept when a Spoolman answers there. */
    fun set(address: String? = null, printer: String? = null) = scope.launch {
        if (busy) return@launch
        busy = true; error = null
        val r = run("printers.spoolman_set", if (address != null) jobj("address" to address) else jobj("printer" to printer))
        r.optJSONObject("failed")?.let { busy = false; error = it }
    }

    /** The spools stay here, and nothing is changed there. */
    fun forget() = scope.launch { run("printers.spoolman_set"); place = JSONObject(); error = null; read = 0; onPlace() }

    private suspend fun owed() = shelf(jobj("do" to "spoolman_owed")).optJSONArray("list") ?: JSONArray()

    /** Tells it what is owed and reads its list. */
    fun sync() = scope.launch {
        if (!on || busy) return@launch
        busy = true; error = null; soon?.cancel()
        val r = run("printers.spoolman_sync", jobj("owed" to owed(), "fresh" to fresh))
        val failed = r.optJSONObject("failed")
        if (failed == null) { fresh = false; return@launch }
        busy = false
        // a round from before is still under way
        if (failed.optString("kind") != "busy") error = failed
        later(20_000)
    }

    /** Something in "My spools" has changed. */
    fun changed() { if (on && !busy) later(3_000) }

    private fun later(pause: Long) { soon?.cancel(); soon = scope.launch { delay(pause); soon = null; if (on && !busy && owed().length() > 0) sync() } }

    private suspend fun take(e: JSONObject) {
        val spool = e.optString("spool"); val grams = e.optDouble("grams", 0.0)
        when (e.optString("state")) {
            "set" -> { place = e; busy = false; onPlace(); sync() }
            "told" -> { shelf(jobj("do" to "spoolman_told", "spool" to spool, "grams" to grams)); run("printers.spoolman_heard", jobj("spool" to spool, "grams" to grams)) }
            "gone" -> shelf(jobj("do" to "spoolman_gone", "spool" to spool))
            "refused" -> error = e.optJSONObject("error")
            "done" -> {
                val r = shelf(jobj("do" to "spoolman", "spools" to e.optJSONArray("spools"), "their_currency" to e.optString("currency")))
                r.optString("error").ifEmpty { null }?.let { error = jobj("text" to it) }
                read = System.currentTimeMillis(); busy = false
                // more was taken while it was asked
                if (error == null) later(1_000)
            }
            "error" -> { error = e.optJSONObject("error"); busy = false; later(300_000) }
        }
    }

    /** True if the event was one of ours. */
    fun onEvent(kind: String, data: JSONObject): Boolean {
        if (kind != "spoolman") return false
        // the others belong to web pages, which hear of them through the print station
        if (data.optString("who").isEmpty()) events.trySend(data)
        return true
    }

    /** "Spoolman 0.27.1 at http://192.168.1.10:7912", "Spoolman 0.27.1 through Voron" */
    fun where(p: Printers): String {
        val name = ("Spoolman " + place.optString("version")).trim()
        val printer = place.optString("printer")
        return if (place.isNull("printer")) tr("%1 at %2").replace("%1", name).replace("%2", place.optString("address"))
            else tr("%1 through %2").replace("%1", name).replace("%2", p.known.find { it.optString("id") == printer }?.let { title(p, it) } ?: printer)
    }
}
