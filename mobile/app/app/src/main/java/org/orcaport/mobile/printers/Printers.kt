package org.orcaport.mobile.printers

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.engine.Engine
import org.orcaport.mobile.engine.jobj
import org.orcaport.mobile.ui.tr

/** Keeps the printers of the owner between two starts, their codes and keys encrypted. */
interface PrinterVault {
    fun load(): List<JSONObject>
    fun save(printers: List<JSONObject>)
}

/** Lets the answers to a search through the Wi-Fi's power saving. */
interface SearchLock {
    fun hold()
    fun release()
}

/** Keeps the app alive and online while a file is on its way, also with another app in front. */
interface SendGuard {
    fun begin(title: String, name: String)
    fun progress(percent: Int)
    fun end()
}

/** A plate on its way to a printer: first the choices, then the progress. */
class Sending(val printer: String, val info: JSONObject) {
    val filaments: List<JSONObject> = info.optJSONArray("filaments").objects()
    /** for each filament of the project the id of its slot */
    val slots = mutableStateListOf<String?>().apply { filaments.forEach { _ -> add(null) } }
    var level by mutableStateOf(true)
    var timelapse by mutableStateOf(false)
    /** "" while choosing, then the states of `printer_send` */
    var state by mutableStateOf("")
    var percent by mutableStateOf(0f)
    var started by mutableStateOf(false)
    var error by mutableStateOf<JSONObject?>(null)
    var job = -1L
    val running get() = state in listOf("making", "connecting", "sending", "checking", "starting")
}

/**
 * The printers of the owner, as the screen sees them. All work is done by the Rust library behind the `printers.*`
 * commands (PRINTERS.md); this only keeps what it tells. Knows nothing of Android.
 */
class Printers(private val engine: Engine, private val scope: CoroutineScope, private val vault: PrinterVault, private val lock: SearchLock, private val guard: SendGuard) {
    var saved by mutableStateOf<List<JSONObject>>(emptyList())
        private set
    var current by mutableStateOf<String?>(null)
    val links = mutableStateMapOf<String, JSONObject>()
    val states = mutableStateMapOf<String, JSONObject>()
    var families by mutableStateOf<List<JSONObject>>(emptyList())
        private set

    var found by mutableStateOf<List<JSONObject>>(emptyList())
        private set
    var searching by mutableStateOf(false)
        private set
    /** a search has come to its end; stays until the next one */
    var searched by mutableStateOf(false)
        private set
    var probing by mutableStateOf(false)
        private set
    /** what the look at an address brought: printers, or an error */
    var probed by mutableStateOf<JSONObject?>(null)

    var sending by mutableStateOf<Sending?>(null)
    /** the answer to an order that did not work */
    var notice by mutableStateOf<JSONObject?>(null)

    private var loaded = false
    private var scanJob = -1L
    private var probeJob = -1L

    fun link(id: String?): JSONObject = links[id] ?: JSONObject()
    fun status(id: String?): JSONObject = states[id] ?: JSONObject()
    fun can(id: String?, what: String) = status(id).optJSONArray("can").strings().contains(what)

    private val stored by lazy { runCatching { vault.load() }.getOrDefault(emptyList()) }
    /** the saved printers, without connecting to any of them */
    val known: List<JSONObject> get() = if (loaded) saved else stored

    /** The first look at the page: only now the printers are connected. */
    fun open() {
        if (loaded) return
        loaded = true
        saved = vault.load()
        current = saved.firstOrNull()?.optString("id")
        scope.launch {
            families = (engine.pure("printers.families") as? JSONArray).objects()
            saved.forEach { connect(it) }
        }
    }

    private suspend fun run(cmd: String, args: JSONObject = JSONObject()): JSONObject {
        val r = try { engine.pure(cmd, args) } catch (e: Exception) { jobj("failed" to jobj("text" to (e.message ?: e.toString()))) }
        return r as? JSONObject ?: JSONObject()
    }

    /** Runs a command and shows what it says when it fails. */
    private suspend fun ask(cmd: String, args: JSONObject = JSONObject()): JSONObject? {
        val r = run(cmd, args)
        r.optJSONObject("failed")?.let { notice = it; return null }
        return r
    }

    private suspend fun connect(p: JSONObject) {
        val r = run("printers.connect", p)
        r.optJSONObject("failed")?.let { links[p.optString("id")] = jobj("state" to "refused", "error" to it) }
    }

    /** the project's filaments have changed; for the rest of the app */
    var onPresets: (JSONObject) -> Unit = {}

    /** The filaments in the printer become those of the project. */
    fun takeSlots(id: String) = scope.launch {
        val r = try { engine.obj("printers.take_slots", jobj("id" to id)) } catch (e: Exception) { jobj("failed" to jobj("text" to (e.message ?: e.toString()))) }
        r.optJSONObject("failed")?.let { notice = it; return@launch }
        r.optJSONObject("presets")?.let(onPresets)
        val unknown = r.optJSONArray("unknown").strings().distinct()
        notice = jobj("text" to tr("The project now has the filaments of the printer."), "hint" to if (unknown.isEmpty()) "" else tr("Choose these by hand, there is no setting for them:") + " " + unknown.joinToString())
    }

    fun search() = scope.launch {
        if (searching) return@launch
        found = emptyList(); searching = true; searched = false
        lock.hold()
        val r = ask("printers.scan", jobj("seconds" to 10))
        if (r == null) { searching = false; lock.release() } else scanJob = r.optLong("job")
    }

    fun stopSearch() = scope.launch { if (searching) run("printers.cancel", jobj("job" to scanJob)) }

    fun probe(address: String, ports: JSONObject?) = scope.launch {
        probed = null; probing = true
        val r = run("printers.probe", jobj("address" to address, "ports" to ports))
        val failed = r.optJSONObject("failed")
        if (failed != null) { probing = false; probed = jobj("error" to failed) } else probeJob = r.optLong("job")
    }

    /** Adds a printer, or takes over changes to one that is there. */
    fun put(printer: JSONObject) {
        val id = printer.optString("id")
        saved = if (saved.any { it.optString("id") == id }) saved.map { if (it.optString("id") == id) printer else it } else saved + printer
        vault.save(saved); onSaved()
        current = id
        scope.launch { connect(printer) }
    }

    fun remove(id: String) = scope.launch {
        run("printers.disconnect", jobj("id" to id)); run("printers.forget", jobj("id" to id))
        saved = saved.filter { it.optString("id") != id }
        vault.save(saved); onSaved()
        links.remove(id); states.remove(id)
        if (current == id) current = saved.firstOrNull()?.optString("id")
        if (sending?.printer == id) sending = null
    }

    fun act(action: String, vararg more: Pair<String, Any?>) = scope.launch {
        ask("printers.act", jobj("id" to current, "action" to action, *more))
    }

    fun again(id: String) = scope.launch { saved.find { it.optString("id") == id }?.let { connect(it) } }

    /** The person has seen the new certificate and agrees to exactly this one. */
    fun trust(id: String) = scope.launch {
        val extra = link(id).optJSONObject("error")?.optJSONObject("extra") ?: return@launch
        ask("printers.trust", jobj("id" to id, "port" to extra.optInt("port"), "fingerprint" to extra.optString("fingerprint")))
    }

    /** Looks at the sliced plate and proposes slots. */
    fun prepare(plate: Int? = null) = scope.launch {
        val id = current ?: return@launch
        if (sending?.running == true) return@launch
        val info = try { engine.obj("printers.print_info", jobj(*(if (plate == null) arrayOf() else arrayOf("plate" to plate)))) } catch (e: Exception) {
            notice = jobj("text" to (e.message ?: e.toString())); return@launch
        }
        val s = Sending(id, info)
        propose(s)
        sending = s
    }

    /** Proposes slots for a plate that has none yet. */
    suspend fun suggest(s: Sending) { if (s.slots.all { it == null }) propose(s) }

    private suspend fun propose(s: Sending) {
        if (!can(s.printer, "slots")) return
        val r = run("printers.match", jobj("id" to s.printer, "filaments" to s.info.optJSONArray("filaments")))
        r.optJSONArray("slots")?.let { a -> for (i in 0 until minOf(a.length(), s.slots.size)) s.slots[i] = if (a.isNull(i)) null else a.getString(i) }
    }

    /** Every filament of the plate has a slot, or the printer has none to choose from. */
    fun complete(s: Sending) = !can(s.printer, "slots") || s.filaments.indices.all { !s.filaments[it].optBoolean("used") || s.slots[it] != null }

    /**
     * The printer model the plate was sliced for, if the printer says that it is another one. Its start G-code and the
     * size of its bed can then be wrong. Null if they match or if it is not known.
     */
    fun wrongModel(s: Sending): String? {
        val family = saved.find { it.optString("id") == s.printer }?.optString("family")
        val here = link(s.printer).optJSONObject("info")?.optString("model").orEmpty()
        val sliced = s.info.optString("model")
        val known = family in listOf("creality", "bambu") && here.isNotEmpty() && !Regex("[A-Z]\\d{3}").matches(here)
        // "Creality K1C_CFS-C" is the K1C with a filament box
        val plain = sliced.substringBefore("_CFS")
        return sliced.takeIf { known && plain.isNotEmpty() && !" $plain".endsWith(" $here", ignoreCase = true) }
    }

    fun send(s: Sending, start: Boolean) = scope.launch {
        if (s.running) return@launch
        s.error = null; s.percent = 0f; s.state = "making"
        guard.begin(tr("Sending to the printer"), s.info.optString("name"))
        val r = try {
            // the plate may have been sliced again since the choices were made
            val now = engine.obj("printers.print_info", jobj("plate" to s.info.optInt("plate")))
            if (now.optJSONArray("filaments").toString() != s.info.optJSONArray("filaments").toString() || now.optString("model") != s.info.optString("model")) {
                val fresh = Sending(s.printer, now)
                propose(fresh)
                sending = fresh
                guard.end()
                notice = jobj("text" to "The plate has changed.", "hint" to "Check the slots again, then print.")
                return@launch
            }
            val project = saved.find { it.optString("id") == s.printer }?.optString("family") == "bambu"
            val file = engine.obj("printers.print_file", jobj("plate" to s.info.optInt("plate"), "project" to project)).optString("file")
            val filaments = JSONArray()
            s.filaments.forEachIndexed { i, f -> filaments.put(jobj("material" to f.optString("material"), "color" to f.optString("color")).apply { s.slots[i]?.let { put("slot", it) } }) }
            val options = jobj("level_bed" to s.level, "timelapse" to s.timelapse, "filaments" to filaments, "plate" to s.info.optInt("plate") + 1)
            run("printers.send", jobj("id" to s.printer, "file" to file, "name" to s.info.optString("name"), "start" to start, "options" to options))
        } catch (e: Exception) { jobj("failed" to jobj("text" to (e.message ?: e.toString()))) }
        val failed = r.optJSONObject("failed")
        if (failed != null) { s.state = "error"; s.error = failed; guard.end() } else {
            s.job = r.optLong("job")
            if (s.state == "making") s.state = "connecting"
            early.remove(s.job)?.forEach { onSend(s, it) }
        }
    }

    /** events that came before the number of their job was known here */
    private val early = HashMap<Long, MutableList<JSONObject>>()

    fun cancel(s: Sending) = scope.launch { run("printers.cancel", jobj("job" to s.job)) }

    private fun onSend(s: Sending, data: JSONObject) {
        s.state = data.optString("state")
        if (data.has("percent")) s.percent = data.optDouble("percent").toFloat() / 100f
        s.started = data.optBoolean("started")
        s.error = data.optJSONObject("error").takeIf { s.state == "error" }
        if (s.running) guard.progress((s.percent * 100).toInt()) else guard.end()
    }

    /** True if the event was one of ours. */
    fun onEvent(kind: String, data: JSONObject): Boolean {
        val id = data.optString("id")
        when (kind) {
            "printer_link" -> links[id] = data
            "printer_status" -> data.optJSONObject("status")?.let { states[id] = it }
            "printer_reply" -> data.optJSONObject("error")?.let { notice = it }
            "printer_send" -> {
                val s = sending
                if (s != null && s.job == data.optLong("job")) onSend(s, data)
                else if (s?.state == "making") early.getOrPut(data.optLong("job")) { mutableListOf() }.add(data)
            }
            "printer_found" -> data.optJSONObject("printer")?.let { p -> found = found.filter { it.optString("address") != p.optString("address") || it.optString("family") != p.optString("family") } + p }
            "printer_scan" -> { searching = false; searched = true; lock.release() }
            "printer_probe" -> if (data.optLong("job") == probeJob || probing) { probing = false; probed = data }
            else -> return false
        }
        return true
    }

    /** Nobody looks: connections rest, but a file on its way goes on. */
    fun sleep() { hidden = true; rest() }
    fun wake() { hidden = false; if (loaded) scope.launch { run("printers.wake") } }
    /** Lets the connections rest if nobody looks and nobody else needs them. */
    fun rest() { if (loaded && hidden && !stayAwake()) scope.launch { run("printers.sleep") } }
    private var hidden = false
    /** the print station works while nobody looks */
    var stayAwake: () -> Boolean = { false }
    /** the list of printers has changed */
    var onSaved: () -> Unit = {}
}

fun JSONArray?.objects(): List<JSONObject> = this?.let { a -> (0 until a.length()).mapNotNull { a.optJSONObject(it) } } ?: emptyList()
fun JSONArray?.strings(): List<String> = this?.let { a -> (0 until a.length()).map { a.optString(it) } } ?: emptyList()
