package org.orcaport.mobile.look

import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import bench.model.Ask
import bench.model.ByRow
import bench.model.Easy
import bench.model.Finding
import bench.model.FixInfo
import bench.model.ReadyBy
import bench.model.Units
import bench.model.Use
import bench.parts.Tone
import bench.platform.Lookkit
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.AppState
import org.orcaport.mobile.engine.jobj

/**
 * What Easy has beside quality and strength: what the part is for, whether everything fits, the fold, and the last choice taken back. The rules and the
 * words are lookkit/src/purpose.rs, ready.rs, more.rs and by.rs; here the engine is asked and told.
 */
class EasyHost(private val app: AppState, private val st: LookState) {
    /** where it pulls, in the part's own directions (ready.rs); on which sides the parts can lie; what was left as it is */
    private var pull by mutableStateOf<JSONObject?>(null)
    private var ways by mutableStateOf(JSONObject())
    private val left = mutableStateListOf<String>()
    private var open by mutableStateOf(false)
    /** what stood outside of the fold when it was opened: nothing moves under the finger while it is open */
    private var outside by mutableStateOf<Set<String>>(emptySet())
    private var by by mutableStateOf(-1)
    private var byOn by mutableStateOf(false)

    // ---- the last choices, the newest at the end: each is taken back as one ------------------------------------------------
    /** [then]: the settings before it; or, when the model was changed, the number of its step in the project */
    private class Step(val name: String, val then: JSONObject?, val preset: String, val steps: Long)
    private val steps = mutableStateListOf<Step>()
    private var kept = listOf<Step>()
    /** a guided example begins: what the person chose before waits until it is over */
    fun aside() { kept = steps.toList(); steps.clear() }
    /** it is over; [stays]: with its part and its settings, so what was chosen in it can be taken back too */
    fun again(stays: Boolean) { val its = steps.toList(); steps.clear(); steps += kept; kept = emptyList(); if (stays) steps += its }
    private val taken get() = app.project.optLong("taken")
    fun remember(name: String) { if (st.profileState.has("print")) { steps += Step(name, JSONObject(st.profileState.toString()), st.preset, 0); if (steps.size > 20) steps.removeAt(0) } }
    private fun model(name: String, cmd: String, args: JSONObject, then: (JSONObject) -> Unit = {}) = app.call(cmd, args) {
        if (it is JSONObject && it.has("objects")) { app.project = it; app.redraw(); steps += Step(name, null, "", taken); then(it) }
    }
    private val last: Step? get() = steps.lastOrNull { it.then != null || it.steps == taken }
    private fun takeBack() {
        val s = last ?: return; while (steps.isNotEmpty() && steps.removeAt(steps.size - 1) !== s) Unit
        if (s.then == null) { app.projectCall("project.undo"); return }
        app.scope.launch {
            try {
                if (s.preset.isNotEmpty() && s.preset != st.preset) st.withProfile { app.presets = app.engine.obj("presets.select", jobj("type" to "print", "name" to s.preset)) }
                val now = app.engine.obj("strength.values", st.asked)
                val set = JSONObject(Lookkit.ask("profile_back", jobj("then" to s.then, "now" to now).toString()) ?: "{}")
                if (set.length() > 0) app.presets = app.engine.obj("strength.set", set)
                st.refreshValues()
            } catch (e: Exception) { app.toast = e.message }
        }
    }

    // ---- what the rules are asked ------------------------------------------------------------------------------------------
    private fun setting(key: String, what: String): String = when (val v = st.profileState.optJSONObject("print")?.optJSONObject(key)?.opt(what)) { is JSONArray -> v.optString(0); null, JSONObject.NULL -> ""; else -> v.toString() }
    private fun question(act: JSONObject? = null) = jobj("check" to st.check, "ways" to ways, "supports" to (setting("enable_support", "v") == "1"), "hold" to setting("brim_type", "v").let { it.isNotEmpty() && it !in listOf("auto_brim", "no_brim") }, "printer" to st.printerTitle,
        "for" to (JSONObject(st.profileAnswer ?: "{}").optString("for")), "part" to st.profileState.optInt("part", 1), "filaments" to JSONArray(st.profileState.optJSONArray("filaments").objects().map { it.optString("type") }), "owned" to app.shelf.owned(), "pull" to (pull ?: JSONObject.NULL), "skip" to JSONArray(left.toList()), "found" to st.found,
        "unit" to if (Units.inches) "in" else "mm").apply { if (act != null) put("act", act) }
    private fun ready(act: JSONObject? = null) = JSONObject(Lookkit.ask("ready", question(act).toString()) ?: "{}")

    /** the engine has looked at the plate again: for what is in the way it is asked how else the parts could lie */
    fun checked() {
        ways = JSONObject(); if (st.mode != bench.model.Mode.Easy) return
        val need = ready().optJSONArray("need") ?: return; if (need.length() == 0) return
        val seen = st.check; app.call("look.ways", jobj("objs" to need)) { if (it is JSONObject && st.check === seen) ways = it }
    }

    val ui: Easy by derivedStateOf {
        if (st.mode != bench.model.Mode.Easy || !Lookkit.there || !st.profileState.has("print")) return@derivedStateOf Easy(open = open)
        val p = JSONObject(st.profileAnswer ?: "{}"); val r = ready(); val sel = st.meant
        val parts = st.check.optJSONArray("parts").objects(); val objects = app.project.optJSONArray("objects").objects()
        val copies = objects.getOrNull(sel)?.optJSONArray("instances").objects().count { it.optInt("plate") == st.plate }
        val seamBy = p.optJSONArray("lines").objects().firstOrNull { it.optString("key") == "seam_position" && it.optString("state") == "on" }?.optString("by").orEmpty()
        val m = JSONObject(Lookkit.ask("more", jobj("check" to st.check, "supports" to jobj("on" to (setting("enable_support", "v") == "1"), "usual" to (setting("enable_support", "p") == "1")), "hold" to jobj("now" to setting("brim_type", "v"), "usual" to setting("brim_type", "p")),
            "seam" to jobj("now" to setting("seam_position", "v"), "usual" to setting("seam_position", "p"), "by" to seamBy), "extras" to (p.optJSONArray("extras_on")?.length() ?: 0), "copies" to copies, "parts" to parts.map { it.optInt("obj") }.distinct().size, "obj" to sel, "unit" to if (Units.inches) "in" else "mm").toString()) ?: "{}")
        val c = m.optJSONObject("copies"); val s = m.optJSONObject("seam")
        Easy(
            p.optJSONArray("uses").objects().map { Use(it.optString("id"), it.optString("name"), it.optString("line"), useIcon(it.optString("icon")), it.optBoolean("on"), it.optString("with"), it.optString("filament"), it.optBoolean("poor")) }, p.optString("use_line"),
            r.optString("title"), r.optString("line"), r.optJSONArray("items").objects().map { x -> Finding(x.optString("id"), when (x.optString("tone")) { "bad" -> Tone.Bad; "warn" -> Tone.Warn; else -> Tone.Info }, x.optString("title"), x.optString("text"), x.optJSONArray("fixes").objects().map { FixInfo(it.optString("do"), it.optString("text"), it.optBoolean("main")) }) },
            r.optString("pulls"), open, m.optString("line"), m.optBoolean("marked"), if (open) outside else (m.optJSONArray("out")?.let { l -> (0 until l.length()).map { l.optString(it) } }.orEmpty()).toSet(),
            copies, c?.optString("note").orEmpty(), c?.optInt("fit") ?: 0,
            if (setting("seam_position", "v").isEmpty()) emptyList() else s?.optJSONArray("options").objects().map { Triple(it.optString("id"), it.optString("name"), it.optBoolean("on")) }, s?.optString("note").orEmpty(), m.optString("supports"), m.optString("hold"), last?.name)
    }
    private fun useIcon(name: String) = bench.icons.Icons.let { when (name) { "bolt" -> it.Bolt; "star" -> it.Star; "hook" -> it.Hook; "sun" -> it.Sun; "thermo" -> it.Thermo; "refresh" -> it.Refresh; "hole" -> it.Hole; else -> it.Box } }

    // ---- ready by ----------------------------------------------------------------------------------------------------------
    private val h12 = (java.text.DateFormat.getTimeInstance(java.text.DateFormat.SHORT) as? java.text.SimpleDateFormat)?.toPattern()?.contains('a') == true
    private fun now() = java.util.Calendar.getInstance().let { it.get(java.util.Calendar.HOUR_OF_DAY) * 60 + it.get(java.util.Calendar.MINUTE) }
    private fun byAnswer() = JSONObject(Lookkit.ask("by", jobj("now" to now(), "by" to by, "h12" to h12, "rows" to JSONArray(if (byOn) app.compare.tried().map { jobj("id" to it.optString("id"), "name" to it.optString("name"), "state" to it.optString("state"), "percent" to it.optDouble("percent", 0.0),
        "minutes" to (it.optJSONObject("facts")?.optDouble("time", 0.0) ?: 0.0) / 60) } else emptyList<JSONObject>())).toString()) ?: "{}")
    val readyBy: ReadyBy by derivedStateOf {
        val r = byAnswer()
        ReadyBy(by.coerceAtLeast(0), h12, r.optJSONArray("rows").objects().map { ByRow(it.optString("name"), it.optString("at"), it.optBoolean("fits"), it.optString("state"), it.optDouble("percent", 0.0).toInt()) }, byOn && app.compare.busy, r.optString("say"), r.optString("note"), r.optString("take"), r.optString("name"))
    }

    fun act(what: String, about: String) { when (what) {
        "for" -> { val name = ui.uses.firstOrNull { it.id == about }?.name ?: ui.use?.name ?: "What it is for"; st.use(about, name) }
        "pull" -> { val r = ready(jobj("pull" to about, "obj" to st.meant)); pull = r.optJSONObject("pull"); left.removeAll { it.startsWith("pull:") }; checked() }
        "more" -> { if (!open) outside = ui.out; open = !open }
        // from the search: to its place in Easy
        // these are in every mode
        "go" -> if (about.startsWith("colors:")) { app.colorPlace = about == "colors:place"; app.colorAsk = true } else { st.onPlace(); st.mode(bench.model.Mode.Easy); if (!st.wide) st.go(bench.model.Step.Settings); val to = about.substringBefore(':')
            when (to) { "for" -> st.ask(Ask.WhatFor(about.substringAfter(':').ifEmpty { null })); "by" -> act("by", ""); "wrong" -> act("wrong", ""); "copies", "seam", "supports", "hold", "extra" -> if (!open) act("more", "") } }
        "back" -> takeBack()
        "copies" -> { st.mean(); model("Copies", "objects.instances", jobj("delta" to about.toInt())) }
        "fill" -> { st.mean(); model("Fill the plate", "fill_bed", JSONObject()) }
        "seam" -> if (about == "paint") { st.mean(); st.classic("seam") } else { remember("Seam"); st.setPrint("seam_position", about) }
        "wrong" -> app.doctor = true
        "by" -> { if (by < 0) by = (now() + 269) / 30 * 30 % 1440; byOn = false; st.ask(Ask.ReadyBy) }
        "by-at" -> by = about.toInt()
        "by-go" -> { byOn = true; app.compare.find { byAnswer().optString("take").isNotEmpty() } }
        "by-stop" -> app.compare.stop()
        "by-take" -> { st.ask(null); remember("Ready by"); app.compare.act("use", about) }
    } }
    fun find(q: String): List<Triple<String, String, String>> = runCatching { JSONArray(Lookkit.ask("easy_find", jobj("q" to q, "colors" to (app.purge?.optBoolean("semm") == true && (app.presets.optJSONArray("filaments")?.length() ?: 1) > 1)).toString()) ?: "[]") }.getOrNull().objects().map { Triple(it.optString("do"), it.optString("name"), it.optString("note")) }
    /** the buttons of the box; false: it is none of ours */
    fun fix(id: String): Boolean {
        val w = id.split(':'); val obj = w.getOrNull(1)?.toIntOrNull() ?: 0
        when (w[0]) {
            "leave" -> left += id.removePrefix("leave:")
            "lay" -> model("Turn it", "look.lay", jobj("obj" to obj, "to" to JSONArray(w[2].split(',').map { it.toDouble() })))
            "halve" -> model("Cut in two", "look.halve", jobj("obj" to obj)) { app.toast = when (it.optInt("pins")) { 0 -> "Cut in two. There was no room for pins: glue the halves."; 1 -> "Cut in two, with a pin that holds the halves together."; else -> "Cut in two, with ${it.optInt("pins")} pins that hold the halves together." } }
            "fit" -> { st.select("$obj"); model("Make it fit", "object.scale_to_fit", JSONObject()) }
            "shrink" -> { val v = (w.getOrNull(2)?.toDoubleOrNull() ?: return false); st.select("$obj"); model("Make it smaller", "look.scale", jobj("obj" to obj, "percent" to v)) }
            "filament" -> { val slot = w[1].toInt(); if (slot == 0) { st.ask(Ask.PickMaterial("", 0)); return true }; model("Filament", "look.filament", jobj("plate" to st.plate, "slot" to slot)) { st.refreshValues() } }
            "spool" -> app.shelf.act("hang", w[1], "${st.profileState.optInt("part", 1)}")
            "supports" -> st.supports(w[1] == "on")   // (remembers it itself)
            "hold" -> { remember("Hold on the plate"); st.setPrint("brim_type", "outer_only") }
            else -> return false
        }
        return true
    }
}
