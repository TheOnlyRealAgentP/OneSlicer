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
    /** a print starts by itself at a set time (seconds since 1970): alive and awake until then. No [title]: no more */
    fun wait(title: String?, name: String, at: Long)
    /** a print comes out of this device, over a cable: alive and awake until it is over. No [title]: no more */
    fun hold(title: String?, name: String)
    /** a printer is hot because of this app, which has to live until that is off. No [title]: no more */
    fun hot(title: String?, name: String)
}

/** Printers on a USB cable: what is plugged in, and the permission to use it. */
interface Cables {
    /** `{address, name}` of everything that could be a printer */
    suspend fun plugged(): List<JSONObject>
    /** Before each connection: the system hands it over, after asking the person where that is needed. */
    suspend fun allow(address: String): Boolean
    /** something was plugged in or pulled out */
    var changed: () -> Unit
}

/** A plate on its way to a printer: first the choices, then the progress. */
class Sending(val printer: String, val info: JSONObject, /** the print out of the queue it is, if it is one */ val waiting: JSONObject? = null) {
    /** the how manyth slice of its plate this card is about: see [Printers.resliced] */
    var slice = 0
    val filaments: List<JSONObject> = info.optJSONArray("filaments").objects()
    /** for each filament of the project the id of its slot */
    val slots = mutableStateListOf<String?>().apply { filaments.forEach { _ -> add(null) } }
    var level by mutableStateOf(true)
    /** what is printed, seen from above */
    var plate by mutableStateOf<androidx.compose.ui.graphics.ImageBitmap?>(null)
    /** null until somebody touches it: then it stays as it is set at the printer */
    var timelapse by mutableStateOf<Boolean?>(null)
    /** "" while choosing, then the states of `printer_send` */
    var state by mutableStateOf("")
    var percent by mutableStateOf(0f)
    var started by mutableStateOf(false)
    var error by mutableStateOf<JSONObject?>(null)
    var job = -1L
    /** the numbers of the filaments the plate needs */
    val used get() = filaments.indices.filter { filaments[it].optBoolean("used") }
    /** the spool of "My spools" that hangs there, for a print from one filament: `{name, spoolman}`; without a number Spoolman does not know it */
    var spool by mutableStateOf<JSONObject?>(null)
    /** `printers.unit_check`: what is said about each filament and its slot, and the choice it was said about */
    var checked by mutableStateOf<JSONObject?>(null)
    /** the warnings somebody has said yes to, in their words: another warning is asked again */
    val yes = mutableStateListOf<String>()
    fun said(i: Int): List<JSONObject> = checked?.optJSONArray("words")?.optJSONArray(i).objects()
    fun open(i: Int) = said(i).filter { it.optString("weight") == "stop" || it.optString("weight") == "ask" && "$i ${it.optString("text")}" !in yes }
    val project get() = waiting?.optJSONObject("facts")?.optBoolean("project") == true
    /** it waits for no printer in particular */
    val free get() = waiting?.isNull("printer") == true
    val running get() = state in listOf("making", "connecting", "sending", "checking", "starting")
}

/**
 * The printers of the owner, as the screen sees them. All work is done by the Rust library behind the `printers.*`
 * commands (PRINTERS.md); this only keeps what it tells. Knows nothing of Android.
 */
class Printers(private val engine: Engine, internal val scope: CoroutineScope, private val vault: PrinterVault, private val lock: SearchLock, private val guard: SendGuard, private val cables: Cables) {
    var saved by mutableStateOf<List<JSONObject>>(emptyList())
        private set
    var current by mutableStateOf<String?>(null)
    val links = mutableStateMapOf<String, JSONObject>()
    val states = mutableStateMapOf<String, JSONObject>()
    /** since when a printer that was there does not answer (`System.currentTimeMillis`) */
    val silent = mutableStateMapOf<String, Long>()
    var families by mutableStateOf<List<JSONObject>>(emptyList())
        private set

    var found by mutableStateOf<List<JSONObject>>(emptyList())
        private set
    var searching by mutableStateOf(false)
        private set
    /** a search has come to its end; stays until the next one */
    var searched by mutableStateOf(false)
        private set
    /** what is plugged into this device and could be a printer */
    var plugged by mutableStateOf<List<JSONObject>>(emptyList())
        private set
    var probing by mutableStateOf(false)
        private set
    /** what the look at an address brought: printers, or an error */
    var probed by mutableStateOf<JSONObject?>(null)

    var sending by mutableStateOf<Sending?>(null)
    /** a print out of the queue that is about to start */
    var starting by mutableStateOf<Sending?>(null)
        private set
    /** those that are asked about after it: "print on all of these" */
    val rounds = mutableStateListOf<String>()

    /** `printers.queue`: the prints that wait */
    var queue by mutableStateOf(JSONObject())
        private set
    val waiting: List<JSONObject> get() = queue.optJSONArray("waiting").objects()
    val times get() = queue.optBoolean("timed")
    fun next(id: String): JSONObject? = queue.optJSONObject("next")?.optString(id)?.let { n -> waiting.find { it.optString("id") == n } }
    /** "Skip a part" is open */
    var skipping by mutableStateOf<Skipping?>(null)
    /** "Bed level" is open */
    var bed by mutableStateOf<Bed?>(null)

    /** the camera of the printer that is shown */
    val camera = CameraNow(this)
    /** keeps something with a printer, such as that its camera is on */
    fun remember(id: String, key: String, value: Any) { saved = saved.map { if (it.optString("id") == id) JSONObject(it.toString()).put(key, value) else it }; vault.save(saved) }
    fun rememberAll(key: String, value: Any) { saved = saved.map { JSONObject(it.toString()).put(key, value) }; vault.save(saved) }
    /** a file the person chooses a place for: name, then what goes into it (`AppState.saveDocument`) */
    var saveFile: (name: String, bytes: ByteArray) -> Unit = { _, _ -> }

    /** the answer to an order that did not work */
    var notice by mutableStateOf<JSONObject?>(null)

    private var loaded = false
    private var scanJob = -1L
    private var probeJob = -1L

    fun busy(status: JSONObject) = status.optString("state") in listOf("preparing", "printing", "pausing", "paused", "resuming", "stopping")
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
            hands.heatOff(saved.firstNotNullOfOrNull { s -> s.optInt("heat_off", -1).takeIf { it >= 0 } })
            for (it in saved) if (isWired(it)) links[it.optString("id")] = jobj("state" to "rest") else connect(it)
            onQueue(run("printers.queue"))
        }
        // what is plugged in is only looked at: opening it restarts most boards, and one may be printing from its card
        cables.changed = { scope.launch { lookAtCables() } }
    }

    fun isWired(one: JSONObject?) = one?.optString("family") == "usb"
    fun isWired(id: String) = isWired(saved.find { it.optString("id") == id })
    suspend fun lookAtCables() { plugged = cables.plugged() }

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
        if (isWired(p) && !cables.allow(p.optString("address"))) {
            links[p.optString("id")] = jobj("state" to "refused", "error" to jobj("text" to "The printer is not plugged in, or this app may not use it.", "hint" to "Plug it in, switch it on, and allow it when the system asks."))
            return
        }
        val r = run("printers.connect", p)
        r.optJSONObject("failed")?.let { links[p.optString("id")] = jobj("state" to "refused", "error" to it) }
    }

    /** why no slots are chosen before a print, when the order of the filaments in the file decides */
    var orderHint: () -> String? = { null }
    /** opens "Take over what is loaded" for this printer */
    var lookAtSlots: (String) -> Unit = {}

    /** the project's filaments have changed; for the rest of the app */
    var onPresets: (JSONObject) -> Unit = {}

    /** What is in the slots of the printer, each with the filament setting that suits it. Null, and a notice, when that does not work. */
    suspend fun loaded(id: String): List<JSONObject>? =
        try { engine.call("printers.loaded_slots", jobj("id" to id)) } catch (e: Exception) { jobj("failed" to jobj("text" to (e.message ?: e.toString()))) }
            .let { r -> (r as? JSONObject)?.optJSONObject("failed")?.let { notice = it; return null }; (r as? JSONArray).objects() }

    /** The filaments in the printer become those of the project. [slots]: those that somebody has looked at */
    fun takeSlots(id: String, slots: List<JSONObject>) = scope.launch {
        val r = try { engine.obj("printers.take_slots", jobj("id" to id, "slots" to JSONArray(slots))) } catch (e: Exception) { jobj("failed" to jobj("text" to (e.message ?: e.toString()))) }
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
        links.remove(id); states.remove(id); silent.remove(id); hold()
        if (current == id) current = saved.firstOrNull()?.optString("id")
        if (sending?.printer == id) sending = null
    }

    internal suspend fun askCamera(what: String, vararg more: Pair<String, Any?>): JSONObject = run("printers.$what", jobj(*more))

    internal suspend fun fill(command: String, args: JSONObject): JSONObject = run(command, args)
    /** what lies on a printer, while somebody looks at it */
    var lying by mutableStateOf<Lying?>(null)
    fun lookAtRecords(id: String) {
        val l = Lying(id); lying = l
        scope.launch { val r = run("printers.records", jobj("id" to id)); r.optJSONObject("failed")?.let { l.found = jobj("error" to it) } ?: run { l.job = r.optLong("job", -1) } }
    }
    internal suspend fun hand(command: String, args: JSONObject): JSONObject = run(command, args)
    /** Keeps the app alive while a print comes out of it over a cable, and while a printer is hot because of it: else nobody would switch that off. */
    private fun hold() {
        val prints = saved.firstNotNullOfOrNull { p -> val s = status(p.optString("id")); s.takeIf { isWired(p) && busy(it) } }
        guard.hold(prints?.let { tr("Printing over the USB cable") }, prints?.optJSONObject("job")?.optString("name").orEmpty())
        // a printer that has been gone for a while can't be switched off from here anyway
        val warm = saved.find { p -> val id = p.optString("id"); !status(id).isNull("warm") && (link(id).optString("state") == "online" || System.currentTimeMillis() - (silent[id] ?: 0L) < 10 * 60_000L) }
        guard.hot(warm?.let { tr("The printer is hot. It goes off when nobody touches anything.") }, warm?.let { title(this, it) }.orEmpty())
    }
    /** what a person does to the chosen printer by hand */
    val hands by lazy { Hands(this) }

    /** the last order, and the question of a printer that can't tell by itself whether something prints on it */
    private var last = JSONObject()
    var doubt by mutableStateOf<String?>(null)
    fun act(action: String, vararg more: Pair<String, Any?>) = scope.launch { last = jobj("id" to current, "action" to action, *more); ask("printers.act", last) }
    /** the person has looked at the printer: nothing prints there */
    fun nothingPrints() = scope.launch { ask("printers.act", JSONObject(last.toString()).put("nothing_prints", true)) }

    fun showBed(id: String) { val b = Bed(id); bed = b; lookAtBed(b, null) }
    /** [name]: a saved measurement; without it the one the printer uses */
    fun lookAtBed(b: Bed, name: String?) = scope.launch { b.error = null; run("printers.mesh", jobj("id" to b.printer, "name" to name?.ifEmpty { null })).optJSONObject("failed")?.let { b.error = it } }
    suspend fun drawBed(b: Bed) { b.mesh?.let { m -> run("printers.mesh_view", jobj("mesh" to m, "area" to b.area, "turn" to b.turn.toDouble())).takeIf { it.has("faces") }?.let { b.view = it } } }

    fun showParts(id: String) { val s = Skipping(id); skipping = s; lookAtParts(s) }

    fun lookAtParts(s: Skipping) = scope.launch { run("printers.parts", jobj("id" to s.printer)).optJSONObject("failed")?.let { if (s.parts == null) s.error = it } }

    /** Only after the person has said yes to exactly these. */
    fun skip(s: Skipping, ids: List<String>) = scope.launch {
        s.busy = true; s.said = ""
        if (ask("printers.act", jobj("id" to s.printer, "action" to "skip", "parts" to JSONArray(ids))) == null) s.busy = false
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
        val s = try { card(id, plate) } catch (e: Exception) {
            notice = jobj("text" to (e.message ?: e.toString())); return@launch
        }
        propose(s)
        sending = s
        s.plate = pictureOf(s.info.optInt("plate"))
        follow(s)
    }

    /** how often each plate was sliced */
    private val slices = mutableMapOf<Int, Int>()
    private fun outdated(s: Sending) = s.waiting == null && s.slice != (slices[s.info.optInt("plate")] ?: 0)
    /** A card about the plate as it is now. The slices are counted before it is asked, so that one which ends meanwhile is noticed afterwards. */
    private suspend fun card(printer: String, plate: Int?): Sending {
        val count = slices.toMap()
        val info = engine.obj("printers.print_info", if (plate == null) JSONObject() else jobj("plate" to plate))
        return Sending(printer, info).apply { slice = count[info.optInt("plate")] ?: 0 }
    }

    /** A slice of this plate is done. A card about it that is open follows. */
    fun resliced(plate: Int) { slices[plate] = (slices[plate] ?: 0) + 1; scope.launch { sending?.let { follow(it) } } }
    private suspend fun follow(s: Sending) {
        if (!outdated(s) || s.running || sending !== s) return
        // the one before is through: this is another print
        if (s.state == "done" || s.state == "queued") { sending = null; return }
        val n = try { anew(s) } catch (_: Exception) { null }
        // somebody may have closed it, printed it or gone to another printer meanwhile
        if (sending !== s || s.running) return
        sending = n
        if (n != null) follow(n)
    }
    /** The card for the same printer and the plate as it is now. What was chosen stays as long as the filaments are the same. */
    private suspend fun anew(s: Sending): Sending {
        val n = card(s.printer, s.info.optInt("plate"))
        propose(n)
        if (needs(n.info) == needs(s.info)) { for (i in n.slots.indices) n.slots[i] = s.slots[i]; n.level = s.level; n.timelapse = s.timelapse }
        n.plate = pictureOf(n.info.optInt("plate"))
        return n
    }
    private fun needs(info: JSONObject) = info.optString("model") + info.optJSONArray("filaments").objects().joinToString { "${it.optString("material")} ${it.optString("color")} ${it.optBoolean("used")}" }
    /** Not the name: it may have the clock in it. Besides the number of the slice, because a plate that is taken away moves the others up. */
    private fun facts(info: JSONObject) = listOf("model", "seconds", "filaments", "parts", "names").joinToString { info.opt(it).toString() }

    /** The file is made from the plate as it is now. True if that is the one of the card; if not there is a new card, and the person looks again. */
    private suspend fun still(s: Sending, hint: String): Boolean {
        if (!outdated(s) && facts(card(s.printer, s.info.optInt("plate")).info) == facts(s.info)) return true
        again(s, hint); return false
    }
    private suspend fun again(s: Sending, hint: String) {
        val n = anew(s)
        if (sending === s) sending = n
        notice = jobj("text" to "The plate has changed.", "hint" to hint)
    }

    /** a small picture of a sliced plate (`Shelf.look`) */
    var pictureOf: suspend (plate: Int) -> androidx.compose.ui.graphics.ImageBitmap? = { null }

    /** A print out of the queue: the slots of this printer are proposed, everything else is chosen in the dialog. */
    fun prepareWaiting(w: JSONObject, printer: String) = scope.launch {
        if (starting?.running == true) return@launch
        val f = w.optJSONObject("facts") ?: JSONObject(); val kept = w.optJSONObject("options")
        val info = jobj("name" to w.optString("name"), "model" to f.optString("model"), "seconds" to f.optLong("seconds"), "filaments" to (f.optJSONArray("filaments") ?: JSONArray()), "parts" to f.optInt("parts"), "names" to true)
        val s = Sending(printer, info, w)
        kept?.let { if (it.has("level_bed")) s.level = it.optBoolean("level_bed"); if (it.has("timelapse") && !it.isNull("timelapse")) s.timelapse = it.optBoolean("timelapse") }
        propose(s)
        starting = s
    }

    /** This one stays in the queue; on with the next of several. */
    fun later() {
        starting = null
        val next = rounds.removeFirstOrNull() ?: return
        val w = waiting.find { it.optString("id") == next }
        if (w == null) later() else prepareWaiting(w, w.optString("printer"))
    }

    /** Puts the plate into the queue, once for each of these printers. [ask]: and then asks about each of them. */
    fun enqueue(s: Sending, printers: List<String>, ask: Boolean) { if (!s.running) enough(s) { enqueueNow(s, printers, ask) } }
    private fun enqueueNow(s: Sending, printers: List<String>, ask: Boolean) = scope.launch {
        if (s.running) return@launch
        val made = mutableListOf<String>()
        // before anything else: a second touch must not put it in twice
        s.error = null; s.percent = 0f; s.state = "making"
        if (!allowed(s)) { s.state = ""; return@launch }
        val hint = "Check the slots again, then add it to the queue."
        try { if (!still(s, hint)) return@launch } catch (e: Exception) { s.state = "error"; s.error = jobj("text" to (e.message ?: e.toString())); return@launch }
        val (bambu, others) = printers.partition { id -> saved.find { it.optString("id") == id }?.optString("family") == "bambu" }
        for ((group, project) in listOf(others to false, bambu to true)) {
            if (group.isEmpty()) continue
            val r = try {
                val file = engine.obj("printers.print_file", jobj("plate" to s.info.optInt("plate"), "project" to project, "name" to s.info.optString("name"))).optString("file")
                if (outdated(s)) { again(s, hint); return@launch }
                val name = s.info.optString("name").removeSuffix(".gcode.3mf").removeSuffix(".gcode") + if (project) ".gcode.3mf" else ".gcode"
                engine.pure("printers.queue_add", jobj("file" to file, "name" to name, "printers" to JSONArray(group), "options" to options(s, group.singleOrNull() == s.printer), "about" to about(s)))
            } catch (e: Exception) { jobj("failed" to jobj("text" to (e.message ?: e.toString()))) }
            (r as? JSONObject)?.optJSONObject("failed")?.let { s.state = "error"; s.error = it; return@launch }
            made += (r as? JSONArray).strings()
        }
        s.state = "queued"
        // the list may come a moment later than the answer
        onQueue(run("printers.queue"))
        if (ask) { rounds.clear(); rounds.addAll(made); sending = null; later() }
    }

    fun move(id: String, to: Int) = scope.launch { ask("printers.queue_move", jobj("id" to id, "to" to to)) }
    fun drop(id: String) = scope.launch { ask("printers.queue_remove", jobj("id" to id)) }
    fun allowTimes(on: Boolean) = scope.launch { ask("printers.queue_times", jobj("on" to on)) }

    /** Only after the person has said that the plate is empty and stays so. [s]: with the slots that were chosen for it. */
    fun setTime(id: String, at: Long?, s: Sending? = null) = scope.launch {
        if (s != null && ask("printers.queue_change", jobj("id" to id, "printer" to s.printer, "options" to options(s, true))) == null) return@launch
        if (ask("printers.queue_time", jobj("id" to id, "at" to at, "empty" to (at != null))) != null && s != null) later()
    }

    private fun onQueue(q: JSONObject) {
        if (!q.has("waiting")) return
        queue = q
        // the program has to stay awake and connected until then
        val timed = waiting.filter { !it.isNull("at") }.minByOrNull { it.optLong("at") }
        guard.wait(timed?.let { tr("Starts by itself:") + " " + whenIt(it.optLong("at")) }, timed?.optString("name").orEmpty(), timed?.optLong("at") ?: 0)
        if (timed == null) rest()
    }

    /** what "Prints" wants to know about the sliced plate, while it is still in front of us: a waiting print starts much later */
    var sheetOf: suspend (plate: Int, name: String) -> JSONObject? = { _, _ -> null }
    private suspend fun about(s: Sending) = jobj("sheet" to sheetOf(s.info.optInt("plate"), s.info.optString("name")))

    private fun options(s: Sending, slots: Boolean): JSONObject {
        val filaments = JSONArray()
        s.filaments.forEachIndexed { i, f -> filaments.put(jobj("material" to f.optString("material"), "color" to f.optString("color")).apply { if (slots) s.slots[i]?.let { put("slot", it) } }) }
        val out = JSONObject((s.waiting?.optJSONObject("options") ?: jobj("plate" to s.info.optInt("plate") + 1)).toString())
        if (can(s.printer, "spool")) s.spool?.let { out.put("spool", it.opt("spoolman") ?: JSONObject.NULL) }
        s.timelapse?.let { out.put("timelapse", it) }
        return out.put("level_bed", s.level).put("filaments", filaments)
    }

    /** which spool of "My spools" hangs for a filament of this plate, counted from 0: `{name, spoolman}` */
    var spoolOf: suspend (facts: JSONObject, filament: Int) -> JSONObject? = { _, _ -> null }

    /**
     * For a printer that reports to Spoolman by itself: which spool this print is told to, in words. Said before the print starts, because the
     * printer would go on with the spool of the last one.
     */
    fun reports(s: Sending): String? {
        val now = status(s.printer).optJSONObject("spool")?.takeIf { can(s.printer, "spool") } ?: return null
        val own = s.spool
        return when {
            own != null && !own.isNull("spoolman") -> tr("The printer reports this print to spool %1 of Spoolman: %2.").replace("%1", own.optString("spoolman")).replace("%2", own.optString("name"))
            own != null -> tr("%s is not in Spoolman, so the printer reports nothing for this print.").replace("%s", own.optString("name"))
            now.isNull("id") -> tr("The printer reports to no spool of Spoolman.")
            else -> tr("The printer reports this print to spool %s of Spoolman, as it is set there.").replace("%s", now.optString("id"))
        }
    }

    /** Proposes slots for a plate that has none yet. */
    suspend fun suggest(s: Sending) { if (s.slots.all { it == null }) propose(s) }

    private suspend fun propose(s: Sending) {
        // Klipper counts everything on one spool, so this is only clear for one filament
        s.spool = s.used.singleOrNull()?.let { spoolOf(plateFacts(s.info), it) }
        if (!can(s.printer, "slots")) return
        val r = run("printers.match", jobj("id" to s.printer, "filaments" to s.info.optJSONArray("filaments")))
        r.optJSONArray("slots")?.let { a -> for (i in 0 until minOf(a.length(), s.slots.size)) s.slots[i] = if (a.isNull(i)) null else a.getString(i) }
    }

    /** Looks at every pair of filament and slot; the words come from the library. What the person's own spools have left is asked in [beforePrint]. */
    suspend fun check(s: Sending) {
        if (!can(s.printer, "slots")) { s.checked = null; return }
        val filaments = JSONArray(s.filaments.map { f -> jobj("material" to f.optString("material"), "color" to f.optString("color"), "grams" to f.optDouble("grams", 0.0), "used" to f.optBoolean("used")) })
        val r = run("printers.unit_check", jobj("id" to s.printer, "filaments" to filaments, "chosen" to JSONArray(s.slots.map { it ?: JSONObject.NULL })))
        if (!r.has("failed")) s.checked = r
    }

    /** Every filament of the plate has a slot that can print it, or the person has said yes to another one; or the printer has no slots to choose from. */
    fun complete(s: Sending) = !can(s.printer, "slots") || s.checked != null && s.used.all { s.slots[it] != null && s.open(it).isEmpty() }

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

    /** asked before anything is printed: is there enough filament? [of]: of a print that waits, which is on no plate. It goes on with the last argument */
    var beforePrint: (plate: Int, of: JSONObject?, go: () -> Unit) -> Unit = { _, _, go -> go() }
    private fun enough(s: Sending, go: () -> Unit) = beforePrint(s.info.optInt("plate"), if (s.waiting == null) null else plateFacts(s.info), go)
    /** What can hurt the printer is asked about before anything is made, once for each slice. What waits in the queue was asked when it came there. */
    private suspend fun allowed(s: Sending) = s.waiting != null || runCatching { engine.call("print_file.may_leave", jobj("plate" to s.info.optInt("plate"))) }.getOrDefault(true) != false
    fun send(s: Sending, start: Boolean) { if (start && !s.running) enough(s) { sendNow(s, true) } else sendNow(s, start) }
    private fun sendNow(s: Sending, start: Boolean) = scope.launch {
        if (s.running) return@launch
        s.error = null; s.percent = 0f; s.state = "making"
        if (!allowed(s)) { s.state = ""; return@launch }
        guard.begin(tr("Sending to the printer"), s.info.optString("name"))
        if (s.waiting != null) { sent(s, run("printers.queue_start", jobj("id" to s.waiting.optString("id"), "printer" to s.printer, "options" to options(s, true), "empty" to start))); return@launch }
        val r = try {
            val hint = "Check the slots again, then print."
            if (!still(s, hint)) { guard.end(); return@launch }
            val project = saved.find { it.optString("id") == s.printer }?.optString("family") == "bambu"
            val file = engine.obj("printers.print_file", jobj("plate" to s.info.optInt("plate"), "project" to project)).optString("file")
            if (outdated(s)) { again(s, hint); guard.end(); return@launch }
            run("printers.send", jobj("id" to s.printer, "file" to file, "name" to s.info.optString("name"), "start" to start, "options" to options(s, true), "about" to about(s)))
        } catch (e: Exception) { jobj("failed" to jobj("text" to (e.message ?: e.toString()))) }
        sent(s, r)
    }

    private fun sent(s: Sending, r: JSONObject) {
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
            "printer_link" -> {
                when (data.optString("state")) {
                    "online", "refused", "asleep" -> silent.remove(id)
                    else -> if (link(id).optString("state") == "online") silent[id] = System.currentTimeMillis()
                }
                links[id] = data
                hold()
            }
            "printer_status" -> data.optJSONObject("status")?.let {
                states[id] = it
                hold()
            }
            "printer_camera", "printer_picture" -> camera.take(kind, data)
            "printer_fill" -> filling?.take(data)
            "printer_parts" -> skipping?.takeIf { it.printer == id }?.take(data)
            "printer_mesh" -> bed?.takeIf { it.printer == id }?.let { b -> b.error = data.optJSONObject("error"); data.optJSONObject("mesh")?.let { b.area = data.optJSONArray("area"); b.mesh = it } }
            "printer_records" -> lying?.takeIf { it.printer == id }?.take(data)
            "printer_heat" -> {
                // what somebody has wanted is no news when it is done
                if (!hands.take(data) && (data.optBoolean("due") || data.optBoolean("removed")) && !(data.optBoolean("wanted") && !data.optBoolean("later") && data.isNull("error")))
                    notice = data.optJSONObject("error") ?: jobj("text" to "The heat is switched off.", "hint" to if (data.optBoolean("wanted")) "" else "Nobody has touched anything for a while.")
                // it was kept connected for this only
                rest()
            }
            "printer_stop" -> hands.halted(id, data.optString("state"))
            "printer_reply" -> {
                if (!hands.take(data)) data.optJSONObject("error")?.let {
                    if (it.optJSONObject("extra")?.optString("ask") == "nothing_prints" && id == last.optString("id") && data.optString("action") == last.optString("action")) doubt = it.optString("text") else notice = it
                }
                skipping?.takeIf { it.printer == id && data.optString("action") == "skip" }?.let { s ->
                    s.busy = false
                    if (data.optBoolean("ok")) { s.chosen.clear(); s.said = "Skipped. The rest goes on." }
                    lookAtParts(s)
                }
            }
            "printer_send" -> {
                val s = listOfNotNull(starting, sending).let { l -> l.find { it.job == data.optLong("job") } ?: l.find { it.state == "making" } }
                if (s != null && s.job == data.optLong("job")) onSend(s, data)
                else if (s?.state == "making") early.getOrPut(data.optLong("job")) { mutableListOf() }.add(data)
            }
            "printer_found" -> data.optJSONObject("printer")?.let { p -> found = found.filter { it.optString("address") != p.optString("address") || it.optString("family") != p.optString("family") } + p }
            "queue" -> onQueue(data)
            "printer_scan" -> { searching = false; searched = true; lock.release() }
            "printer_probe" -> if (data.optLong("job") == probeJob || probing) { probing = false; probed = data }
            else -> return false
        }
        return true
    }

    /** Nobody looks: connections rest, but a file on its way goes on. */
    fun sleep() { hidden = true; camera.stop(); rest() }
    fun wake() { hidden = false; if (loaded) scope.launch { run("printers.wake") } }
    /** Lets the connections rest if nobody looks and nobody else needs them. */
    fun rest() { if (loaded && hidden && !stayAwake() && waiting.none { !it.isNull("at") }) scope.launch { run("printers.sleep") } }
    private var hidden = false
    /** the print station works while nobody looks */
    var stayAwake: () -> Boolean = { false }
    /** "Put into slot" */
    var filling: PutIntoSlot? = null
    fun nameOf(id: String): String = saved.find { it.optString("id") == id }?.let { title(this, it) }.orEmpty()
    /** the list of printers has changed */
    var onSaved: () -> Unit = {}
}

fun JSONArray?.objects(): List<JSONObject> = this?.let { a -> (0 until a.length()).mapNotNull { a.optJSONObject(it) } } ?: emptyList()
fun JSONArray?.strings(): List<String> = this?.let { a -> (0 until a.length()).map { a.optString(it) } } ?: emptyList()
