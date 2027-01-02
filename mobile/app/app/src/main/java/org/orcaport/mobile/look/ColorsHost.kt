package org.orcaport.mobile.look

import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import bench.model.ColorChip
import bench.model.ColorHint
import bench.model.Colors
import bench.model.SectionRow
import bench.model.Units
import bench.platform.Lookkit
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.AppState
import org.orcaport.mobile.engine.Native
import org.orcaport.mobile.engine.jobj

/** "Colors": touches and the list on one side, the engine (core/src/Sections.cpp) and the words (lookkit/src/colors.rs) on the other. */
class ColorsHost(private val app: AppState, private val st: LookState) {
    /** the one switch for it is in lookkit/src/colors.rs */
    val shown by lazy { runCatching { JSONObject(Lookkit.ask("colors", "{}") ?: "{}").optBoolean("shown") }.getOrDefault(false) }
    var open by mutableStateOf(false); private set
    private var obj by mutableIntStateOf(0)
    /** what the engine told of the sections, and of the cost */
    private var cut by mutableStateOf(JSONObject())
    private var costs by mutableStateOf(JSONObject())
    private var busy by mutableStateOf(false)
    private var angle by mutableFloatStateOf(30f)
    private var slot by mutableIntStateOf(2)
    private var tool by mutableStateOf("section")
    private var listed by mutableStateOf(false)
    private val picked = mutableStateListOf<Int>()
    /** the section that was touched last: more of the same are offered */
    private var last by mutableIntStateOf(-1)
    private var from by mutableFloatStateOf(0f)
    private var steps by mutableIntStateOf(0)
    private var word by mutableStateOf("")
    private var size by mutableFloatStateOf(10f)

    fun start() {
        obj = st.meant; open = true; busy = false; cut = JSONObject(); listed = false; picked.clear(); last = -1; steps = 0; tool = "section"; from = 0f
        // a second filament, in a color that is seen beside the first
        if (slots < 2) app.call("filaments.add") {
            val color = runCatching { JSONObject(Lookkit.ask("colors", jobj("have" to JSONArray(app.presets.optJSONArray("filaments").objects().take(1).map { it.optString("color") })).toString()) ?: "{}").optString("color") }.getOrNull().orEmpty()
            if (color.isNotEmpty()) app.call("presets.filament_color", jobj("slot" to 1, "color" to color)) { st.filamentsChanged() } else st.filamentsChanged()
        }
        slot = slot.coerceIn(1, maxOf(2, slots)); find(); count()
    }
    private val part get() = app.project.optJSONArray("objects").objects().getOrNull(obj)
    private val tall get() = part?.optJSONArray("size")?.optDouble(2, 1.0)?.toFloat() ?: 1f
    private val slots get() = app.presets.optJSONArray("filaments")?.length() ?: 1
    /** One cut at a time: while the slider moves only the newest angle is asked for, as soon as the last one is there. */
    private var asked = 0f
    private fun find() { picked.clear(); last = -1; if (busy) return; busy = true; asked = angle; app.call("colors.sections", jobj("obj" to obj, "angle" to angle.toDouble())) }
    /** the engine has cut the part */
    fun onEvent(data: JSONObject) { if (open && data.optInt("obj") == obj) { cut = data; busy = false; app.redraw(); if (asked != angle) find() } }
    private fun count() = app.call("colors.costs", jobj("plate" to st.plate)) { if (it is JSONObject) costs = it }
    private fun did(r: Any?) { if (r is JSONObject && r.has("list")) cut = r; steps++; app.call("project.state") { if (it is JSONObject) app.project = it; app.redraw() }; count() }
    /** only what looks up takes the color */
    private var upOnly by mutableStateOf(false)
    private fun take(which: List<Int>, with: Int = slot) = app.call("colors.take", jobj("sections" to JSONArray(which), "slot" to with, "up" to upOnly)) { did(it) }

    /** what the engine answers at once, beside everything else */
    private fun ask(what: String, vararg with: Pair<String, Any?>) = runCatching { JSONObject(Native.pure(what, jobj(*with).toString())).optJSONObject("ok") }.getOrNull()
    private val layer get() = st.layerHeight.coerceAtLeast(0.01f)
    /** while a height is chosen the part is seen as it would be */
    private fun showHeight() { if (tool == "height") ask("colors.show", "from" to from.toDouble(), "slot" to slot) else ask("colors.show"); app.redraw() }

    /** a finger or the mouse over the part: what it would color lights up. Returns whether something is there. */
    fun over(x: Double, y: Double): Int {
        if (!open || tool != "section" || busy || listed) return -1
        val r = ask("colors.at", "x" to x, "y" to y, "slot" to slot); app.redraw()
        return r?.optInt("n", -1) ?: -1
    }
    fun away() { if (open) { app.call("colors.lit", jobj("sections" to JSONArray(picked.toList()), "slot" to slot)); app.redraw() } }
    /** a touch: the section under it takes the color; in the list it is chosen. True: it was ours */
    fun tap(x: Double, y: Double): Boolean {
        if (!open) return false
        // for a height the finger says where it begins
        if (tool == "height") { ask("colors.at", "x" to x, "y" to y, "light" to false)?.let { from = maxOf(0f, kotlin.math.round(it.optDouble("z").toFloat() / layer) * layer); showHeight() }; return true }
        if (tool == "letters") {
            app.call("colors.letters", jobj("text" to word, "x" to x, "y" to y, "size" to size.toDouble(), "slot" to slot)) { if (it is JSONObject) did(it) }
            return true
        }
        if (tool != "section") return true
        val was = listed; listed = false; val n = over(x, y); listed = was
        if (n >= 0) { if (was) act("pick", "$n") else { last = n; take(listOf(n)) } }
        return true
    }

    fun act(what: String, about: String) { when (what) {
        "open" -> { start(); if (!st.wide && st.step != bench.model.Step.Settings) st.go(bench.model.Step.Settings) }
        "done" -> { open = false; cut = JSONObject(); app.call("colors.done") { if (it is JSONObject && it.has("objects")) app.project = it; app.redraw() } }
        "slot" -> { slot = about.toInt(); if (listed) away(); showHeight() }
        "tool" -> { tool = about; listed = false; if (tool == "height" && from <= 0f) from = kotlin.math.round(tall / 2 / layer) * layer; showHeight() }
        "top" -> upOnly = !upOnly
        "angle" -> { angle = about.toFloat(); find() }
        "word" -> word = about.take(60)
        "size" -> size = about.toFloat()
        "from" -> { from = about.toFloat(); showHeight() }
        "list" -> { listed = !listed; picked.clear(); away() }
        "pick" -> { val n = about.toInt(); if (n in picked) picked -= n else picked += n; away() }
        "alike" -> for (n in picked.toList()) like(n, "alike") { l -> for (i in l) if (i !in picked) picked += i; away() }
        "go" -> { val l = picked.toList(); picked.clear(); take(l) }
        "height" -> app.call("colors.height", jobj("obj" to obj, "from" to about.toDouble(), "slot" to slot)) { did(it) }
        "part" -> app.call("object.extruder", jobj("obj" to obj, "extruder" to slot)) { if (it is JSONObject) app.project = it; steps++; find(); count(); app.redraw() }
        "undo" -> if (steps > 0) { steps--; last = -1; app.call("colors.again") { if (it is JSONObject) cut = it; app.call("project.state") { p -> if (p is JSONObject) app.project = p; app.redraw() }; count() } }
        "clear" -> { last = -1; app.call("colors.again", jobj("clear" to true)) { did(it) } }
        "hint" -> { val w = about.split(':'); when (w[0]) {
            "height" -> app.call("colors.height", jobj("obj" to obj, "from" to w[1].toDouble(), "slot" to w[2].toInt(), "instead" to true)) { did(it) }
            "level", "alike", "letters", "hole" -> like(w[1].toInt(), w[0]) { l -> last = -1; take(l) }
        } }
        "old" -> { app.colorPlace = true; app.colorAsk = true }
        // the painter with its brushes: what is painted there is the same paint
        "brush" -> { act("done", ""); st.classic("paintcolor") }
    } }
    private fun like(n: Int, what: String, then: (List<Int>) -> Unit) = app.call("colors.like", jobj("n" to n, "what" to what)) { if (it is JSONArray) then((0 until it.length()).map { i -> it.optInt(i) }) }

    /** the slots of the printer, when it tells them: a filament that is in none of them is said */
    private val inPrinter: JSONObject? get() {
        val slots = app.units.printer?.let { app.printers.status(it).optJSONArray("slots") } ?: return null
        return jobj("filaments" to JSONArray(app.presets.optJSONArray("filaments").objects().map { jobj("type" to it.optString("type"), "color" to it.optString("color")) }), "slots" to slots, "unit" to slots.objects().firstNotNullOfOrNull { it.optString("unit").ifEmpty { null } })
    }
    val ui: Colors? by derivedStateOf {
        if (!open) return@derivedStateOf null
        val chips = app.presets.optJSONArray("filaments").objects().mapIndexed { i, f -> ColorChip(i + 1, colorOf(f.optString("color")) ?: Color.Gray, listOf(f.optString("type"), presetLabel(f.optString("label"))).filter { it.isNotBlank() }.joinToString(", ")) }
        val w = JSONObject(Lookkit.ask("colors", jobj("cut" to cut, "costs" to costs, "slot" to slot, "picked" to JSONArray(picked.toList()), "unit" to if (Units.inches) "in" else "mm", "last" to last, "angle" to angle.toDouble(), "printer" to inPrinter).toString()) ?: "{}")
        fun hint(k: String) = w.optJSONObject(k)?.let { ColorHint(it.optString("title"), it.optString("text"), it.optString("do"), it.optString("button")) }
        val top = tall; val o = part
        Colors(chips, slot, if (w.isNull("missing")) "" else w.optString("missing"), tool, upOnly, angle, w.optString("angle"), w.optString("edges"), if (w.isNull("here")) "" else w.optString("here"), busy && !cut.has("list"), w.optString("count"), w.optJSONArray("rows").objects().map { r -> val k = r.optInt("slot"); SectionRow(r.optInt("n"), r.optString("name"), r.optString("note"), chips.getOrNull((if (k > 0) k else o?.optInt("extruder", 1) ?: 1) - 1)?.color, maxOf(k, 0), r.optInt("n") in picked) }, listed,
            w.optJSONObject("cost")?.optString("title").orEmpty(), w.optJSONObject("cost")?.optString("note").orEmpty(), hint("hint"), if (listed) null else hint("more"), w.optString("go"), picked.size, steps > 0, cut.optJSONArray("list").objects().any { it.optInt("slot") != 0 } || cut.optInt("words") > 0, from, top, st.layerHeight, w.optBoolean("letters"), word, size)
    }
}

/** What a finger or the mouse is over lights up before it is taken; when the finger moves on it turns the view, and nothing is lit. */
internal fun androidx.compose.ui.Modifier.colorsUnder(app: AppState) = pointerInput(Unit) {
    awaitPointerEventScope {
        var down: androidx.compose.ui.geometry.Offset? = null; var last = 0L
        while (true) {
            val e = awaitPointerEvent(androidx.compose.ui.input.pointer.PointerEventPass.Initial); val c = app.look?.colors?.takeIf { it.open } ?: continue; val p = e.changes.firstOrNull() ?: continue
            when (e.type) {
                PointerEventType.Press -> { down = p.position; c.over(p.position.x.toDouble(), p.position.y.toDouble()) }
                PointerEventType.Move, PointerEventType.Enter -> if (p.pressed) { down?.let { if ((p.position - it).getDistance() > viewConfiguration.touchSlop) { down = null; c.away() } } }
                    else if (p.uptimeMillis - last > 40) { last = p.uptimeMillis; c.over(p.position.x.toDouble(), p.position.y.toDouble()) }
                PointerEventType.Exit -> c.away()
                else -> {}
            }
        }
    }
}
