package org.orcaport.mobile.look

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import bench.model.RawKind
import bench.model.RawSetting
import bench.model.Tab
import bench.platform.Lookkit
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.AppState
import org.orcaport.mobile.engine.jobj
import org.orcaport.mobile.prepare.DeskDialog
import org.orcaport.mobile.settings.*
import org.orcaport.mobile.ui.ColorPickerDialog
import org.orcaport.mobile.settings.parseColor
import org.orcaport.mobile.ui.tr

/**
 * Every setting of the engine as a list of lines: the pages of the present settings (settings_layout.json) with the
 * values of the three presets, or those of one part of the plate. The fields, their rules and their limits stay the engine's.
 */
class ProSettings(private val app: AppState) {
    private val models = Tab.entries.associateWith { ParamsModel(app, TYPES.getValue(it)).apply { everything = true } }
    private val part = ParamsModel(app, "print").apply { everything = true }
    /** a part with values of its own: "2", or "2/1" for one body of it */
    var scope by mutableStateOf<String?>(null); private set
    var nozzle by mutableIntStateOf(0)
    private var before by mutableStateOf<Map<String, String>>(emptyMap())
    private var flags by mutableStateOf<Map<String, Boolean>>(emptyMap())
    private var special by mutableStateOf<Line?>(null)
    fun model(tab: Tab) = if (scope != null) part else models.getValue(tab)

    suspend fun reload() {
        val old = mutableMapOf<String, String>()
        for ((tab, m) in models) runCatching {
            m.reload()
            val keys = m.state?.dirty.orEmpty()
            if (keys.isNotEmpty()) app.engine.obj("look.before", jobj("type" to m.type, "keys" to JSONArray(keys.toList()))).let { j -> for (k in j.keys()) old["${tab.name}/$k"] = j.optString(k) }
        }.onFailure { app.toast = it.message }
        before = old
        app.layout?.customDefs?.let { d -> for (k in d.keys()) d.optJSONObject(k)?.takeIf { it.optString("type") == "app_bool" }?.optString("app_config")?.let { key -> if (key !in flags) flags = flags + (key to (runCatching { app.engine.call("app.get", jobj("key" to key)) }.getOrNull() != "false")) } }
    }

    suspend fun scope(id: String?) {
        if (id == null) { scope = null; part.target = null; return }
        part.target = jobj("obj" to id.substringBefore('/').toInt(), "vol" to (id.substringAfter('/', "-1").toInt()))
        runCatching { part.reload() }.onSuccess { scope = id }.onFailure { scope = null; part.target = null }
    }

    /** where a line's value lives */
    private class Line(val m: ParamsModel, val o: LayoutOption?, val at: Int, val index: Int, val words: List<Pair<String, String>>, val custom: String? = null, val flag: String? = null, val all: Boolean = false) {
        val undo get() = o?.let { if (index >= 0 && it.idx != null) "${it.key}#$at" else it.key }.orEmpty()
    }
    private class Built(val rows: List<RawSetting>, val lines: Map<String, Line>)

    private val built by derivedStateOf {
        val rows = ArrayList<RawSetting>(700); val lines = HashMap<String, Line>()
        val layout = app.layout ?: return@derivedStateOf Built(rows, lines)
        for (tab in if (scope != null) listOf(Tab.Print) else Tab.entries) {
            val m = model(tab); val st = m.state ?: continue
            for (p in visiblePages(m)) for (g in p.groups) for (l in g.lines) {
                val tool = if (tab == Tab.Printer) nozzle else 0
                val shown = rowFor(l, st, app.schema, layout, tool, "")
                // a hidden one is only for the search, which then says why
                val r = shown ?: (if (l is LayoutLine.Separator) null else rowFor(l, st, app.schema, layout, tool, "", hidden = true)) ?: continue
                val gone = if (shown != null) null else r.options.firstNotNullOfOrNull { st.why(it.key, idxOf(it, tool)) } ?: "It is hidden because of another setting."
                val page = tr(p.title); val group = tr(g.title).ifEmpty { page }
                fun put(line: Line, key: String, name: String, value: String, unit: String, kind: RawKind, help: String, old: String?, enabled: Boolean = true, none: Boolean? = null, options: List<String> = emptyList(), free: Boolean = false, word: String = "") {
                    var id = "${tab.name}/$key/$page"; while (id in lines) id += "'"
                    lines[id] = line; rows += RawSetting(tab, page, group, key, name, value, unit, kind, options, help, old, enabled && gone == null, none, free, word, id, gone, if (kind == RawKind.Choice && options.size == line.words.size) line.words.map { it.second } else emptyList())
                }
                if (r.line is LayoutLine.Custom) {
                    val key = r.line.key
                    val flag = layout.customDefs.optJSONObject(key)?.takeIf { it.optString("type") == "app_bool" }?.optString("app_config")
                    if (flag != null) put(Line(m, null, 0, -1, emptyList(), flag = flag), key, r.label, if (flags[flag] != false) "1" else "0", "", RawKind.Switch, layout.customDefs.optJSONObject(key)?.optString("tooltip").orEmpty(), null)
                    else put(Line(m, null, 0, -1, emptyList(), custom = key), key, r.label.removePrefix("widget:"), "", "", RawKind.Own, r.tooltip, if (st.isDirty(key, 0)) "" else null)
                    continue
                }
                for (o in r.options) {
                    val d = def(app.schema, layout, o) ?: continue
                    val at = idxOf(o, if (tab == Tab.Printer) nozzle else 0); val raw = st.values.opt(o.key); val vector = raw is JSONArray
                    val type = d.optString("type"); val gui = d.optString("gui_type")
                    val v = st.value(o.key, at) ?: d.optString("default")
                    val own = o.overrides.optString("label").ifEmpty { d.optString("label") }
                    val name = if (r.line is LayoutLine.Multi && r.options.size > 1 && own.isNotEmpty() && own != r.label) (if (r.label.isEmpty()) own else "${r.label}, ${own.replaceFirstChar { c -> if (own.length > 1 && own[1].isLowerCase()) c.lowercaseChar() else c }}") else r.label.ifEmpty { own }
                    val points = type in setOf("points", "point", "point3"); val whole = points && vector && o.idx == null
                    val words = if (type == "enum" || type == "enums") {
                        val all = d.optJSONArray("enum_values").strings(); val say = d.optJSONArray("enum_labels").strings().ifEmpty { all }; val may = st.enums.optJSONArray(o.key)?.strings()?.toSet()
                        all.indices.filter { may == null || all[it] in may }.map { all[it] to say.getOrElse(it) { _ -> all[it] } }
                    } else emptyList()
                    val code = (type == "string" || type == "strings") && (o.overrides.optBoolean("is_code", d.optBoolean("is_code")) || d.optBoolean("multiline") || o.overrides.optBoolean("multiline"))
                    val kind = when {
                        gui == "plugin_picker" || gui == "plugin_config" -> RawKind.Own
                        type == "bool" || type == "bools" -> RawKind.Switch
                        words.isNotEmpty() -> RawKind.Choice
                        gui == "color" || o.key.endsWith("_colour") || o.key.endsWith("_color") -> RawKind.Color
                        code -> RawKind.Code
                        points || type == "string" || type == "strings" -> RawKind.Text
                        else -> RawKind.Number
                    }
                    fun say(x: String) = when (kind) { RawKind.Switch -> if (x == "1" || x == "true") "On" else "Off"; RawKind.Choice -> words.firstOrNull { it.first == x }?.second ?: x; else -> x.lineSequence().firstOrNull().orEmpty().take(40) }
                    val side = o.overrides.optString("sidetext").ifEmpty { d.optString("sidetext") }.trim()
                    val old = if (scope != null) (if (st.isSysDiff(o.key, at)) say(models.getValue(Tab.Print).state?.value(o.key, at).orEmpty()) else null)
                        else if (st.isDirty(o.key, at)) (before["${tab.name}/${o.key}#$at"] ?: before["${tab.name}/${o.key}"])?.let(::say) ?: "" else null
                    put(Line(m, o, at, if (vector) at else -1, words, all = whole), if (vector && at > 0) "${o.key}#$at" else o.key, name,
                        when { kind == RawKind.Switch -> if (v == "1" || v == "true") "1" else "0"; kind == RawKind.Choice -> say(v); whole -> (raw as JSONArray).strings().joinToString(", "); gui.startsWith("plugin") -> (raw as? JSONArray)?.length()?.takeIf { it > 0 }?.toString() ?: ""; else -> v },
                        // "mm or %": the unit of what is typed now
                        if (v.endsWith("%")) "" else side.removeSuffix(" or %"), kind,
                        o.overrides.optString("tooltip").ifEmpty { if (r.options.size > 1) d.optString("tooltip") else r.tooltip } + st.note(o.key), old,
                        st.isEnabled(o.key, at) && !d.optBoolean("readonly"), if ((r.line as? LayoutLine.Single)?.override == true) v == "nil" || !st.values.has(o.key) else null, words.map { it.second }, side.contains(" or "), if (kind == RawKind.Choice) v else "")
                }
            }
        }
        Built(rows, lines)
    }
    val rows get() = built.rows

    // ---- the search: over the whole list, in Rust ----------------------------------------------------------------------

    private val index by derivedStateOf { JSONArray().apply { for (r in rows) put(JSONArray(listOf(r.name, r.key, "${r.tab.title} ${r.page} ${r.group}", r.help))) } }
    fun find(q: String): List<String>? = if (q.isBlank()) null else Lookkit.ask("find", jobj("q" to q, "list" to index).toString())?.let { a -> runCatching { JSONArray(a) }.getOrNull() }?.let { a -> List(a.length()) { rows.getOrNull(a.optInt(it))?.id ?: "" } }

    // ---- what one does with a line -------------------------------------------------------------------------------------

    fun set(id: String, value: String): Boolean {
        val l = built.lines[id] ?: return false; val r = rows.firstOrNull { it.id == id } ?: return false
        if (l.flag != null) { flags = flags + (l.flag to (value == "1")); app.call("app.set", jobj("key" to l.flag, "value" to if (value == "1") "true" else "false")); return true }
        val o = l.o ?: return false
        if (r.kind == RawKind.Number && !NUMBER.matches(value.removeSuffix("%").trim().removeSuffix(r.unit).trim())) return false
        val v = when (r.kind) { RawKind.Choice -> l.words.firstOrNull { it.second == value }?.first ?: return false; RawKind.Number -> value.replace(" ", "").removeSuffix(r.unit); else -> value }
        if (l.all) l.m.set(o.key, -1, JSONArray(v.split(",").map { it.trim() }.filter { it.isNotEmpty() })) else l.m.set(o.key, l.index, v)
        return true
    }
    fun reset(id: String) { built.lines[id]?.let { l -> l.m.reset(l.undo, if (scope != null) "system" else "saved") } }
    fun leave(id: String, on: Boolean) {
        val l = built.lines[id] ?: return; val o = l.o ?: return
        l.m.set(o.key, l.index, if (on) "nil" else l.m.state?.otherwise(o.key) ?: def(app.schema, app.layout ?: return, o)?.optString("default")?.split(",")?.firstOrNull()?.takeIf { it != "nil" && it.isNotEmpty() } ?: "0")
    }
    fun edit(id: String) {
        val l = built.lines[id] ?: return
        when { l.custom != null && l.custom.startsWith("widget:Modes") -> app.editing = "printer"; l.custom != null -> l.m.customEdit = l.custom; rows.firstOrNull { it.id == id }?.kind == RawKind.Code -> l.m.codeEdit = l.o!! to l.at; else -> special = l }
    }
    fun save(tab: Tab) { model(tab).saveDialog = true }

    /** the editors that need more room than a line: print code, bed shape, colors, plugins of a setting */
    @Composable
    fun Editors() {
        for (m in models.values + part) {
            val st = m.state ?: continue
            m.codeEdit?.let { (o, i) -> EditGCodeDialog(app, o.key, st.value(o.key, i) ?: "", onDismiss = { m.codeEdit = null }, onSave = { m.set(o.key, if (st.values.opt(o.key) is JSONArray) i else -1, it); m.codeEdit = null }) }
            m.customEdit?.let { key -> CustomEditor(app, m.type, key, st, onSet = { k, v -> m.set(k, -1, v) }, onDismiss = { m.customEdit = null }) }
            if (m.saveDialog) SavePresetDialog(app, m.type, onDone = { m.saveDialog = false })
        }
        special?.let { l ->
            val o = l.o ?: return@let; val st = l.m.state ?: return@let
            val d = def(app.schema, app.layout ?: return@let, o) ?: JSONObject()
            if (d.optString("gui_type").startsWith("plugin")) DeskDialog(d.optString("label"), { special = null }, { special = null }, cancelLabel = null) {
                androidx.compose.runtime.CompositionLocalProvider(LocalParams provides l.m) { Editor(o, st, app.schema, app.layout!!, l.at, Modifier.fillMaxWidth(), l.m::set, { _, _ -> }, showLabel = false) }
            } else ColorPickerDialog(parseColor(st.value(o.key, l.at) ?: ""), onDismiss = { special = null }) { special = null; l.m.set(o.key, l.index, it) }
        }
    }

    companion object {
        val TYPES = mapOf(Tab.Print to "print", Tab.Material to "filament", Tab.Printer to "printer")
        private val NUMBER = Regex("[-−]?\\d*[.,]?\\d+")
    }
}
