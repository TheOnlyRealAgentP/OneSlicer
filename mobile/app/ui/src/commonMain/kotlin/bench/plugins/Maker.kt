package bench.plugins

import androidx.compose.runtime.*
import androidx.compose.ui.input.key.*
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

enum class Tab(val title: String) { Values("Values"), Code("Code"), Result("Result"), Help("Help"), Versions("Versions"), About("About") }

/** One open plugin of your own: its text, what is wrong with it, and what came out when it ran. */
class Maker(private val host: PluginHost, private val scope: CoroutineScope, val id: String, val key: String) {
    var text by mutableStateOf(TextFieldValue("")); private set
    var spans by mutableStateOf(IntArray(0)); private set
    var problems by mutableStateOf<List<Problem>>(emptyList()); private set
    var checked by mutableStateOf(false); private set
    var knobs by mutableStateOf<List<Knob>>(emptyList()); private set
    var head by mutableStateOf<Fields>(emptyMap()); private set
    var kinds by mutableStateOf<List<String>>(emptyList()); private set
    var suggestions by mutableStateOf<List<Suggestion>>(emptyList()); private set
    private var suggestFrom = 0
    var canUndo by mutableStateOf(false); private set
    var canRedo by mutableStateOf(false); private set
    private var saved by mutableStateOf("")
    val changed get() = text.text != saved
    var hadDraft by mutableStateOf(false)
    var tab by mutableStateOf(Tab.Values)
    var zoom by mutableStateOf(1f)
    var jump by mutableStateOf<Int?>(null)
    var jumpFocus = false
    var finding by mutableStateOf<String?>(null); private set
    var found by mutableStateOf<List<IntRange>>(emptyList()); private set
    var foundAt by mutableStateOf(0); private set
    var versions by mutableStateOf<List<Version>>(emptyList()); private set
    var helpWords by mutableStateOf(""); private set
    var help by mutableStateOf<List<Fields>>(emptyList()); private set
    var running by mutableStateOf<String?>(null); private set
    var outcome by mutableStateOf<Outcome?>(null)
    var output by mutableStateOf<List<Out>>(emptyList()); private set
    var said by mutableStateOf<String?>(null)
    private var job: Job? = null
    private var late: Job? = null
    private val order = Mutex()

    init {
        val o = host.now("edit_open", "id" to id).fields()
        show(o); saved = o.text("saved"); hadDraft = o.yes("had_draft")
        look()
        if (knobs.isEmpty()) tab = Tab.Code
    }

    /** the state after opening and after undo */
    private fun show(o: Fields) {
        text = TextFieldValue(o.text("text"), TextRange(o.int("from"), o.int("to")))
        spans = o["spans"].numbers(); canUndo = o.yes("can_undo"); canRedo = o.yes("can_redo"); suggestions = emptyList()
    }

    /** a moment after the last change: mistakes, values, and a copy in case the app ends */
    private fun soon() {
        late?.cancel()
        late = scope.launch { delay(350); look(); findAgain(); delay(1200); quiet { host.now("draft", "id" to id, "text" to text.text) } }
    }

    private fun look(python: Boolean = false) = quiet {
        val t = text.text
        val r = host.now("check", "text" to t, "python" to python).fields()
        problems = r.all("problems").map { p -> Problem(p.int("line"), p.int("start"), maxOf(p.int("end"), p.int("start") + 1), p.text("level"), p.text("text"), p.sub("fix")?.let { Fix(it.text("label"), it.int("start"), it.int("end"), it.text("new"), it.int("cursor")) }) }
        kinds = r["kinds"].items().map { it.toString() }
        knobs = host.now("knobs", "text" to t).items().map { it.fields() }.map { k -> Knob(k.text("name"), k.text("kind"), k["value"], k.text("note"), k.num("min"), k.num("max"), k["choices"].items().map { it.toString() }) }
        head = host.now("header", "text" to t).fields()
    }

    private fun quiet(f: () -> Unit) { try { f() } catch (e: PluginError) { said = e.message } }

    /** something else in the text; [step]: this is a step of its own for undo */
    private fun put(t: TextFieldValue) {
        text = t
        // the old colors move along until the new ones are there
        quiet { host.now("edit_change", "id" to id, "text" to t.text, "from" to t.selection.min, "to" to t.selection.max).fields().let { spans = it["spans"].numbers(); canUndo = it.yes("can_undo"); canRedo = it.yes("can_redo") } }
        checked = false
        soon(); suggest()
    }

    fun typed(t: TextFieldValue) {
        val old = text
        if (t.text == old.text) { text = t; if (t.selection != old.selection) suggestions = emptyList(); return }
        // Enter, brackets and quotes from a touch keyboard come as finished text
        val d = t.text.length - old.text.length
        val e = if (t.composition == null && d in 1..2 || d == 1 && t.text.getOrNull(t.selection.end - 1) == '\n') runCatching { host.now("typed", "old" to old.text, "from" to old.selection.min, "to" to old.selection.max, "new" to t.text, "cursor" to t.selection.end) as? Map<*, *> }.getOrNull()?.fields() else null
        put(if (e == null) t else edited(old.text, e))
    }

    private fun edited(base: String, e: Fields) = TextFieldValue(base.replaceRange(e.int("start"), e.int("end"), e.text("new")), TextRange(e.int("from"), e.int("to")))

    /** a key of the row above the keyboard, or of a real keyboard; false: nothing special */
    fun press(key: String): Boolean {
        val t = text
        if (key == "tab" && suggestions.isNotEmpty() && t.selection.collapsed && t.selection.end > suggestFrom) { accept(suggestions[0]); return true }
        val e = (host.now("key", "text" to t.text, "key" to key, "from" to t.selection.min, "to" to t.selection.max) as? Map<*, *>)?.fields()
        when {
            e != null -> put(edited(t.text, e))
            key.length == 1 -> put(TextFieldValue(t.text.replaceRange(t.selection.min, t.selection.max, key), TextRange(t.selection.min + 1)))
            else -> return false
        }
        return true
    }

    fun onKey(e: KeyEvent): Boolean {
        if (e.type != KeyEventType.KeyDown) return false
        val ctrl = e.isCtrlPressed || e.isMetaPressed
        return when {
            ctrl && e.key == Key.Z && e.isShiftPressed || ctrl && e.key == Key.Y -> { redo(); true }
            ctrl && e.key == Key.Z -> { undo(); true }
            ctrl && e.key == Key.S -> { save(); true }
            ctrl && e.key == Key.F -> { find(text.text.substring(text.selection.min, text.selection.max).takeIf { '\n' !in it } ?: ""); true }
            ctrl && e.key == Key.Slash -> press("comment")
            ctrl && (e.key == Key.Enter || e.key == Key.NumPadEnter) -> { run(); true }
            ctrl && (e.key == Key.Equals || e.key == Key.Plus) -> { size(1); true }
            ctrl && e.key == Key.Minus -> { size(-1); true }
            ctrl -> false
            e.key == Key.Tab -> press(if (e.isShiftPressed) "backtab" else "tab")
            e.key == Key.Enter || e.key == Key.NumPadEnter -> press("enter")
            e.key == Key.Backspace -> press("backspace")
            e.key == Key.Escape && suggestions.isNotEmpty() -> { suggestions = emptyList(); true }
            else -> false
        }
    }

    fun size(by: Int) { zoom = (zoom + by * 0.15f).coerceIn(0.7f, 2.2f) }
    fun undo() = quiet { show(host.now("edit_undo", "id" to id).fields()); soon() }
    fun redo() = quiet { show(host.now("edit_redo", "id" to id).fields()); soon() }

    private var guess: Job? = null
    private fun suggest() {
        guess?.cancel()
        val at = text.selection.end
        val c = text.text.getOrNull(at - 1)
        if (!text.selection.collapsed || c == null || !(c.isLetter() || c == '_' || c == '.')) { suggestions = emptyList(); return }
        guess = scope.launch {
            delay(60)
            quiet {
                val s = host.now("suggest", "text" to text.text, "at" to at).fields()
                suggestFrom = s.int("start")
                suggestions = s.all("items").map { Suggestion(it.text("label"), it.text("detail"), it.text("insert"), it.int("back")) }
            }
        }
    }

    fun accept(s: Suggestion) {
        val at = text.selection.end
        val t = text.text.replaceRange(suggestFrom.coerceAtMost(at), at, s.insert)
        put(TextFieldValue(t, TextRange(suggestFrom + s.insert.length - s.back))); suggestions = emptyList()
    }

    /** puts a piece from the help at the cursor */
    fun insert(piece: String) { val s = text.selection; put(TextFieldValue(text.text.replaceRange(s.min, s.max, piece), TextRange(s.min + piece.length))); go(s.min) }

    fun go(at: Int, focus: Boolean = true) { tab = if (tab == Tab.Values || tab == Tab.Result || tab == Tab.Help) Tab.Code else tab; jumpFocus = focus; jump = at }
    private fun startOfLine(line: Int): Int { var at = 0; repeat(line - 1) { val n = text.text.indexOf('\n', at); if (n < 0) return at; at = n + 1 }; return at }
    fun goLine(line: Int) { val a = startOfLine(line); text = text.copy(selection = TextRange(a)); go(a) }
    fun selectLine(index: Int) { val a = startOfLine(index + 1); val b = text.text.indexOf('\n', a).let { if (it < 0) text.text.length else it }; text = text.copy(selection = TextRange(a, b)) }
    fun fix(f: Fix) { put(TextFieldValue(text.text.replaceRange(f.start, f.end, f.new), TextRange(f.cursor))); look(); go(f.cursor) }

    // ---- find
    fun find(what: String?) { finding = what; foundAt = 0; findAgain(); if (found.isNotEmpty()) go(found[0].first, false) }
    private fun findAgain() = quiet {
        val w = finding
        found = if (w.isNullOrEmpty()) emptyList() else host.now("find", "text" to text.text, "what" to w, "exact" to false).numbers().toList().chunked(2).map { (a, b) -> a until b }
        foundAt = foundAt.coerceIn(0, maxOf(0, found.size - 1))
    }
    fun next(by: Int) { if (found.isEmpty()) return; foundAt = (foundAt + by + found.size) % found.size; go(found[foundAt].first, false) }

    // ---- values, title, help
    fun set(k: Knob, value: String) = quiet { replace(host.now("set_knob", "text" to text.text, "name" to k.name, "value" to value).fields().text("text")) }
    fun setHead(key: String, value: String) = quiet { replace(host.now("set_header", "text" to text.text, "key" to key, "value" to value).fields().text("text")) }
    private fun replace(t: String) { if (t != text.text) { put(TextFieldValue(t, TextRange(text.selection.end.coerceAtMost(t.length)))); look() } }
    fun help(words: String) { helpWords = words; quiet { help = host.now("help", "words" to words).fields().all("topics") } }

    // ---- save and versions
    fun save(note: String = ""): Boolean {
        late?.cancel()
        return try { host.now("save", "id" to id, "text" to text.text, "note" to note); saved = text.text; hadDraft = false; look(); loadVersions(); true } catch (e: PluginError) { said = e.message; false }
    }
    fun loadVersions() = quiet { versions = host.now("versions", "id" to id).items().map { it.fields() }.map { Version(it.long("n"), it.long("ms"), it.text("note"), it.yes("keep"), it.int("size")) } }
    fun restore(v: Version) = quiet {
        replace(host.now("restore", "id" to id, "n" to v.n, *(if (changed) arrayOf("unsaved" to text.text) else emptyArray())).fields().text("text")); saved = text.text; loadVersions(); said = "Back at version ${v.n}. What was here before is kept as a version too."
    }
    fun mark(v: Version, note: String?, keep: Boolean?) = quiet { host.now("mark", "id" to id, "n" to v.n, "note" to note, "keep" to keep); loadVersions() }
    fun textOf(v: Version): String = runCatching { host.now("version", "id" to id, "n" to v.n).fields().text("text") }.getOrDefault("")
    fun close() { late?.cancel(); if (changed) quiet { host.now("draft", "id" to id, "text" to text.text) }; quiet { host.now("edit_close", "id" to id) } }

    // ---- check and run
    /** false: there are mistakes that keep it from running */
    fun check(): Boolean {
        look(python = true); checked = true
        val bad = problems.firstOrNull { it.level == "error" }
        if (bad != null) { outcome = null; goLine(bad.line) }
        return bad == null
    }

    fun run() {
        if (running != null) return
        if (!save() || !check()) return
        job = scope.launch {
            outcome = null; output = emptyList(); tab = Tab.Result; running = "Starting"
            val log = launch { while (true) { delay(250); readOutput() } }
            try { host.now("output_clear", "plugin" to key); outcome = order.withLock { run(this) } } catch (e: PluginError) { outcome = Outcome(false, "It did not run", e.message.orEmpty()) }
            finally { log.cancel(); readOutput(); running = null; job = null }
        }
    }

    private fun readOutput() = quiet { output = host.now("output", "plugin" to key, "since" to 0).fields().let { o -> (o.all("lines") + o.all("open")).takeLast(600).map { Out(it.text("text"), it.yes("error")) } } }

    private suspend fun run(here: CoroutineScope): Outcome {
        val row = settled(host.ask("install_own", "id" to id).fields())
        row.trouble()?.let { return Outcome(false, "It cannot be turned on", it.text, it) }
        if (!row.yes("on")) return Outcome(false, "It was not turned on")
        val part = row.all("parts").firstOrNull() ?: return Outcome(false, "It has no part that does something")
        return when (part.text("kind")) {
            "script" -> {
                running = "Running"
                val end = here.async(start = CoroutineStart.UNDISPATCHED) { host.events.first { it.first == "plugin_ran" && it.second.text("key") == key }.second }
                try { host.ask("run", "key" to key); end.await().ran() } finally { end.cancel() }
            }
            "slicing-pipeline" -> trySlicing(here)
            "pages" -> Outcome(true, "The page is there", "It has a tab of its own next to the others.", page = part.text("page"))
            "resource-texture" -> host.ask("textures", "key" to key).items().map { it.fields().text("name") }.let { Outcome(it.isNotEmpty(), if (it.isEmpty()) "No pictures found" else "${it.size} textures", if (it.isEmpty()) "The folder needs png or jpg files." else it.joinToString(", ") + ". They are in the texture tool now.") }
            else -> Outcome(true, "It is on", "This kind works in the background.")
        }
    }

    private suspend fun trySlicing(here: CoroutineScope): Outcome {
        running = "Slicing the plate with it"
        // listen before it starts: a small part is done at once
        val ends = CompletableDeferred<Fields>()
        val ear = here.launch(start = CoroutineStart.UNDISPATCHED) {
            var last: Fields = emptyMap()
            host.events.first { (kind, e) ->
                if (kind == "slice" && e.text("state") == "progress") running = "Slicing the plate with it, ${e.int("percent")} %"
                if (kind == "slice" && e.text("state") in setOf("done", "error", "canceled", "empty")) last = e
                (kind == "slice_finished").also { if (it) ends.complete(last) }
            }
        }
        val e = try {
            val s = host.ask("try_start", "key" to key).fields()
            if (!s.yes("slicing")) return Outcome(false, "The slicing did not start")
            ends.await()
        } finally { ear.cancel() }
        if (e.text("state") != "done") return Outcome(false, if (e.text("state") == "canceled") "Canceled" else "The slicing ended with an error", e.sub("plugin")?.text("text") ?: e.text("text"), e.trouble("plugin"), undo = true)
        running = "Comparing"
        val r = host.ask("try_result").fields()
        r.trouble()?.let { return Outcome(false, "It could not finish the print file", it.text, it, undo = true) }
        val a = r.sub("before"); val b = r.sub("after") ?: emptyMap()
        val rows = listOf(Triple("Time", time(a?.num("time")), time(b.num("time"))), Triple("Plastic", grams(a?.num("weight")), grams(b.num("weight"))), Triple("Layers", a?.int("layers")?.toString() ?: "", b.int("layers").toString()))
        val f = r.sub("file")
        val file = if (f == null || f.int("added") + f.int("removed") == 0) "" else "${f.int("added")} lines added to the print file, ${f.int("removed")} taken out"
        val same = a != null && rows.all { it.second == it.third } && file.isEmpty()
        return Outcome(true, if (same) "Sliced, nothing changed" else "Sliced with it", if (same) "Time, plastic and print file are the same as before." else if (a == null) "The plate was not sliced before, so there is nothing to compare with." else "", numbers = rows, file = file, undo = true,
            places = f?.all("places").orEmpty().take(8).map { p -> Place(p.int("line"), p.num("height")?.let { "${round(it, 2)} mm" } ?: "", p["old"].items().map { it.toString() }, p["new"].items().map { it.toString() }) })
    }

    private suspend fun settled(first: Fields): Fields { var r = first; while (r.yes("loading")) { delay(80); r = host.ask("row", "key" to key).fields() }; return r }

    fun undoTry() { scope.launch { try { if (outcome?.changed?.isNotEmpty() == true) { host.ask("run_undo"); said = "Taken back. The settings are as before." } else { host.ask("try_undo"); said = "Taken back. The plate is sliced without it." }; outcome = null } catch (e: PluginError) { said = e.message } } }
    fun keep() { scope.launch { try { host.ask("use", "key" to key, "on" to true); outcome = outcome?.copy(undo = false); said = "It stays on for this process." } catch (e: PluginError) { said = e.message } } }
    fun openPage(id: String) = host.openPage(id)
    fun openModel() = host.openModel()
    fun stop() = quiet { host.now("stop_plugin", "key" to key); scope.launch { runCatching { host.now("cancel_slicing") } } }
}

fun Any?.numbers(): IntArray = when (this) { is IntArray -> this; is List<*> -> IntArray(size) { (this[it] as? Number)?.toInt() ?: 0 }; else -> IntArray(0) }
fun round(x: Double, digits: Int): String { var p = 1L; repeat(digits) { p *= 10 }; val n = kotlin.math.round(kotlin.math.abs(x) * p).toLong(); return (if (x < 0 && n > 0) "-" else "") + (n / p) + if (digits == 0) "" else "." + (n % p).toString().padStart(digits, '0') }
private fun time(s: Double?): String = s?.toInt()?.let { if (it >= 3600) "${it / 3600} h ${it % 3600 / 60} min" else if (it >= 60) "${it / 60} min ${it % 60} s" else "$it s" } ?: ""
private fun grams(g: Double?): String = g?.let { "${round(it, 2)} g" } ?: ""
