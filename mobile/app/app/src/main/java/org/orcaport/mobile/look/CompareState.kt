package org.orcaport.mobile.look

import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import bench.model.Compare
import bench.model.CompareRow
import bench.model.Units
import bench.platform.Lookkit
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.AppState
import org.orcaport.mobile.engine.jobj

/**
 * "Compare": asks the engine for one try after the other (Slicer::compare) and keeps what comes. The project is not touched before one is taken.
 * What is tried and what the table says is lookkit/src/compare.rs.
 */
class CompareState(private val app: AppState) {
    private var kind by mutableStateOf("quality"); private val rows = mutableStateListOf<JSONObject>(); private val chosen = mutableStateListOf<String>()
    private var running by mutableStateOf(false); private var run: Job? = null; private var answer: CompletableDeferred<JSONObject>? = null; private var plate = 0; private var error by mutableStateOf<String?>(null)
    /** the settings as Easy wants them, and what was changed by hand */
    private var facts = JSONObject()
    /** what the rows were made from: the plate, its settings and its slice. Only when all of it is the same are the results of the last time still true. */
    private var made: String? = null

    /** the page is opened: the plate as it is now */
    fun open() = app.scope.launch {
        stop(); run?.join(); plate = app.project.optInt("current_plate"); error = null
        val old = rows.toList(); val was = made; rows.clear(); facts = JSONObject(); made = null
        try {
            val p = app.engine.obj("look.presets"); val c = app.engine.obj("compare.changed")
            val v = app.engine.obj("look.values", jobj("print" to JSONArray()))
            val state = app.engine.obj("strength.values", JSONObject(Lookkit.ask("profile_keys", "{}") ?: """{"print":[],"filament":[]}"""))
            facts = jobj("presets" to p.optJSONArray("presets"), "nozzle" to p.optDouble("nozzle", 0.4), "selected" to c.optString("preset"), "changed" to c.optJSONObject("changed"), "state" to state, "choice" to state.optString("choice"))
            made = sliced()?.let { "$plate ${v.optJSONObject("#")?.optString("v")} $it" }; if (made != null && made == was) rows += old
        } catch (e: Exception) { error = e.message }
        fill()
    }
    /** the numbers of the plate as it is now; nothing when it is not sliced, or was changed since */
    private fun sliced() = app.sliceResults[plate]?.takeIf { it.optString("state") == "done" && app.look?.stillSliced == true }?.optJSONObject("cost_facts")
    private fun fill() {
        if (facts.length() == 0) return   // the engine has not said yet what the settings are: "Strong" would be made of zero walls
        val q = JSONObject(facts.toString()).put("kind", kind).put("own", JSONArray(chosen.toList())).put("ways", ways); val l = Lookkit.ask("compare", q.toString())?.let { JSONObject(it) }?.optJSONArray("list").objects()
        val was = rows.associateBy { it.optString("id") }; rows.clear()
        // the plate is sliced: how it is now need not be sliced again; what was compared already stays
        val done = sliced()
        for (r in l) rows += was[r.optString("id")]?.takeIf { it.has("facts") } ?: if (r.optBoolean("now") && done != null) r.put("state", "done").put("facts", done) else r.put("state", "waiting")
    }
    private fun set(i: Int, vararg more: Pair<String, Any?>) { if (i in rows.indices) rows[i] = JSONObject(rows[i].toString()).apply { for ((k, v) in more) put(k, v) } }

    fun act(what: String, id: String) { when (what) {
        "kind" -> { stop(); kind = id; rows.clear(); fill() }
        "pick" -> { if (id in chosen) chosen -= id else if (chosen.size < 6) chosen += id; fill() }
        "start" -> start(); "stop" -> stop()
        "use" -> use(id)
    } }
    /** "Ready by" tries the qualities here as well and stops as soon as the finest that is done in time is known */
    fun tried(of: String = "quality"): List<JSONObject> = if (kind == of) rows.toList() else emptyList()
    /** where the old color can go on this printer; compared when there is a choice */
    private val ways get() = app.purge?.optJSONObject("inside")?.let { Lookkit.ask("old_color_ways", it.toString()) }?.let { JSONArray(it) } ?: JSONArray()
    val busy get() = running
    fun find(enough: () -> Boolean) { app.scope.launch { kind = "quality"; open().join(); start(enough) } }
    private fun start(enough: () -> Boolean = { false }) {
        if (running || app.slicing) return
        running = true; run = app.scope.launch {
            try {
                for (i in rows.indices) {
                    if (enough()) break
                    if (rows[i].optString("state") == "done") continue
                    val r = rows[i]; val wait = CompletableDeferred<JSONObject>(); answer = wait; set(i, "state" to "slicing", "percent" to 0, "text" to "")
                    if (app.engine.call("compare.slice", jobj("plate" to plate, "id" to r.optString("id"), "preset" to r.optString("preset"), "values" to r.optJSONObject("values"), "drop" to (r.optJSONArray("drop") ?: JSONArray()))) != true) { set(i, "state" to "waiting"); break }
                    val e = wait.await(); set(i, "state" to e.optString("state"), "text" to e.optString("text"), "facts" to e.optJSONObject("cost_facts"))
                    // the cards of Easy show it too
                    if (r.optString("id").startsWith("strength:") && e.optString("state") == "done") e.optJSONObject("cost_facts")?.let { app.look?.sliced(r.optString("id").substringAfter(':'), it) }; if (e.optString("state") == "canceled") break
                }
            } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (e: Exception) { error = e.message } finally { running = false; answer = null; for (i in rows.indices) if (rows[i].optString("state") == "slicing") set(i, "state" to "waiting") }
        }
    }
    /** what the engine tells of the try that is sliced now */
    fun onEvent(e: JSONObject) { val i = rows.indexOfFirst { it.optString("id") == e.optString("id") }; if (e.optString("state") == "progress") { if (i >= 0 && rows[i].optString("state") == "slicing") set(i, "percent" to e.optDouble("percent", 0.0)) } else answer?.complete(e) }
    fun stop() { if (!running) return; app.scope.launch { runCatching { app.engine.call("slice.cancel") } } }
    private fun use(id: String) = app.scope.launch {
        val r = rows.firstOrNull { it.optString("id") == id } ?: return@launch; stop(); run?.join()
        // a strength is chosen as on its card, with everything that belongs to it
        try { if (id.startsWith("strength:")) app.look?.take(id.substringAfter(':')) else app.presets = app.engine.obj("compare.use", jobj("preset" to r.optString("preset"), "values" to r.optJSONObject("values"))) } catch (e: Exception) { error = e.message; return@launch }
        val was = app.sliceResults[plate] != null; app.look?.let { it.refreshValues(); it.back() }; app.toast = "${r.optString("name")} is set."
        // it was looked at sliced: so it is again, with what was taken
        if (was) app.look?.slice() ?: app.slice(plate)
    }

    val ui by derivedStateOf {
        val t = Lookkit.ask("compare", jobj("rows" to JSONArray(rows.toList()), "prices" to app.shelf.prices, "tag" to app.shelf.tag, "inches" to Units.inches).toString())?.let { JSONObject(it) } ?: JSONObject()
        Compare(kind, t.optJSONArray("rows").objects().map { r -> val b = r.optJSONObject("best"); CompareRow(r.optString("id"), r.optString("name"), r.optString("about"), r.optBoolean("now"), r.optString("state"), r.optDouble("percent", 0.0).toInt(), r.optString("text"), r.optString("time"), r.optString("time_diff"), r.optString("grams"), r.optString("grams_diff"), r.optString("cost"), r.optString("cost_diff"), Triple(b?.optBoolean("time") == true, b?.optBoolean("grams") == true, b?.optBoolean("cost") == true)) },
            t.optString("say"), running, if (kind == "own") facts.optJSONArray("presets").objects().map { it.optString("name") to it.optString("label").ifEmpty { it.optString("name") }.substringBefore(" @") } else emptyList(), chosen.toList(), error ?: if (app.slicing) "The plate is being sliced. Compare when that is done." else null, ways.length() > 1)
    }
}
