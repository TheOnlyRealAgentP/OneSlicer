package org.orcaport.mobile.examples

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.io.File
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.AppState
import org.orcaport.mobile.MainTab
import org.orcaport.mobile.engine.jobj
import org.orcaport.mobile.ui.tr

data class ExampleStep(val target: String, val title: String, val text: String, val waits: Boolean)
/** a size the card asks for, and a word it asks for; [step]: the step of the design that holds the word */
data class Size(val name: String, val label: String, val value: Double, val min: Double, val max: Double, val unit: String)
data class Words(val step: Int, val label: String, val value: String, val max: Int)
data class Shelved(val id: String, val name: String, val line: String, val picture: String, val colors: Int, val design: String, val sizes: List<Size>, val texts: List<Words>, /** something is made here from a picture, a text or numbers */ val maker: Boolean = false, val favorite: Boolean = false, /** a maker the person made */ val own: Boolean = false)
data class Shelf(val groups: List<Pair<String, String>>, val objects: List<Shelved>, val all: Int)
data class Example(val picture: String, val id: String, val name: String, val line: String, val minutes: Int, val steps: List<ExampleStep>, val learned: String, val next: String)

/** The example the guide is in: its step (the number of steps: the last word) and what things were like when the step began. */
data class Running(val example: Example, val step: Int, val keep: JSONObject, val start: JSONObject)

private fun JSONArray?.all(): List<JSONObject> = if (this == null) emptyList() else List(length()) { getJSONObject(it) }

/**
 * The guided examples. What there is, what each step needs and what has to be done to give everything back is decided in
 * Rust (src/examples); this asks, runs the commands it answers with, and remembers on this device what was finished.
 */
class Examples(private val app: AppState) {
    var list by mutableStateOf<List<Example>>(emptyList()); private set
    var running by mutableStateOf<Running?>(null); private set
    var done by mutableStateOf<Set<String>>(emptySet()); private set
    /** the line on the empty plate: gone for good once an example was opened or the line closed */
    var invite by mutableStateOf(false); private set
    var folded by mutableStateOf(false); private set
    private var keys = JSONArray()
    private var busy = false
    /** parts put on the plate from here: that they have settings of their own is nothing to tell */
    val ours = mutableSetOf<String>()
    private val prefs get() = app.appContext?.getSharedPreferences("examples", Context.MODE_PRIVATE)

    fun load() {
        if (list.isNotEmpty() || !app.ready) return
        done = prefs?.getStringSet("done", emptySet()).orEmpty()
        invite = prefs?.getBoolean("seen", false) == false
        folded = prefs?.getBoolean("folded", false) == true
        learning = prefs?.getBoolean("learning", false) == true
        favorites = kept("favorites"); recent = kept("recent")
        app.scope.launch { loadOwn() }
        app.call("examples.ask", jobj("op" to "list")) { r ->
            if (r !is JSONObject) return@call
            keys = r.optJSONArray("keys") ?: JSONArray()
            list = r.getJSONArray("examples").all().map { e ->
                Example(if (e.isNull("picture")) "" else e.getString("picture"), e.getString("id"), e.getString("name"), e.getString("line"), e.getInt("minutes"),
                    e.getJSONArray("steps").all().map { s -> ExampleStep(s.getString("target"), s.getString("title"), s.getString("text"), s.getBoolean("waits")) },
                    e.getString("learned"), e.getString("next"))
            }
            giveBackSettings()
            look()
        }
    }

    var shelf by mutableStateOf(Shelf(emptyList(), emptyList(), 0)); private set
    var group by mutableStateOf(""); private set
    var search by mutableStateOf(""); private set

    fun look(inGroup: String = group, words: String = search) {
        group = inGroup; search = words
        app.call("examples.ask", jobj("op" to "shelf", "group" to inGroup, "search" to words, "own" to own, "favorites" to JSONArray(favorites), "recent" to JSONArray(recent))) { r ->
            if (r !is JSONObject || group != inGroup || search != words) return@call
            shelf = Shelf(r.getJSONArray("groups").all().map { it.getString("id") to it.getString("name") },
                r.getJSONArray("objects").all().map { o -> Shelved(o.getString("id"), o.getString("name"), o.getString("line"), if (o.isNull("picture")) "" else o.getString("picture"), o.optInt("colors", 1),
                    if (o.isNull("design")) "" else o.getString("design"),
                    o.optJSONArray("sizes").all().map { z -> Size(z.getString("name"), z.getString("label"), z.getDouble("value"), z.getDouble("min"), z.getDouble("max"), z.optString("unit", "mm")) },
                    o.optJSONArray("texts").all().map { t -> Words(t.getInt("step"), t.getString("label"), t.getString("value"), t.getInt("max")) }, o.optBoolean("maker"), o.optBoolean("favorite"), o.optBoolean("own")) },
                r.getInt("all"))
        }
    }

    // ---- what is the person's own: favorites, what was used last, makers they made. All of it stays on this device ----
    var favorites: List<String> = emptyList(); private set
    private var recent: List<String> = emptyList()
    private var own = JSONArray()
    private fun kept(key: String) = runCatching { JSONArray(prefs?.getString(key, "[]")).let { a -> List(a.length()) { a.getString(it) } } }.getOrDefault(emptyList())
    private fun keep(key: String, list: List<String>) { prefs?.edit()?.putString(key, JSONArray(list).toString())?.apply() }
    fun favorite(id: String) { favorites = if (id in favorites) favorites - id else favorites + id; keep("favorites", favorites); look() }
    fun used(id: String) { recent = (listOf(id) + (recent - id)).take(12); keep("recent", recent); look() }
    /** one of what is shown, found by its name */
    fun surprise() { shelf.objects.randomOrNull()?.let { look(words = it.name) } }

    private val ownFolder get() = app.appContext?.let { File(it.filesDir, "makers").apply { mkdirs() } }
    private fun ownFile(id: String) = ownFolder?.let { File(it, "$id.json") }?.takeIf { id.matches(Regex("[a-z0-9_]{1,40}")) }
    private suspend fun cad(command: JSONObject) = app.engine.pure("cad.call", command)
    private suspend fun loadOwn() {
        for (f in ownFolder?.listFiles().orEmpty().filter { it.extension == "json" && it.length() < 2_000_000 }.sortedBy { it.name }) runCatching { cad(jobj("do" to "make_own", "data" to f.readText())) }
        listOwn()
    }
    private suspend fun listOwn() {
        val list = runCatching { cad(jobj("do" to "make_list")) as? JSONArray }.getOrNull() ?: return
        for (i in 0 until list.length()) { val m = list.getJSONObject(i); if (m.optBoolean("own")) picture(m.getString("id"))?.let { m.put("picture", it) } }
        own = list; look()
    }
    /** the card of a maker of one's own, drawn from what it makes and kept beside its file */
    private suspend fun picture(id: String): String? {
        val file = ownFile(id)?.let { File(it.path.removeSuffix(".json") + ".png") } ?: return null
        if (!file.exists()) runCatching { file.writeBytes(java.util.Base64.getDecoder().decode((cad(jobj("do" to "make_card", "id" to id)) as JSONObject).getString("png"))) }
        return file.takeIf { it.length() > 0 }?.path
    }
    /** a maker file somebody gave them */
    fun addOwn() = app.openDocument(arrayOf("application/json", "*/*")) { uri ->
        app.scope.launch {
            val ctx = app.appContext ?: return@launch
            var copy: File? = null
            try {
                copy = File(app.copyToCache(ctx, uri))
                if (copy.length() > 2_000_000) { app.toast = tr("This is no maker file."); return@launch }
                val data = copy.readText()
                val id = (cad(jobj("do" to "make_own", "data" to data)) as JSONObject).getString("id")
                ownFile(id)?.writeText(data)
                listOwn(); look("maker", "")
            } catch (e: Exception) { app.toast = e.message }
            finally { copy?.delete() }
        }
    }
    fun removeOwn(id: String) = app.scope.launch { runCatching { cad(jobj("do" to "make_forget", "id" to id)) }; ownFile(id)?.let { it.delete(); File(it.path.removeSuffix(".json") + ".png").delete() }; listOwn() }
    fun shareOwn(id: String, name: String) { ownFile(id)?.takeIf { it.exists() }?.let { app.shareText(name.filter { it.isLetterOrDigit() || it in " -_" }.ifBlank { "maker" } + ".json", it.readText()) } }

    /** "Make this a maker": what of the open design could stay open; nothing while it is not asked for */
    var candidates by mutableStateOf<List<JSONObject>?>(null); private set
    /** what was typed and ticked there: it stays when the button is pressed again */
    var ownName by mutableStateOf("")
    val ownTyped = androidx.compose.runtime.mutableStateMapOf<String, String>()
    val ownOpen = androidx.compose.runtime.mutableStateMapOf<String, Boolean>()
    fun askOwn() = app.scope.launch {
        try {
            val a = cad(jobj("do" to "make_candidates")) as JSONArray
            if (a.length() == 0) app.toast = tr("Open a design in the design tool first, with at least one size or text.") else List(a.length()) { a.getJSONObject(it) }.let { now -> if (now.toString() != candidates?.toString()) candidates = now }
        } catch (e: Exception) { app.toast = e.message }
    }
    fun noOwn() { candidates = null; ownName = ""; ownTyped.clear(); ownOpen.clear() }
    fun makeOwn(name: String, picks: List<JSONObject>) = app.scope.launch {
        try {
            val a = cad(jobj("do" to "make_from_design", "name" to name, "picks" to JSONArray(picks))) as JSONObject
            ownFile(a.getString("id"))?.writeText(a.getString("file"))
            ownFile(a.getString("id"))?.let { File(it.path.removeSuffix(".json") + ".png").delete() }
            noOwn()
            listOwn(); look("maker", "")
        } catch (e: Exception) { app.toast = e.message }
    }

    /** what the design tool makes the object from with the card's values; null and a message when they will not do */
    private suspend fun made(id: String, sizes: Map<String, Double>, texts: Map<String, String>): JSONObject =
        app.engine.call("examples.ask", jobj("op" to "make", "id" to id, "sizes" to JSONObject(sizes), "texts" to JSONObject(texts))) as JSONObject

    /** "Print it": the object on a free plate, ready. Its settings are on the object alone. */
    fun print(id: String, sizes: Map<String, Double> = emptyMap(), texts: Map<String, String> = emptyMap()) = app.scope.launch {
        val ctx = app.appContext ?: return@launch
        if (busy) return@launch
        busy = true
        try {
            closeInvite()
            giveBack()
            val project = app.engine.call("project.state") as JSONObject
            val folder = File(ctx.cacheDir, "examples").apply { mkdirs() }
            val question = jobj("op" to "place", "id" to id, "folder" to folder.absolutePath, "objects" to (project.optJSONArray("objects")?.length() ?: 0))
            if (sizes.isNotEmpty() || texts.isNotEmpty()) {
                val m = made(id, sizes, texts)
                if (m.getBoolean("changed")) {
                    val stl = File(folder, "made.stl")
                    app.engine.call("examples.build", jobj("about" to m.getJSONObject("about"), "stl" to stl.absolutePath))
                    question.put("model", stl.absolutePath)
                }
            }
            val a = app.engine.call("examples.ask", question) as JSONObject
            app.look?.go(bench.model.Step.Model) ?: run { app.tab = MainTab.Prepare }
            shelf.objects.firstOrNull { it.id == id }?.let { ours += it.name }
            run(a.getJSONArray("commands"))
        } catch (e: Exception) { app.toast = e.message }
        busy = false
    }

    /** "Change it": the design opens in the design tool with its steps, with the card's values */
    fun change(id: String, sizes: Map<String, Double>, texts: Map<String, String>) = app.scope.launch {
        if (busy) return@launch
        busy = true
        try {
            closeInvite()
            // the example about changing a design waits for exactly this
            if (running?.example?.id != "change") giveBack()
            app.look?.openObject(made(id, sizes, texts).getJSONObject("about"))
        } catch (e: Exception) { app.toast = e.message }
        busy = false
    }

    fun fold(on: Boolean) { folded = on; prefs?.edit()?.putBoolean("folded", on)?.apply() }
    /** on a phone one of the two halves is open: the guides, else the useful objects; the last choice stays */
    var learning by mutableStateOf(false); private set
    fun side(learn: Boolean) { learning = learn; prefs?.edit()?.putBoolean("learning", learn)?.apply() }
    fun closeInvite() { invite = false; prefs?.edit()?.putBoolean("seen", true)?.apply() }

    private suspend fun settings(): JSONObject {
        val r = app.engine.call("look.doctor", jobj("keys" to jobj("print" to keys))) as JSONObject
        return r.getJSONObject("values")
    }

    private suspend fun run(commands: JSONArray) {
        for (i in 0 until commands.length()) {
            val c = commands.getJSONArray(i)
            val r = app.engine.call(c.getString(0), c.getJSONObject(1))
            if (r is JSONObject && r.has("objects")) app.project = r
        }
        val p = app.engine.call("project.state")
        if (p is JSONObject) app.project = p
        app.look?.readAgain()
        app.redraw()
    }

    /** puts the example on a free plate; [guided]: and leads through it */
    fun open(id: String, guided: Boolean) = app.scope.launch {
        val ctx = app.appContext ?: return@launch
        val example = list.firstOrNull { it.id == id } ?: return@launch
        if (busy) return@launch
        busy = true
        try {
            closeInvite()
            giveBack()
            val project = app.engine.call("project.state") as JSONObject
            val folder = File(ctx.cacheDir, "examples").apply { mkdirs() }
            val a = app.engine.call("examples.ask", jobj("op" to "open", "id" to id, "folder" to folder.absolutePath, "guided" to guided,
                "plates" to (project.optJSONArray("plates")?.length() ?: 1), "plate" to project.optInt("current_plate"), "objects" to (project.optJSONArray("objects") ?: JSONArray()), "project" to project.optString("project"), "settings" to settings())) as JSONObject
            val keep = a.getJSONObject("keep")
            // "Choose Strong" sets more than the one setting the step is about: what was chosen and set before it is given back with all of it
            if (guided) keep.put("strengths", strengths())
            if (guided) prefs?.edit()?.putString("keep", keep.toString())?.apply()
            app.look?.go(bench.model.Step.Model) ?: run { app.tab = MainTab.Prepare }
            run(a.getJSONArray("commands"))
            org.orcaport.mobile.engine.Native.vpView("bench"); org.orcaport.mobile.engine.Native.vpZoomTo("plate"); app.redraw()
            if (guided) { app.look?.easy?.aside(); running = Running(example, 0, keep, state()) }
        } catch (e: Exception) { app.toast = e.message }
        busy = false
    }

    /** ends the guide and gives back the plate and the settings as they were */
    fun leave() = app.scope.launch {
        if (busy) return@launch
        busy = true
        try { giveBack() } catch (e: Exception) { app.toast = e.message }
        busy = false
    }

    /** ends the guide, the part and its settings stay */
    fun keepIt() { running = null; app.look?.easy?.again(true); prefs?.edit()?.remove("keep")?.apply() }

    /** strength, extras and how supports come off, with every setting they can change */
    private suspend fun strengths() = app.engine.obj("strength.values", JSONObject(bench.platform.Lookkit.ask("profile_keys", "{}") ?: """{"print":[],"filament":[]}"""))
    private suspend fun giveBackStrengths(keep: JSONObject) {
        val d = JSONObject(bench.platform.Lookkit.ask("profile_back", jobj("then" to (keep.optJSONObject("strengths") ?: return), "now" to strengths()).toString()) ?: return)
        if (d.length() > 0) app.presets = app.engine.obj("strength.set", d)   // the answer tells the screen to read the strength again
    }

    private suspend fun giveBack() {
        val r = running ?: return
        running = null
        val project = app.engine.call("project.state") as JSONObject
        val a = app.engine.call("examples.ask", jobj("op" to "leave", "keep" to r.keep, "plates" to (project.optJSONArray("plates")?.length() ?: 1), "objects" to (project.optJSONArray("objects") ?: JSONArray()), "project" to project.optString("project"), "settings" to settings())) as JSONObject
        app.look?.go(bench.model.Step.Model) ?: run { app.tab = MainTab.Prepare }
        run(a.getJSONArray("commands"))
        giveBackStrengths(r.keep)   // after them: with the vase still on, the engine asks about its values
        app.look?.easy?.again(false)
        // nothing the example was warned about concerns the person's plate
        app.sliceWarnings.clear()
        // back to the person's plate: the eye was on the example's, which is gone
        org.orcaport.mobile.engine.Native.vpView("bench"); org.orcaport.mobile.engine.Native.vpZoomTo("plate"); app.redraw()
        prefs?.edit()?.remove("keep")?.apply()
    }

    /** the app ended in the middle of an example: the project is as it was saved, the settings go back */
    private fun giveBackSettings() = app.scope.launch {
        val kept = prefs?.getString("keep", null) ?: return@launch
        runCatching {
            val keep = JSONObject(kept)
            val a = app.engine.call("examples.ask", jobj("op" to "leave", "keep" to keep, "plates" to 0, "settings" to settings())) as JSONObject
            val commands = a.getJSONArray("commands")
            run(JSONArray((0 until commands.length()).map { commands.getJSONArray(it) }.filter { it.getString(0) == "config.set" }))
            giveBackStrengths(keep)
        }.onFailure { android.util.Log.w("examples", "the settings from before the example did not come back: ${it.message}") }
        prefs?.edit()?.remove("keep")?.apply()
    }

    private suspend fun state(): JSONObject {
        val check = app.engine.call("look.check") as? JSONObject
        val height = check?.optJSONArray("parts").all().maxOfOrNull { it.optDouble("height") } ?: 0.0
        val plate = app.project.optInt("current_plate")
        val here = app.project.optJSONArray("objects").all().filter { o -> o.optJSONArray("instances").all().any { it.optInt("plate", -1) == plate } }
        val changes = (app.engine.call("examples.marks") as JSONObject).optInt("changes")
        return jobj("sliced" to (app.canExport && !app.project.optBoolean("only_gcode")), "slices" to app.slices, "saves" to app.saves, "height" to height, "settings" to settings(), "changes" to changes,
            "varied" to here.any { it.optBoolean("variable_layer_height") }, "parts" to here.sumOf { o -> o.optJSONArray("instances").all().count { it.optInt("plate", -1) == plate } },
            "outside" to (check?.optJSONArray("parts").all().any { it.optBoolean("outside") }),
            "designing" to (app.look?.designing == true))
    }

    /** something changed: is the step done? */
    suspend fun check() {
        val r = running ?: return
        val step = r.example.steps.getOrNull(r.step) ?: return
        if (!step.waits || busy) return
        runCatching {
            val now = state()
            val a = app.engine.call("examples.ask", jobj("op" to "check", "id" to r.example.id, "step" to r.step, "start" to r.start, "now" to now)) as JSONObject
            if (a.optBoolean("done") && running === r) advance(now)
        }
    }

    private fun advance(now: JSONObject) {
        val r = running ?: return
        running = r.copy(step = r.step + 1, start = now)
        if (r.step + 1 == r.example.steps.size) {
            done = done + r.example.id
            prefs?.edit()?.putStringSet("done", done)?.apply()
        }
    }

    fun next() = app.scope.launch { if (running != null) runCatching { advance(state()) } }
    fun back() = app.scope.launch { val r = running ?: return@launch; if (r.step > 0) runCatching { running = r.copy(step = r.step - 1, start = state()) } }

    /** the Models tab, where the examples are */
    fun show(learn: Boolean? = null) {
        learn?.let(::side)
        app.look?.classic("sites") ?: run { app.tab = MainTab.Models }; folded = false
        // on a phone the page is named after what is asked for
        if (app.single != null) app.single = "Useful objects and examples"
    }
    fun aside() { folded = true }
}
