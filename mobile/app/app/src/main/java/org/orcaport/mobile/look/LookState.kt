package org.orcaport.mobile.look

import org.orcaport.mobile.ui.wikiPage
import org.orcaport.mobile.card.saveToCard
import org.orcaport.mobile.prepare.oldColor
import org.orcaport.mobile.prepare.loadPurge
import android.content.Context
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import bench.model.Reach
import bench.model.*
import bench.parts.LineKind
import bench.parts.Tone
import bench.platform.Lookkit
import bench.scene.Eye
import bench.scene.P3
import bench.theme.Light
import bench.theme.Look
import bench.theme.Palette
import kotlin.math.roundToInt
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.AppState
import org.orcaport.mobile.MainTab
import org.orcaport.mobile.engine.Native
import org.orcaport.mobile.engine.jobj
import org.orcaport.mobile.settings.strings

internal fun JSONArray?.objects(): List<JSONObject> = if (this == null) emptyList() else List(length()) { optJSONObject(it) ?: JSONObject() }
internal fun JSONArray?.floats(): List<Float> = if (this == null) emptyList() else List(length()) { optDouble(it, 0.0).toFloat() }
internal fun colorOf(s: String?): Color? = s?.removePrefix("#")?.take(6)?.toLongOrNull(16)?.takeIf { s.length >= 7 }?.let { Color(0xFF000000L or it) }

/** libvgcode's numbers for kinds of lines, with our names for them and the scheme's color of each. */
internal class Role(val number: Int, val id: String, val name: String, val color: (Palette) -> Color)
internal val ROLES = listOf(
    Role(2, "outer", "Outer wall") { it.pathOuter }, Role(1, "inner", "Inner walls") { it.pathInner }, Role(9, "gap", "Gap fill") { it.pathGap }, Role(5, "solid", "Solid infill") { it.pathSolid }, Role(6, "top", "Upper surface") { it.pathTop },
    Role(15, "bottom", "Lower surface") { it.pathTop }, Role(7, "ironing", "Ironing") { it.pathIroning }, Role(4, "infill", "Infill") { it.pathInfill }, Role(8, "bridge", "Bridges") { it.pathBridge }, Role(16, "innerbridge", "Bridges inside") { it.pathBridge },
    Role(3, "overhang", "Overhangs") { it.pathOverhang }, Role(11, "support", "Supports") { it.pathSupport }, Role(12, "supportface", "Under the part") { it.pathSupportFace }, Role(18, "supporttransition", "Support layers") { it.pathSupport },
    Role(17, "brim", "Brim") { it.pathBrim }, Role(10, "skirt", "Skirt") { it.pathBrim }, Role(13, "tower", "Purge tower") { it.pathTower }, Role(14, "custom", "Start and end") { it.pathTower }, Role(19, "mixed", "Mixed") { it.pathTower },
)

/** the temperature that belongs to each surface of the plate */

/** The engine writes " (modified)" before the name of a changed preset. The screens have a mark for that. */
fun presetLabel(label: String) = if (label.startsWith(" (") && ')' in label) label.substringAfter(')').trim().ifEmpty { label } else label

/** between two looks of one's own where they are kept */
private const val APART = "\u001d"

/** What the new screens show, made from what the engine says; and what they ask for, turned into engine commands. */
class LookState(val app: AppState) : Actions {
    private val prefs = (app.appContext!!).getSharedPreferences("look", Context.MODE_PRIVATE)
    var look by mutableStateOf(Look(prefs.getString("scheme", "graphite")!!, runCatching { Light.valueOf(prefs.getString("light", "Dark")!!) }.getOrDefault(Light.Dark), Color(prefs.getInt("own", 0xFFE05297.toInt())), prefs.getBoolean("left", false), prefs.getBoolean("still", false), prefs.getBoolean("dense", false),
        prefs.getString("night", "")!!, prefs.getInt("dawn", 7), prefs.getInt("dusk", 19), prefs.getString("looks", "")!!.split(APART).filter { it.isNotBlank() })); private set
    var mode by mutableStateOf(runCatching { Mode.valueOf(prefs.getString("mode", "Easy")!!) }.getOrDefault(Mode.Easy)); private set
    var step by mutableStateOf(Step.Model); private set
    var page by mutableStateOf(Page.Path); private set
    var tool by mutableStateOf<String?>(null); private set
    var question by mutableStateOf<Ask?>(null); private set
    private var group by mutableStateOf("layers")
    private var openKey by mutableStateOf<String?>("layer_height")
    private var sheetLarge by mutableStateOf(false)
    /** engine answers: values against the preset, presets of the printer, the check, the selection */
    private var values by mutableStateOf(JSONObject())
    private var presets by mutableStateOf(JSONObject())
    internal var check by mutableStateOf(JSONObject()); private set
    private var info by mutableStateOf(JSONObject())
    private var printers by mutableStateOf<List<Printer>>(emptyList())
    private var materials by mutableStateOf<List<Material>>(emptyList())
    private var proportions by mutableStateOf(true)
    var palette by mutableStateOf<Palette?>(null)
    var eye by mutableStateOf<Eye?>(null)
    /** the part of the 3D view nothing lies over */
    var free = androidx.compose.ui.geometry.Rect.Zero
    var box by mutableStateOf<Pair<P3, P3>?>(null)
    private var layer by mutableIntStateOf(0)
    private var lowLayer by mutableIntStateOf(1)
    private var move by mutableStateOf(1f)

    // ---- the design tool: src/cadkit through DesignHost ------------------------------------------------------------------
    val design = DesignHost(app, this)
    // (a page of the present screens that was opened alone, as "Find a model" on a phone, would stay on top of it)
    fun showDesign() { question = null; if (app.classic && app.single != null) app.leaveClassic(); if (page != Page.Design) { page = Page.Design; design.enter() } }
    // the ticket is taken the moment the file is chosen: a tap on "New part" right after that may be faster than anything here
    fun openForDesign() = app.openDocument(arrayOf("*/*")) { uri -> app.openInDesign(uri, design.ticket()) }
    override fun design(what: String, about: String) = design.act(what, about)
    fun openObject(about: JSONObject) { design.openObject(about) }
    val designing get() = page == Page.Design

    // ---- the makers: src/makers through MakerHost ------------------------------------------------------------------------
    val maker = MakerHost(app, this)
    fun showMaker() { question = null; if (app.classic && app.single != null) app.leaveClassic(); if (page == Page.Design) design.leave(); page = Page.Make }
    override fun make(what: String, about: String) = maker.act(what, about)
    /** a page with a 3D view of its own instead of the plate */
    val ownView get() = page == Page.Design || page == Page.Make
    private fun leaveView() { if (page == Page.Design) design.leave(); if (page == Page.Make) maker.leave() }
    /** settings were written past the screens (an example was opened or left): read them again */
    fun readAgain() { refreshValues(); app.scope.launch { pro.reload() } }
    override fun answer(what: String) { if (!design.answer(what, question)) question = null }

    // ---- Pro: every setting, the search over them, parts with values of their own -----------------------------------------
    val pro = ProSettings(app)
    private var rawTab by mutableStateOf(bench.model.Tab.Print)
    private var rawPage by mutableStateOf("")
    private var rawSlot by mutableIntStateOf(0)
    private var search by mutableStateOf("")
    private var onlyChanged by mutableStateOf(false)
    private var lit by mutableStateOf<String?>(null)
    private val hits by derivedStateOf { pro.find(search) }
    var searching by mutableStateOf(false)
    var onPlace: () -> Unit = {}
    val needsAll get() = searching || mode == Mode.Pro && !wide || page == Page.Command
    var menuAt by mutableStateOf<Pair<Float, Float>?>(null)
    private val scopes by derivedStateOf {
        app.project.optJSONArray("objects").objects().flatMapIndexed { i, o ->
            fun own(x: JSONObject) = (x.optInt("settings") - 1).coerceAtLeast(0)
            listOf(bench.model.Scope("$i", partName(o), own(o))) + o.optJSONArray("volumes").objects().takeIf { it.size > 1 }.orEmpty().mapIndexed { k, v -> bench.model.Scope("$i/$k", v.optString("name"), own(v), true) }
        }
    }
    /** the part somebody looked at is gone or another one took its number: back to the whole print */
    private var scopeName = ""
    suspend fun keepScope() { val id = pro.scope ?: return; val x = scopes.firstOrNull { it.id == id }; pro.scope(if (x?.name == scopeName) id else null) }
    var colorSlot by mutableStateOf<Int?>(null)
    override fun filament(what: String, index: Int) { when (what) { "color" -> colorSlot = index; "add" -> app.call("filaments.add") { filamentsChanged() }; "remove" -> app.call("filaments.delete") { filamentsChanged() } } }
    internal fun filamentsChanged() { app.call("presets.state") { if (it is JSONObject) app.presets = it }; app.call("project.state") { if (it is JSONObject) app.project = it; app.redraw() } }
    override fun slice(all: Boolean) { go(Step.Preview); app.slice(if (all) -1 else plate) }
    /** the printer of the Device page a print would go to */
    private val ownPrinter: String? get() = app.printers.known.let { l -> l.firstOrNull { it.optString("id") == app.printers.current } ?: l.firstOrNull() }?.let { org.orcaport.mobile.printers.title(app.printers, it).ifBlank { "Printer" } }
    /**
     * Never starts a print by itself. A print host has its dialog; the owner's own printers have the panel of the Device page,
     * which proposes the filaments and asks about the plate; without any printer the file is saved.
     */
    override fun print() {
        when {
            app.device.optString("url").isNotBlank() -> app.sendGcode()
            app.printers.known.isNotEmpty() -> { classic("device"); app.sendGcode() }
            else -> app.exportGcode()
        }
    }
    override fun rawTab(tab: bench.model.Tab) { rawTab = tab; rawPage = ""; lit = null }
    override fun rawPage(page: String) { rawPage = page; lit = null }
    override fun search(text: String) { search = text; lit = null }
    override fun onlyChanged(on: Boolean) { onlyChanged = on; lit = null }
    override fun setRaw(id: String, value: String) = pro.set(id, value)
    override fun resetRaw(id: String) = pro.reset(id)
    override fun leaveRaw(id: String, on: Boolean) = pro.leave(id, on)
    override fun editRaw(id: String) = pro.edit(id)
    override fun showRaw(id: String) { val r = pro.rows.firstOrNull { it.id == id } ?: return
        if (wide) { if (mode != Mode.Pro) mode(Mode.Pro); page = Page.Path; onPlace(); app.tab = MainTab.Prepare; app.objectsMode = false; app.jumpOption = jobj("type" to ProSettings.TYPES.getValue(r.tab), "key" to r.key.substringBefore('#')); if (r.tab != bench.model.Tab.Print) app.editing = ProSettings.TYPES.getValue(r.tab); return }
        if (mode != Mode.Pro) mode(Mode.Pro); go(Step.Settings); search = ""; onlyChanged = false; rawTab = r.tab; rawPage = r.page; lit = id }
    override fun rawSlot(index: Int) { val f = app.presets.optJSONArray("filaments").objects().getOrNull(index) ?: return; rawSlot = index; lit = null; app.call("presets.select", jobj("type" to "filament", "name" to f.optString("name"))) { app.scope.launch { pro.reload() } } }
    override fun rawNozzle(index: Int) { pro.nozzle = index }
    override fun scope(id: String?) { scopeName = scopes.firstOrNull { it.id == id }?.name.orEmpty(); app.scope.launch { pro.scope(id); search = ""; onlyChanged = false; rawPage = ""; if (id != null) go(Step.Settings) } }
    override fun choosePreset(id: String) = quality(id)
    /** the parts of a plate in another order; which one is worked out in Rust (lookkit/src/order.rs) */
    fun order(by: String, plate: Int) {
        val list = JSONArray(); for (o in app.project.optJSONArray("objects").objects()) list.put(jobj("name" to o.optString("name"), "extruder" to o.optInt("extruder"), "size" to o.optJSONArray("size"), "plate" to (o.optJSONArray("instances").objects().firstOrNull()?.optInt("plate", -1) ?: -1)))
        val order = Lookkit.ask("order", jobj("by" to by, "plate" to plate, "objects" to list).toString()) ?: return
        app.projectCall("look.reorder", jobj("order" to JSONArray(order)))
    }
    override fun calibrate(id: String) { go(Step.Model); app.calibration = id }

    // ---- plugins ----------------------------------------------------------------------------------------------------------
    private var plugins by mutableStateOf<List<bench.model.Plugin>>(emptyList())
    private var pluginOpen by mutableStateOf<String?>(null)
    fun refreshPlugins() = app.call("look.plugins") { took(it) }
    private fun took(r: Any?) { if (r is JSONObject) plugins = r.optJSONArray("plugins").objects().map { p -> bench.model.Plugin(p.optString("key"), p.optString("name").ifEmpty { p.optString("key") }, p.optString("author").ifEmpty { "Unknown" }, p.optString("version"), p.optString("about"), (p.optJSONArray("kinds")?.let { k -> List(k.length()) { REACH[k.optString(it)].orEmpty() } }.orEmpty().flatten()).distinct(), p.optBoolean("on") || p.optBoolean("loading"), "", problem = p.optString("trouble").ifBlank { null }) } }
    override fun plugin(id: String?, on: Boolean?) {
        when {
            id == null -> pluginOpen = null
            id == "+" -> app.call("plugins.install_local") { refreshPlugins() }
            id == "new" || id.startsWith("edit:") -> if ("plugins" !in app.webDialogs) app.webDialogs.add("plugins")
            id.startsWith("remove:") -> app.call("look.plugin_remove", jobj("key" to id.removePrefix("remove:"))) { pluginOpen = null; took(it) }
            on != null -> app.call("look.plugin_turn", jobj("key" to id, "on" to on)) { took(it); app.scope.launch { repeat(12) { kotlinx.coroutines.delay(700); refreshPlugins() } } }
            else -> pluginOpen = id
        }
    }

    internal val plate get() = app.project.optInt("current_plate")
    /** each result with what the settings were when it came: a result of older settings no longer stands for the plate */
    private val marks = androidx.compose.runtime.mutableStateMapOf<Int, Pair<JSONObject, String>>()
    private fun mark() = values.optJSONObject("#")?.optString("v").orEmpty()
    fun noteResults() {
        val new = app.sliceResults.toMap().filter { (k, r) -> r.optString("state") == "done" && marks[k]?.first !== r }
        if (new.isEmpty()) return
        // the values are read again with it: a new plate changes the configuration (the tower's places) without a word, and a
        // result held against the values from before would be called old the moment it arrives
        refreshValues { for ((k, r) in new) marks[k] = r to mark()
            // only the project knows that the plate is sliced now; then this strength's card can say what it takes
            app.call("project.state") { if (it is JSONObject) app.project = it; val on = profile.strength; val f = app.sliceResults[plate]?.optJSONObject("cost_facts"); if (on != null && f != null && !profile.changed && sliced) sliced(on.id, f) }
        }
        app.loadPurge()
    }
    val sliced: Boolean get() {
        val r = app.sliceResults[plate]?.takeIf { it.optString("state") == "done" } ?: return false
        val with = marks[plate]?.takeIf { it.first === r }?.second.orEmpty(); val now = mark()
        return (with.isEmpty() || now.isEmpty() || with == now) && app.project.optJSONArray("plates").objects().getOrNull(plate)?.optBoolean("sliced") != false
    }
    /** the last result, made with other settings than those of now: still shown until it is sliced again */
    val stale get() = !sliced && !app.slicing && step == Step.Preview && app.sliceResults[plate]?.optString("state") == "done" && app.preview.optBoolean("loaded")
    /** a print file that was opened: nothing to slice, but its lines and what is wrong with them can be seen */
    val opened get() = app.project.optBoolean("only_gcode") && !sliced
    val preview get() = (sliced || stale || opened) && (step == Step.Preview || step == Step.Print)

    // ---- what the engine is asked again when something changed ----------------------------------------------------------

    fun refreshValues(then: () -> Unit = {}) {
        val ask = jobj("print" to JSONArray(), "filament" to JSONArray(), "project" to JSONArray())
        for (d in MIDDLE.flatMap { it.defs }) for (k in d.keys + listOfNotNull(bench.model.HOLDS[d.keys[0]]?.first)) ask.getJSONArray(d.home).put(k)
        ask.getJSONArray("filament").put("retraction_length"); for (k in bench.model.PLATE_HEAT.values) ask.getJSONArray("filament").put(k).put(k + "_initial_layer")
        for (k in asked.optJSONArray("print").strings()) ask.getJSONArray("print").put(k)
        app.call("look.values", ask) { if (it is JSONObject) { values = it; if (mark() != knownMark && !strengthOnly) known.clear(); knownMark = mark(); strengthOnly = false; then() } }
        app.call("strength.values", asked) { if (it is JSONObject) profileState = it }
        app.call("look.presets") { if (it is JSONObject) { presets = it; standard() } }
        if (!wide && (app.presets.optJSONArray("filaments")?.length() ?: 1) > 1) app.loadPurge()
    }
    fun refreshLists() {
        app.call("presets.list", jobj("type" to "printer", "all" to false)) { r ->
            printers = (r as? JSONArray).objects().filter { it.optBoolean("visible", true) && !it.optBoolean("default") }.map { p -> val (n, d) = printerName(presetLabel(p.optString("label")).ifEmpty { p.optString("name") }, p.optString("vendor")); Printer(p.optString("name"), n, d, P3(0f, 0f, 0f), Load.Closed, via = p.optString("vendor")) }
        }
        app.call("presets.list", jobj("type" to "filament", "all" to false)) { r ->
            materials = (r as? JSONArray).objects().filter { it.optBoolean("visible", true) && it.optBoolean("compatible", true) && !it.optBoolean("default") }.map { m -> Material(m.optString("name"), presetLabel(m.optString("label")).ifEmpty { m.optString("name") }, m.optString("filament_type"), colorOf(m.optString("default_color")) ?: colorOf(m.optString("color")) ?: Color.Gray, "", 0, 0, m.optString("filament_type")) }
        }
    }
    fun refreshCheck() = app.call("look.check") { if (it is JSONObject) { check = it; easy.checked() } }
    fun refreshInfo() { if ((app.project.optJSONArray("selection")?.length() ?: 0) > 0) app.call("gizmo.info", jobj("coords" to "world")) { if (it is JSONObject) info = it } else info = JSONObject() }

    /** a fresh preview shows everything */
    fun previewArrived() { val p = app.preview; if (!p.optBoolean("loaded")) return; val lr = p.optJSONArray("layer_range") ?: return; layer = lr.optInt(1) + 1; lowLayer = lr.optInt(0) + 1; val v = p.optJSONArray("view_range"); val f = p.optJSONArray("full_range"); if (v != null && f != null) move = ((v.optDouble(1) - f.optDouble(0)) / (f.optDouble(1) - f.optDouble(0)).coerceAtLeast(1.0)).toFloat() }

    /** "Creality K1C 0.4 nozzle" is "K1C" with a 0.4 mm nozzle; the maker is said elsewhere */
    private fun printerName(full: String, maker: String = ""): Pair<String, Float> { val label = full.removePrefix("$maker ").ifBlank { full }; val m = Regex("""\s*\(?(\d+(?:\.\d+)?)\s*(?:mm)?\s*nozzle\)?\s*$""").find(label); return (if (m != null) label.removeRange(m.range) else label).trim() to (m?.groupValues?.get(1)?.toFloatOrNull() ?: 0.4f) }
    /** each surface of the plate has its own temperature: "hot_plate_temp" stands for the one that is on the printer now */
    private fun real(k: String) = if (!k.startsWith("hot_plate_temp")) k else (bench.model.PLATE_HEAT[values.optJSONObject("curr_bed_type")?.optString("v")] ?: "hot_plate_temp") + k.removePrefix("hot_plate_temp")
    private fun now(k: String): String? = values.optJSONObject(real(k))?.opt("v")?.takeIf { it != JSONObject.NULL }?.toString()
    private fun preset(k: String): String? = values.optJSONObject(real(k))?.opt("p")?.takeIf { it != JSONObject.NULL }?.toString()
    private fun whole(t: String?) = t?.trimEnd('%')?.toFloatOrNull()?.roundToInt() ?: 0

    // ---- the state --------------------------------------------------------------------------------------------------------

    private val qualities by derivedStateOf {
        val a = Lookkit.ask("qualities", jobj("presets" to (presets.optJSONArray("presets") ?: JSONArray()), "nozzle" to presets.optDouble("nozzle", 0.4)).toString()) ?: "[]"
        val three = runCatching { JSONArray(a) }.getOrNull().objects().map { Quality(it.optString("preset"), it.optString("name"), it.optDouble("layer").toFloat(), it.optString("preset")) }
        val chosen = presets.optString("selected")
        // a preset that is none of the three is shown beside them under its own height
        if (three.any { it.id == chosen }) three else three + presets.optJSONArray("presets").objects().filter { it.optString("name") == chosen }.map { Quality(chosen, "Now", it.optDouble("layer").toFloat(), chosen) }
    }
    private val groups by derivedStateOf {
        val by = profile.lines.filter { it.state == bench.model.ProfileLine.State.On }.associate { it.key to it.by }
        if (values.length() == 0) emptyList() else middleGroups(::now, ::preset).map { g -> g.copy(settings = g.settings.map(::withPlates).map(::withOwn).map { x -> by[x.key]?.let { x.copy(by = it) } ?: x }) }
    }

    // ---- strengths and extras: what they are is lookkit/src/easy.rs, the engine keeps the choice with the project ----------------------
    internal val asked by lazy { JSONObject(Lookkit.ask("profile_keys", "{}") ?: """{"print":[],"filament":[]}""") }
    internal var profileState by mutableStateOf(JSONObject())
    private var profileOpen by mutableStateOf(false)
    /** time and grams of this plate with each strength, as far as it was sliced with it; any other change ends them */
    private val known = androidx.compose.runtime.mutableStateMapOf<String, JSONObject>()
    private var knownMark = ""; private var knownFor by mutableStateOf(""); private var strengthOnly = false
    /** what lies on the plate, and which extras are on */
    private fun plateNow() = "$plate ${choice.split('+').drop(1).filter { !it.startsWith("for") }} " + app.project.optJSONArray("objects").objects().joinToString { "${it.optString("name")} ${it.optInt("facets")} ${it.optJSONArray("size")} ${it.optInt("extruder")} ${it.optInt("settings")} ${it.optJSONArray("instances").objects().joinToString { i -> "${i.optInt("plate")} ${i.optJSONArray("offset")} ${i.optJSONArray("rotation")}" }}" }
    private val choice get() = profileState.optString("choice")
    private fun profileQuestion(state: JSONObject = profileState): JSONObject {
        // the sentence of a material that has a value of its own for one of them comes with the engine's values
        val s = JSONObject(state.toString()); s.optJSONObject("print")?.let { p -> for (k in p.keys()) values.optJSONObject(k)?.optString("own")?.takeIf { it.isNotEmpty() }?.let { p.getJSONObject(k).put("own", it) } }
        return jobj("state" to s, "choice" to s.optString("choice"), "tag" to shelf.tag, "facts" to JSONObject().apply { if (plateNow() == knownFor) for ((k, v) in known) put(k, v) })
    }
    /** what lookkit says of the strength, the extras and the use; asked once for all that show it */
    internal val profileAnswer: String? by derivedStateOf { if (profileState.has("print")) Lookkit.ask("profile", profileQuestion().toString()) else null }
    private val profile: bench.model.Profile by derivedStateOf {
        if (!profileState.has("print")) return@derivedStateOf bench.model.Profile()
        val r = JSONObject(profileAnswer ?: return@derivedStateOf bench.model.Profile())
        bench.model.Profile(
            r.optJSONArray("cards").objects().map { Strength(it.optString("id"), it.optString("name"), it.optInt("walls"), it.optInt("infill"), it.optString("line"), it.optBoolean("on"), it.optString("known"), it.optInt("pattern")) }, r.optString("strengths_off"),
            r.optJSONArray("extras").objects().map { bench.model.Extra(it.optString("id"), it.optString("name"), it.optString("line"), it.optBoolean("on"), it.optString("off"), it.optString("note")) },
            r.optJSONArray("lines").objects().map { bench.model.ProfileLine(it.optString("key"), it.optString("of"), it.optString("name"), if (it.isNull("plain")) "" else it.optString("plain"), if (it.isNull("group")) "" else it.optString("group"), it.optString("was"), it.optString("to"), it.optString("now"), it.optString("unit"), it.optBoolean("number"), it.optString("by"),
                when (it.optString("state")) { "on" -> bench.model.ProfileLine.State.On; "off" -> bench.model.ProfileLine.State.Off; else -> bench.model.ProfileLine.State.Hand }, it.optString("own")) },
            r.optBoolean("changed"), r.optString("title"), r.optString("name"), r.optString("count"), r.optJSONArray("notes").objects().map { it.optString("at") to it.optString("text") }, profileOpen,
            r.optJSONArray("come").objects().map { bench.model.Way(it.optString("id"), it.optString("name"), it.optString("line"), it.optBoolean("on")) }, r.optBoolean("come_changed"),
            r.optJSONObject("own")?.let { bench.model.OwnStrength(it.optString("text"), if (it.isNull("button")) "" else it.optString("button"), it.optString("strength")) })
    }
    /** The person chose something. Values set by hand that would go are asked about first. Says what is wrong with a number. */
    private fun act(what: JSONObject, sure: Boolean = false, name: String = ""): String? {
        if (!profileState.has("print")) return null
        val r = JSONObject(Lookkit.ask("profile", profileQuestion().put("act", what).toString()) ?: return null)
        r.optString("error").takeIf { it.isNotEmpty() }?.let { return it }
        val lost = r.optJSONArray("lost").objects()
        if (lost.isNotEmpty() && !sure) { question = Ask.Replace(r.optString("asks"), lost.map { Change(it.optString("name"), it.optString("from"), it.optString("to"), it.optString("unit"), "") }, what.toString()); asking = name; return null }
        if (name.isNotEmpty()) step(name)
        // a use can have a quality of its own: thick layers for a test
        val wanted = r.optString("quality").takeIf { it.isNotEmpty() && it != "null" }?.let { q -> qualities.firstOrNull { it.name.equals(q, true) } }?.id?.takeIf { it != preset }
        strengthOnly = what.has("strength")
        app.call("strength.set", (r.optJSONObject("set") ?: JSONObject()).put("choice", r.optString("text"))) { if (it is JSONObject) app.presets = it; refreshValues() }
        if (wanted != null) app.selectPreset("print", wanted)
        return null
    }
    /** what the question about values set by hand was about */
    private var asking = ""
    override fun strength(id: String) { act(jobj("strength" to id), name = profile.strengths.firstOrNull { it.id == id }?.name ?: "Strength") }
    override fun extra(id: String, on: Boolean) { act(jobj("extra" to id, "on" to on), name = profile.extras.firstOrNull { it.id == id }?.name ?: "Extras") }

    // ---- the richer Easy: EasyHost ---------------------------------------------------------------------------------------
    val easy = EasyHost(app, this)
    val colors = ColorsHost(app, this)
    override fun colors(what: String, about: String) = colors.act(what, about)
    internal val layerHeight get() = qualities.firstOrNull { it.id == preset }?.layer?.takeIf { it > 0f } ?: 0.2f
    override fun easy(what: String, about: String) = easy.act(what, about)
    private fun step(name: String) { if (mode == Mode.Easy) easy.remember(name) }
    /** the print preset that is chosen, and the printer's name without the maker's words around it */
    internal val preset get() = presets.optString("selected")
    internal val printerTitle get() = (app.presets.optJSONObject("printer") ?: JSONObject()).let { printerName(presetLabel(it.optString("label")).ifEmpty { it.optString("name") }, it.optString("vendor")).first }
    /** the part that is meant when nobody chose one: the first on the plate */
    internal val meant: Int get() = app.project.optJSONArray("selection").objects().firstOrNull()?.optInt("obj") ?: check.optJSONArray("parts").objects().firstOrNull()?.optInt("obj") ?: 0
    internal fun mean() { if ((app.project.optJSONArray("selection")?.length() ?: 0) == 0) select("$meant") }
    internal fun setPrint(key: String, value: String) { put("print", key, value) }
    internal fun use(id: String, name: String) { act(jobj("for" to id), name = name) }
    override fun way(id: String) {
        // what hangs in the air decides which supports come off best
        val parts = check.optJSONArray("parts").objects(); val below = parts.filter { !it.isNull("plate_below") }.map { it.optBoolean("plate_below") }
        act(jobj("come" to id, "flat" to (parts.maxOfOrNull { it.optDouble("flat", 0.0) } ?: 0.0), "plate_below" to (below.isNotEmpty() && below.all { it })), name = profile.ways.firstOrNull { it.id == id }?.name ?: "Supports")
    }
    override fun profileLine(key: String, of: String, to: String) = act(jobj("line" to key, "of" to of, "to" to to))
    override fun profileOpen(open: Boolean) { profileOpen = open }
    override fun replace(act: String) { question = null; act(JSONObject(act), true, asking) }
    override fun findSetting(key: String, group: String, material: Boolean) {
        if (group.isNotEmpty() && mode == Mode.Intermediate) { profileOpen = false; group(group); openKey = key; return }
        mode(Mode.Pro)
        if (wide) app.jumpOption = jobj("type" to if (material) "filament" else "print", "key" to key)
        else app.scope.launch { pro.reload(); val tab = if (material) bench.model.Tab.Material else bench.model.Tab.Print; pro.rows.firstOrNull { it.tab == tab && it.key.substringBefore('#') == key }?.let { showRaw(it.id) } }
    }
    /** Other presets come: what the choice set goes before, so that nobody is asked about changes that are none, and comes back for the new ones. */
    suspend fun withProfile(change: suspend () -> Unit) {
        suspend fun step(what: String) {
            val s = app.engine.obj("strength.values", asked); if (s.optString("choice").isEmpty()) return
            val r = JSONObject(Lookkit.ask("profile", jobj("state" to s, "choice" to s.optString("choice"), "act" to jobj(what to true)).toString()) ?: return); val set = r.optJSONObject("set") ?: return
            if ((set.optJSONObject("print")?.length() ?: 0) + (set.optJSONObject("filaments")?.length() ?: 0) > 0) app.engine.call("strength.set", set)
        }
        if (!Lookkit.there) return change()
        step("take"); try { change() } finally { step("put") }
    }
    /** all changes of the print settings are undone: then nothing is chosen either */
    suspend fun forgetProfile() { val s = app.engine.obj("strength.values", asked); if (s.optString("choice").isEmpty() || !Lookkit.there) return
        val r = JSONObject(Lookkit.ask("profile", jobj("state" to s, "choice" to s.optString("choice"), "act" to jobj("take" to true)).toString()) ?: return); app.engine.call("strength.set", (r.optJSONObject("set") ?: JSONObject()).put("choice", "")) }
    /** Compare's "Use it": this strength, whatever was set by hand for it (the table was made without that) */
    suspend fun take(strength: String) {
        val s = app.engine.obj("strength.values", asked); val r = JSONObject(Lookkit.ask("profile", jobj("state" to s, "choice" to s.optString("choice"), "act" to jobj("strength" to strength)).toString()) ?: return)
        strengthOnly = true; app.presets = app.engine.obj("strength.set", (r.optJSONObject("set") ?: JSONObject()).put("choice", r.optString("text")))
    }
    /** the plate was sliced with this strength: Compare tells it too */
    fun sliced(strength: String, facts: JSONObject) {
        val g = facts.optJSONArray("filaments").objects().sumOf { it.optDouble("grams", 0.0) }; val t = facts.optDouble("time", 0.0); if (t <= 0) return
        if (plateNow() != knownFor) { known.clear(); knownFor = plateNow() }
        known[strength] = jobj("time" to t, "grams" to g)
    }

    /** the teal of a material nobody gave a color is shown in the scheme's gray, as the 3D view does */
    private fun material(s: String?): Color? = if (s.equals("#26A69A", true)) palette?.sceneModel ?: Color(0xFFBDC1C6) else colorOf(s)

    /** a print setting that a material sets itself says so */
    private fun withOwn(x: Setting): Setting = values.optJSONObject(x.key)?.optString("own").orEmpty().let { if (it.isEmpty()) x else x.copy(note = "${x.note}\n${it.replace(" (modified)", "")}") }

    /** the plates come from the printer, not from our list */
    private fun withPlates(x: Setting): Setting {
        if (x.key != "curr_bed_type") return x
        val b = app.presets.optJSONObject("printer")?.optJSONObject("bed_type") ?: return x
        val t = b.optJSONArray("types").objects(); val i = t.indexOfFirst { it.optInt("value") == b.optInt("value") }.coerceAtLeast(0).toFloat()
        return x.copy(options = t.map { it.optString("label") }, value = i, preset = i, enabled = b.optBoolean("enabled"))
    }

    val ui by derivedStateOf { if (page == Page.Design) build().let { u -> val d = design.shown; u.copy(cad = d, project = d.title.ifEmpty { "New part" }, canUndo = d.canUndo, canRedo = d.canRedo, lesson = design.lessons.firstOrNull { it.id == d.lesson }, lessonStep = d.lessonStep) } else if (page == Page.Make) build().copy(make = maker.state, project = maker.state.name, canUndo = false, canRedo = false) else build().copy(lessons = design.lessons) }
    override fun lesson(id: String?, step: Int) = design.lesson(id, step)

    private fun build(): UiState {
        val p = app.project; val c = palette
        val sel = p.optJSONArray("selection").objects().map { it.optInt("obj") }.toSet()
        val on = check.optJSONArray("parts").objects().groupBy { it.optInt("obj") }
        // a part can say for itself that it needs none (own.rs)
        val supports = now("enable_support") == "1" && (profileAnswer?.let { JSONObject(it).optBoolean("supports", true) } ?: true)
        val items = p.optJSONArray("objects").objects().mapIndexedNotNull { i, o ->
            val inst = o.optJSONArray("instances").objects(); val here = inst.count { it.optInt("plate") == plate }
            if (here == 0 && inst.any { it.optInt("plate", -1) >= 0 }) return@mapIndexedNotNull null   // it lies on another plate
            val s = o.optJSONArray("size").floats(); val at = inst.firstOrNull()?.optJSONArray("offset").floats(); val mine = i in sel && sel.size == 1
            val pos = if (mine) info.optJSONArray("position").floats() else emptyList(); val rot = if (mine) info.optJSONArray("absolute_rotation").floats() else emptyList(); val size = if (mine) info.optJSONArray("size").floats() else emptyList()
            fun List<Float>.p3(or: List<Float>) = (if (this.size == 3) this else or).let { P3(it.getOrElse(0) { 0f }, it.getOrElse(1) { 0f }, it.getOrElse(2) { 0f }) }
            val a = pos.p3(at)
            Item("$i", partName(o), "", a.x, a.y, rot.getOrElse(2) { 0f }, size.p3(s), color = material(app.presets.optJSONArray("filaments").objects().getOrNull(maxOf(0, o.optInt("extruder") - 1))?.optString("color")),
                selected = i in sel, copies = maxOf(here, 1), shown = o.optBoolean("printable", true), ownSettings = if (mode == Mode.Easy) 0 else (o.optInt("settings") - 1).coerceAtLeast(0), triangles = o.optInt("facets"), z = a.z, tilt = rot.getOrElse(0) { 0f } to rot.getOrElse(1) { 0f },
                parts = o.optJSONArray("volumes").objects().takeIf { it.size > 1 }.orEmpty().mapIndexed { k, v -> Piece("$k", v.optString("name"), when (v.optString("type")) { "modifier" -> PieceKind.Modifier; "negative" -> PieceKind.Negative; "support_enforcer", "enforcer" -> PieceKind.SupportsHere; "support_blocker", "blocker" -> PieceKind.NoSupports; else -> if (v.optBoolean("text")) PieceKind.Text else PieceKind.Solid }, v.optInt("settings")) },
                problem = on[i]?.firstOrNull()?.let { x -> if (x.optBoolean("outside")) "Not on the plate" else if (x.optDouble("hangs") > 100 && !supports) "Hangs in the air" else null })
        }
        val pr = app.presets.optJSONObject("printer") ?: JSONObject()
        val (pn, _) = printerName(presetLabel(pr.optString("label")).ifEmpty { pr.optString("name") }, pr.optString("vendor"))
        val bed = check.optJSONArray("bed").floats(); val org = check.optJSONArray("origin").floats(); val tall = check.optDouble("height", 0.0).toFloat()
        val printer = Printer(pr.optString("name"), pn.ifEmpty { "Printer" }, pr.optDouble("nozzle_diameter", 0.4).toFloat(), if (bed.size == 4) P3(bed[2] - bed[0], bed[3] - bed[1], tall) else P3(220f, 220f, 250f), Load.Closed)
        val fil = app.presets.optJSONArray("filaments").objects().firstOrNull() ?: JSONObject()
        val material = Material(fil.optString("name"), fil.optString("type").ifEmpty { "–" }, presetLabel(fil.optString("label")), material(fil.optString("color")) ?: Color.Gray, "", whole(now("nozzle_temperature")), 0, "")
        val r = if (sliced || stale || opened && app.preview.optBoolean("loaded")) result(c) else null
        val g = groups
        val hangs = on.values.flatten().filter { it.optDouble("hangs") > 100 }
        return UiState(
            look = look, over = wide, mode = mode, page = page, step = step, project = p.optString("project").ifEmpty { "Untitled" }, saved = !p.optBoolean("dirty"), canUndo = p.optBoolean("can_undo"), canRedo = p.optBoolean("can_redo"),
            items = items, plates = p.optJSONArray("plates")?.length() ?: 1, plate = plate, eye = eye, box = box, tool = tool, printer = printer, printers = printers, material = material, materials = materials,
            qualities = qualities, quality = presets.optString("selected"),
            profile = profile, oldColor = if (wide) null else app.oldColor()?.let { it.optString("name") to it.optString("note") }, easy = easy.ui, readyBy = if (question == Ask.ReadyBy) easy.readyBy else null, colors = colors.ui, easyHits = if ((page == Page.Command || searching) && search.isNotBlank()) easy.find(search) else emptyList(),
            supportsAuto = supports, supportsNote = if (hangs.isEmpty()) "Nothing needs them here" else "Here: ${Units.areaText(hangs.sumOf { it.optDouble("hangs") })} ${Units.area} from ${Units.said(hangs.minOf { it.optDouble("from") }, 0)} up",
            groups = g, group = group, open = openKey, changes = g.flatMap { it.settings }.filter { it.changed }.map { Change(it.name, it.text(it.preset), it.text(), it.unit, it.key) },
            sliced = r, slicing = if (app.slicing) app.sliceEvent?.optInt("percent") ?: 0 else null, slicingText = app.sliceEvent?.optString("text").orEmpty(), layer = layer.coerceIn(1, maxOf(1, r?.layers ?: 1)), fromLayer = lowLayer, move = move,
            colorBy = VIEWS.entries.firstOrNull { it.value == app.preview.optInt("view_type", 1) }?.key ?: ColorBy.Kind, ramp = ramp(), moves = app.preview.optJSONArray("full_range")?.let { it.optInt(1) - it.optInt(0) + 1 } ?: 0,
            needle = app.preview.optJSONObject("needle")?.let { n -> val a = n.optJSONArray("at").floats(); if (a.size == 3) Needle(P3(a[0], a[1], a[2]), n.optString("name"), listOf(number(n.optDouble("speed").toFloat(), 0) to "mm/s", number(n.optDouble("flow").toFloat(), 1) to "mm³/s", number(n.optDouble("heat").toFloat(), 0) to "°C")) else null },
            notices = notices(supports), checks = checks(on.values.flatten(), printer, supports), ask = question, sheetLarge = sheetLarge, has = setOf(Has.Sites, Has.Classic, Has.Plugins, Has.Handles, Has.Search, Has.Calibration, Has.Design, Has.Learn, Has.Station, Has.Spools) + if (colors.shown) setOf(Has.Colors) else emptySet(), station = app.station.on, shelf = app.examples.list.size.takeIf { it > 0 && app.examples.shelf.all > 0 }?.let { app.examples.shelf.all to it },
            stale = stale, opened = opened, raw = if (needsAll) pro.rows else emptyList(), rawTab = rawTab, rawPage = rawPage, search = search, hits = hits, onlyChanged = onlyChanged, lit = lit, scope = pro.scope, scopes = scopes, presets = presets.optJSONArray("presets").objects().map { it.optString("name") to presetLabel(it.optString("label")).ifEmpty { it.optString("name") } },
            loaded = app.presets.optJSONArray("filaments").objects().map { f -> Material(f.optString("name"), f.optString("type").ifEmpty { "–" }, presetLabel(f.optString("label")), material(f.optString("color")) ?: Color.Gray, "", 0, 0, "") }, rawSlot = rawSlot,
            nozzles = maxOf(1, pro.model(bench.model.Tab.Printer).state?.extruders ?: 1), rawNozzle = pro.nozzle, calibrations = bench.screens.CALIBRATIONS, plugins = plugins, plugin = pluginOpen,
            cost = if (page == Page.Cost || step >= Step.Preview) cost else null, spools = if (page == Page.Spools) shelf.spools else null, prints = if (page == Page.Prints) shelf.prints else null, unit = app.units.rows, compare = if (page == Page.Compare) app.compare.ui else null, hung = shelf.hung, sendsTo = app.device.optString("url").takeIf { it.isNotBlank() }?.let { android.net.Uri.parse(it).host ?: it }, ownPrinter = ownPrinter, connected = false, keepProportions = proportions, corner = if (org.size == 2 && bed.size == 4) org[0] + bed[0] to org[1] + bed[1] else 0f to 0f, count = if (bed.size == 4) bed[0] to bed[1] else 0f to 0f)
    }

    // ---- what it costs: the engine says what the plate needs, lookkit/src/cost.rs works out the rest; the prices stay on this device
    private val shelf get() = app.shelf
    private val prices get() = shelf.prices
    /** asked for when the slice did not say it: a print file that was opened */
    private var askedFacts by mutableStateOf<Pair<Int, JSONObject>?>(null)
    /** while it is sliced again the page keeps what it had */
    private var lastFacts: Pair<Int, JSONObject>? = null
    private val costTag: String get() = shelf.tag
    private val costJson by derivedStateOf {
        val facts = app.sliceResults[plate]?.takeIf { it.optString("state") == "done" }?.optJSONObject("cost_facts")?.also { lastFacts = plate to it }
            ?: askedFacts?.takeIf { it.first == plate && app.preview.optBoolean("loaded") }?.second ?: lastFacts?.takeIf { it.first == plate && app.slicing }?.second
        if (facts == null) null else { val (hung, short) = shelf.forCosts(facts); Lookkit.ask("cost", jobj("facts" to facts, "hung" to hung, "prices" to prices, "tag" to costTag, "inches" to Units.inches, "old" to (!sliced && !app.slicing && app.sliceResults[plate] != null), "name" to app.project.optString("project")).toString())?.let { JSONObject(it).put("short", short) } }
    }
    val cost by derivedStateOf { costJson?.let(::readCost) }
    suspend fun loadCost() {
        askedFacts = if (app.sliceResults[plate]?.has("cost_facts") == true || !app.preview.optBoolean("loaded")) null
            else runCatching { app.engine.obj("cost.facts", jobj("plate" to plate)) }.getOrNull()?.takeIf { (it.optJSONArray("filaments")?.length() ?: 0) > 0 }?.let { plate to it }
    }
    override fun cost(field: String, text: String): String? {
        val r = Lookkit.ask("cost", jobj("prices" to prices, "tag" to costTag, "field" to field, "text" to text).toString())?.let { JSONObject(it) } ?: return "That did not work."
        r.optJSONObject("prices")?.let { p -> shelf.keepPrices(p) }
        return r.optString("error").ifEmpty { null }
    }
    override fun compare(what: String, id: String) = app.compare.act(what, id)
    /** the plate was not changed since it was sliced */
    val stillSliced get() = sliced
    override fun shelf(what: String, id: String, text: String) = shelf.act(what, id, text)
    override fun shelfSet(field: String, text: String) = shelf.set(field, text)
    override fun spoolAdd(color: String, price: String, full: String, count: Int, hang: Boolean) = shelf.add(color, price, full, count, hang)
    override fun costSave(kind: String) {
        val j = costJson ?: return
        if (kind == "text") {
            (app.appContext!!.getSystemService(Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager).setPrimaryClip(android.content.ClipData.newPlainText("What it costs", j.optString("text")))
            app.toast = "Copied"
        } else app.saveText(j.optString("file", "cost.csv"), j.optString("csv"))
    }

    private fun result(c: Palette?): Sliced {
        val v = app.preview; val e = if (opened) v else app.sliceResults[plate] ?: JSONObject()
        val z = v.optJSONArray("layers").floats(); val roles = v.optJSONArray("roles").objects().associateBy { it.optInt("role") }
        val kinds = ROLES.mapNotNull { r -> roles[r.number]?.takeIf { it.optDouble("time") > 0 || it.optDouble("grams") > 0 }?.let { LineKind(r.id, r.name, c?.let(r.color) ?: Color.Gray, (it.optDouble("time") / 60).toFloat(), it.optDouble("grams").toFloat(), it.optBoolean("visible", true)) } } +
            LineKind("travel", "Moves", c?.pathTravel ?: Color.Gray, (v.optDouble("travel_time", 0.0) / 60).toFloat(), null, v.optJSONArray("options").objects().any { it.optInt("option") == 0 && it.optBoolean("visible") })
        val n = maxOf(1, z.size)
        return Sliced((e.optDouble("time", 0.0) / 60).roundToInt(), e.optDouble("weight", 0.0).toFloat(), e.optDouble("filament_m", 0.0).toFloat(), e.optDouble("cost", 0.0).toFloat(), n, (z.lastOrNull() ?: 0.2f) / n, kinds, heights = z, currency = "")
    }

    private fun ramp(): Ramp? { val r = app.preview.optJSONObject("range") ?: return null; val t = app.preview.optInt("view_type"); val (d, u) = when (t) { 5, 6 -> 2 to "mm"; 7, 8 -> 1 to "mm³/s"; 12 -> 0 to "°C"; else -> 0 to "mm/s" }; return Ramp(number(r.optDouble("min").toFloat(), d), number(r.optDouble("max").toFloat(), d), u, r.optJSONArray("colors").let { a -> if (a == null) emptyList() else List(a.length()) { i -> a.getJSONArray(i).let { x -> Color(x.optInt(0), x.optInt(1), x.optInt(2)) } } }) }

    private fun checks(parts: List<JSONObject>, p: Printer, supports: Boolean): List<CheckLine> {
        if (parts.isEmpty()) return emptyList()
        val out = parts.any { it.optBoolean("outside") }; val foot = parts.minOf { it.optDouble("foot") } / 100; val hangs = parts.filter { it.optDouble("hangs") > 100 }
        return listOf(
            CheckLine(!out, if (out) "Not fully on the plate" else "Fits the ${p.name}", "${bench.screens.sizeText(p.size)} ${Units.name}"),
            CheckLine(foot >= 1, if (foot >= 1) "Stands firmly" else "Stands on very little", "Its foot has ${Units.areaText(foot * 100)} ${Units.area}"),
            if (hangs.isEmpty()) CheckLine(true, "Nothing hangs in the air", "No supports needed") else CheckLine(supports, "${Units.areaText(hangs.sumOf { it.optDouble("hangs") })} ${Units.area} hang in the air", if (supports) "Supports are added there" else "Needs supports from ${Units.said(hangs.minOf { it.optDouble("from") }, 0)} up"))
    }

    /** What the look through the finished file found while the plate is as it was sliced, or through one that was opened; the lengths in the person's unit. */
    val found: JSONObject? get() = (if (sliced) app.sliceResults[plate]?.optJSONObject("check") else app.project.optJSONObject("opened_check"))?.let { c ->
        JSONObject(c.toString()).apply { for (t in optJSONArray("troubles").objects()) t.put("text", Units.inText(t.optString("text"))) } }
    fun fileNotices(): List<NoticeInfo> = found?.let { c ->
        c.optJSONArray("troubles").objects().map { t -> val stop = t.optBoolean("stop"); val set = t.optJSONObject("set")?.takeIf { sliced }; val key = set?.keys()?.next()
            NoticeInfo(if (stop) Tone.Bad else Tone.Warn, if (stop) "Don't print this yet" else "Worth a look before you print", t.optString("text"), if (key == null) emptyList() else listOf(FixInfo("check-set:$key:${set.optString(key)}", t.optString("do"))), ofFile = true) } +
            listOfNotNull(c.optString("not_checked").takeIf { it.isNotEmpty() }?.let { NoticeInfo(Tone.Info, "Not everything could be checked", it, emptyList()) })
    }.orEmpty()

    private fun notices(supports: Boolean): List<NoticeInfo> {
        val parts = check.optJSONArray("parts").objects(); val max = check.optDouble("height", 0.0); val out = mutableListOf<NoticeInfo>()
        val e = app.sliceResults[plate]
        if (step == Step.Preview && e != null && e.optString("state") in listOf("error", "empty")) out += NoticeInfo(Tone.Bad, "It could not be sliced", e.optString("text"), emptyList())
        if (sliced && step == Step.Preview) { val hang = Regex("cantilever|enable support|floating region", RegexOption.IGNORE_CASE); if (!supports && app.sliceWarnings.any { hang.containsMatchIn(it) }) out += NoticeInfo(Tone.Warn, "Part of it hangs in the air", "Its first lines would fall. With supports it is sliced again.", listOf(FixInfo("supports-slice", "Add supports", icon = bench.icons.Icons.Supports)))
            for (w in app.sliceWarnings.filter { it.isNotBlank() && (supports || !hang.containsMatchIn(it)) }.distinct().take(3)) out += NoticeInfo(Tone.Warn, w.lineSequence().first().take(120), w.lineSequence().drop(1).joinToString("\n").trim(), emptyList()); e?.optString("conflict")?.takeIf { it.isNotBlank() }?.let { out += NoticeInfo(Tone.Bad, "Lines of two parts cross each other", it, listOf(FixInfo("arrange", "Arrange again", icon = bench.icons.Icons.Arrange))) } }
        if (step == Step.Preview || step == Step.Print) out += fileNotices()
        if (sliced && (step == Step.Preview || step == Step.Print)) app.purge?.takeIf { it.optBoolean("semm") && it.optInt("changes") > 0 }?.let { p ->
            p.optJSONObject(p.optString("now"))?.let { now -> out += NoticeInfo(Tone.Info, "Color changes throw away ${org.orcaport.mobile.prepare.purgeAmount(now)}",
                "Set to ${if (p.optString("now") == "clean") "Clean" else "Thrifty"}.", listOf(FixInfo("colors", "Choose"), FixInfo("colors-place", "Where it goes"))) }
        }
        if (step == Step.Model && parts.isEmpty() && app.examples.invite && app.examples.list.isNotEmpty())
            out += NoticeInfo(Tone.Info, "New here?", "Try an example. It takes a few minutes.", listOf(FixInfo("examples", "Show examples"), FixInfo("examples-off", "Close")))
        val all = app.project.optJSONArray("objects").objects()
        // a part beside the plate is not printed, and slicing alone would not say why nothing happens
        all.firstOrNull { o -> o.optJSONArray("instances").objects().let { l -> l.isNotEmpty() && l.all { it.optInt("plate", 0) < 0 } } }?.let { o -> out += NoticeInfo(Tone.Bad, "Beside the plate", "${o.optString("name")} lies beside the plate and is not printed.", listOf(FixInfo("arrange-all", "Move it onto the plate", true, bench.icons.Icons.Arrange))) }
        if (step == Step.Model || step == Step.Settings) {
            ownValues(all).filter { all[it].optString("name") !in app.examples.ours }.takeIf { it.isNotEmpty() }?.let { l -> out += NoticeInfo(Tone.Info, if (l.size == 1) "${all[l[0]].optString("name")} has settings of its own" else "${l.size} parts have settings of their own", "They come first: what you change for everything does not reach them there.", listOf(FixInfo("own-off", "Use the common settings"))) }
            // Easy has a box for these, with more ways out (ready.rs)
            if (mode == Mode.Easy && Lookkit.there) return out
            parts.firstOrNull { max > 1 && it.optDouble("height") > max + 0.01 }?.let { t -> out += NoticeInfo(Tone.Bad, "Too tall for this printer", "${partName(t)} is ${Units.said(t.optDouble("height"), 0)} high, the printer reaches ${Units.said(max, 0)}.", listOf(FixInfo("shrink:${t.optInt("obj")}", "Make it ${(max / t.optDouble("height") * 100).toInt()} % as large", true, bench.icons.Icons.Size), FixInfo("cut", "Cut it", icon = bench.icons.Icons.Cut))) }
                ?: parts.firstOrNull { it.optBoolean("outside") }?.let { o -> out += NoticeInfo(Tone.Bad, "Not fully on the plate", "${partName(o)} reaches over the edge.", listOf(FixInfo("arrange", "Move it onto the plate", true, bench.icons.Icons.Arrange))) }
            if (!supports) parts.filter { it.optDouble("hangs") > 100 }.minByOrNull { it.optDouble("from") }?.let { h -> out += NoticeInfo(Tone.Warn, "Part of it hangs in the air", "From ${Units.said(h.optDouble("from"), 0)} up there is nothing under it. Its first lines would fall.", listOf(FixInfo("supports-on", "Turn on supports", icon = bench.icons.Icons.Supports), FixInfo("lay-flat", "Lay it down", icon = bench.icons.Icons.Layflat))) }
        }
        return out
    }

    // ---- what the screens ask for ------------------------------------------------------------------------------------------

    private fun keep(f: android.content.SharedPreferences.Editor.() -> Unit) = prefs.edit().apply(f).apply()
    /** an answer of a maker that is kept for the printer */
    fun recallMake(key: String): String? = prefs.getString(key, null)
    fun noteMake(key: String, value: String) = keep { putString(key, value) }
    override fun look(look: Look) { this.look = look; keep { putString("scheme", look.scheme); putString("light", look.light.name); putInt("own", look.own.toArgb()); putBoolean("left", look.leftHanded); putBoolean("still", look.still); putBoolean("dense", look.dense)
        putString("night", look.night); putInt("dawn", look.dawn); putInt("dusk", look.dusk); putString("looks", look.mine.joinToString(APART)) } }
    override fun lookFile(what: String, text: String) {
        if (what == "save") { val t = bench.theme.Theme.of(text); app.saveText(t.name.map { if (it.isLetterOrDigit()) it else '-' }.joinToString("").trim('-').ifEmpty { "look" } + ".look.json", bench.theme.Looks.file(t)); return }
        app.openDocuments { uris -> val uri = uris.firstOrNull() ?: return@openDocuments; app.scope.launch {
            val file = runCatching { kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) { app.appContext!!.contentResolver.openInputStream(uri)!!.use { i -> val b = ByteArray(20_001); var n = 0; while (n < b.size) { val k = i.read(b, n, b.size - n); if (k < 0) break; n += k }; String(b, 0, n, Charsets.UTF_8) } } }.getOrElse { app.toast = it.message; return@launch }
            val (read, why) = bench.theme.Looks.read(file); val t = read ?: run { app.toast = why; return@launch }
            // it goes among one's own, and is on at once
            val id = "m" + ((look.mine.mapNotNull { bench.theme.Theme.of(it).id.removePrefix("m").toIntOrNull() }.maxOrNull() ?: 0) + 1)
            look(look.copy(scheme = id, mine = look.mine + t.with("id" to id).text, light = if (look.turns) look.light else if (t.light) Light.Light else Light.Dark))
        } }
    }
    override fun mode(mode: Mode) { val was = this.mode; this.mode = mode; if (was != mode && mode == Mode.Easy) easy.checked(); design.changed(); keep { putString("mode", mode.name) } }
    override fun go(step: Step) { leaveView(); if (colors.open && step != Step.Settings) colors.act("done", ""); if (app.classic) app.leaveClassic(); gizmo(null); this.step = step; page = Page.Path; app.tab = if (step == Step.Preview) MainTab.Preview else MainTab.Prepare }
    override fun page(page: Page, about: String?) { fromDesign = page.look && (this.page == Page.Design || this.page.look && fromDesign); if (page != this.page && page != Page.Command) leaveView(); if (page == Page.Design) return showDesign(); question = null; if (app.classic && page != Page.Sites) app.leaveClassic(); when (page) { Page.Sites -> classic("sites"); Page.Plugins -> app.plugins.open = true; Page.Command -> { search = about.orEmpty(); this.page = page }; Page.Calibration -> this.page = page; Page.Learn -> { this.page = page; design.loadLessons() }; Page.Welcome -> app.wizard = "models"; Page.Spools, Page.Prints -> { if (this.page == Page.Cost) before = Page.Cost else if (this.page != Page.Spools && this.page != Page.Prints) before = Page.Path; this.page = page; shelf.say = null; shelf.refresh() }; Page.Compare -> { before = if (this.page == Page.Cost) Page.Cost else Page.Path; this.page = page; app.compare.open() }; Page.Look, Page.LookOwn, Page.Cost, Page.Path -> this.page = page; else -> classic() } }
    /** where Back leads from "My spools" and "Prints" */
    private var before = Page.Path
    /** the look was opened from the design tool: Back leads there again */
    private var fromDesign = false
    private val Page.look get() = this == Page.Look || this == Page.LookOwn
    override fun back() { if (page.look && fromDesign) return showDesign(); if (page == Page.Compare) { app.compare.stop(); page = before; return }; if (page == Page.Spools || page == Page.Prints) { if (!shelf.back(!wide)) page = before; return }; if (page == Page.Command) search = ""; leaveView(); page = Page.Path }
    /** what Back does here; false: nothing, the system may leave the app */
    fun goBack(): Boolean { when { question != null -> question = null; page == Page.Plugins && pluginOpen != null -> pluginOpen = null; page == Page.Design && design.escape() -> {}; page != Page.Path -> back(); tool != null -> gizmo(null); step != Step.Model -> go(Step.entries[step.ordinal - 1]); else -> return false }; return true }
    override fun main() {
        when {
            step == Step.Print -> print()
            step == Step.Preview && sliced -> go(Step.Print)
            !app.hasObjects -> open()
            sliced -> go(Step.Preview)
            else -> { go(Step.Preview); app.slice() }
        }
    }
    override fun stop() { app.call("slice.cancel") }
    override fun open() = app.openImporter()
    override fun settingsFile() { app.appContext?.let { app.openSettingsFile(it) } }
    override fun save(how: String) { when (how) { "new" -> app.newProject(); "" -> app.saveProject(); "as" -> app.saveProject(saveAs = true); "print" -> app.exportGcode(); "card" -> app.saveToCard(); "shareprint" -> app.shareGcode(); "share" -> app.shareProject(); "preset" -> pro.save(rawTab); else -> classic() } }
    override fun undo() { if (page == Page.Make) return; if (page == Page.Design) design.act("undo", "") else app.projectCall("project.undo") }
    override fun redo() { if (page == Page.Make) return; if (page == Page.Design) design.act("redo", "") else app.projectCall("project.redo") }

    private fun gizmo(id: String?) { tool = id; app.gizmo = GIZMOS[id] }
    override fun tool(id: String?) {
        when (id) {
            null -> gizmo(null)
            "add" -> open()
            "colors" -> colors.act("open", "")
            "arrange" -> app.arrange(plate)
            "classic" -> classic()
            "plate+" -> app.projectCall("plate.add"); "plate-" -> app.projectCall("plate.delete", jobj("plate" to plate))
            "copies" -> { gizmo(null); tool = "copies" }
            "mirror" -> { gizmo(null); tool = if (tool == id) null else id }
            "tip" -> { gizmo(null); input("rotation", 0, 90.0) }
            "split" -> { gizmo(null); org.orcaport.mobile.prepare.runMenu(app, "split:objects") }
            in GIZMOS -> gizmo(if (tool == id) null else id)
            "moves" -> { Native.previewSet("""{"toggle_option":0}"""); app.redraw() }
            else -> classic(id)
        }
    }
    override fun select(item: String?, piece: String?) { app.projectCall("selection.set", jobj("items" to JSONArray().apply { if (item != null) put(jobj("obj" to item.toInt(), "inst" to if (piece != null) 0 else -1, "vol" to (piece?.toInt() ?: -1))) })) }
    override fun item(id: String, what: String) {
        val sel = app.project.optJSONArray("selection").objects().any { it.optInt("obj") == id.toIntOrNull() }
        if (!sel) select(id)
        val w = what.split(' ')
        when (w[0]) {
            "edit" -> { gizmo(null); design.edit(id.toIntOrNull() ?: return) }
            "trash" -> { gizmo(null); app.projectCall("selection.delete") }
            "hide" -> app.projectCall("object.printable", jobj("obj" to id.toInt(), "printable" to !(app.project.optJSONArray("objects").objects().getOrNull(id.toInt())?.optBoolean("printable", true) ?: true)))
            "menu" -> app.scope.launch { kotlinx.coroutines.delay(150); menuAt = w[1].toFloat() to w[2].toFloat() }
            "copy" -> app.projectCall("objects.instances", jobj("delta" to 1)); "fewer" -> app.projectCall("objects.instances", jobj("delta" to -1))
            "turn" -> input("rotation", 2, w[1].toDouble())
            "mirror" -> org.orcaport.mobile.prepare.runMenu(app, "mirror:${w[1]}")
            "Place" -> input("position", "XYZ".indexOf(w[1]), w[2].toDouble()); "Size" -> input("size", "XYZ".indexOf(w[1]), w[2].toDouble()); "Scale" -> input("scale", "XYZ".indexOf(w[1]), w[2].toDouble()); "Turn" -> input("absolute_rotation", "XYZ".indexOf(w[1]), w[2].toDouble())
            else -> classic()
        }
    }
    private fun input(field: String, axis: Int, value: Double) = app.projectCall("gizmo.input", jobj("field" to field, "axis" to axis, "value" to value, "coords" to "world", "uniform" to proportions))
    /** another printer starts with its standard quality, not with the first one of the alphabet */
    var wantStandard = false
    override fun choosePrinter(id: String) { wantStandard = true; app.selectPreset("printer", id) }
    private fun standard() { if (!wantStandard) return; wantStandard = false; val a = JSONArray(Lookkit.ask("qualities", jobj("presets" to (presets.optJSONArray("presets") ?: return), "nozzle" to presets.optDouble("nozzle", 0.4)).toString()) ?: return).objects(); a.firstOrNull { it.optString("id") == "standard" }?.optString("preset")?.takeIf { it != presets.optString("selected") }?.let { app.selectPreset("print", it) } }
    override fun chooseMaterial(id: String, slot: Int) { app.selectPreset("filament", id, slot) }
    override fun quality(id: String) { step("Quality"); app.selectPreset("print", id) }
    override fun supports(auto: Boolean) { step("Supports");
        // what the parts have for themselves would win
        if (profileState.optJSONArray("parts").objects().any { it.optJSONObject("values")?.has("enable_support") == true }) app.call("strength.set", jobj("parts_drop" to JSONArray(listOf("enable_support", "support_type")))) { if (it is JSONObject) app.presets = it }
        if (auto) put("print", "support_type", "tree(auto)"); put("print", "enable_support", if (auto) "1" else "0") }
    override fun ask(ask: Ask?) { question = ask }
    override fun fix(id: String) {
        if (mode == Mode.Easy && easy.fix(id)) return
        when (id.substringBefore(':')) {
            "supports-slice" -> { supports(true); app.scope.launch { kotlinx.coroutines.delay(300); app.slice() } }
            "colors", "colors-place" -> { app.colorPlace = id == "colors-place"; app.colorAsk = true }
            "cost-colors" -> { back(); app.colorAsk = true }
            "cost-supports" -> { go(Step.Settings); group("supports") }
            "slice-cost" -> app.slice()
            "check-set" -> { val (key, value) = id.substringAfter(':').split(':', limit = 2); app.call("config.set", jobj("type" to "print", "key" to key, "value" to value)) { app.slice() } }
            "wiki" -> app.wikiPage(id.substringAfter(':'))
            "examples" -> app.examples.show(learn = true)
            "examples-objects" -> app.examples.show(learn = false)
            "examples-menu" -> app.examples.show()
            "examples-off" -> app.examples.closeInvite()
            "supports-on" -> supports(true); "arrange" -> app.projectCall("arrange", jobj("plate" to plate)); "arrange-all" -> app.projectCall("arrange"); "own-off" -> ownOff(); "lay-flat" -> { selectAll(); go(Step.Model); gizmo("layflat") }; "cut" -> classic("cut")
            "shrink" -> { val o = id.substringAfter(':').toInt(); val h = check.optJSONArray("parts").objects().firstOrNull { it.optInt("obj") == o }?.optDouble("height") ?: return; select("$o"); app.projectCall("gizmo.input", jobj("field" to "scale", "axis" to 2, "value" to kotlin.math.floor(check.optDouble("height") / h * 100), "coords" to "world", "uniform" to true)) }
        }
    }
    /** parts with values of their own; which filament they use is not one, and a modifier is there to have some */
    private fun own(x: JSONObject) = (x.optJSONArray("categories")?.length() ?: 0) > 0
    private fun ownValues(all: List<JSONObject>) = all.indices.filter { i -> own(all[i]) || all[i].optJSONArray("volumes").objects().any { it.optString("type") == "part" && own(it) } }
    private fun ownOff() = app.scope.launch {
        try {
            val all = app.project.optJSONArray("objects").objects()
            for (o in ownValues(all)) for (v in listOf(-1) + all[o].optJSONArray("volumes").objects().let { l -> l.indices.filter { l[it].optString("type") == "part" } }) app.engine.call("objconfig.reset", jobj("obj" to o, "vol" to v, "key" to "", "all" to true))
            app.project = app.engine.obj("project.state")
        } catch (e: Exception) { app.toast = e.message }
    }
    private fun selectAll() { if ((app.project.optJSONArray("selection")?.length() ?: 0) == 0) select("0") }
    override fun group(id: String) { group = id; openKey = null }
    override fun openSetting(key: String?) { openKey = key }
    private fun put(home: String, key: String, value: String) = app.call("config.set", jobj("type" to home, "key" to real(key), "value" to value).apply { if (home == "filament") put("index", 0) }) { refreshValues() }
    override fun set(key: String, value: Float) {
        val d = MIDDLE.flatMap { it.defs }.firstOrNull { it.keys[0] == key } ?: return; val x = groups.flatMap { it.settings }.firstOrNull { it.key == key } ?: return
        if (key == "curr_bed_type") { app.presets.optJSONObject("printer")?.optJSONObject("bed_type")?.optJSONArray("types").objects().getOrNull(value.toInt())?.let { t -> app.call("presets.bed_type", jobj("value" to t.optInt("value"))) { if (it is JSONObject) app.presets = it } }; return }
        val text = when (d.kind) { Setting.Kind.Choice -> d.options.getOrNull(value.toInt())?.second ?: return; Setting.Kind.Switch -> if (value > 0) "1" else "0"; Setting.Kind.Number -> number(value, d.decimals).replace("−", "-") + if (now(key)?.endsWith("%") == true) "%" else "" }
        if (x.value != value) { step(if (key == "brim_type") "Hold on the plate" else x.name); for (k in d.keys) put(d.home, k, text); bench.model.HOLDS[key]?.let { (k, v) -> put(d.home, k, v) } }
    }
    /** A material can leave a setting to the printer or to the print: the value that is shown then is not its own, so it goes back as a whole. A preset of one's own without a maker has only what was saved. */
    private fun noOwn(k: String) = app.scope.launch {
        fun q(to: String) = jobj("type" to "filament", "key" to k, "to" to to)
        try { runCatching { app.engine.call("config.reset", q("system")) }.getOrElse { app.engine.call("config.reset", q("saved")) }; refreshValues() } catch (e: Exception) { app.toast = e.message }
    }
    override fun reset(key: String?) {
        if (key == "scope") { val id = pro.scope ?: return; app.call("objconfig.reset", jobj("obj" to id.substringBefore('/').toInt(), "vol" to id.substringAfter('/', "-1").toInt(), "key" to "", "all" to true)) { app.scope.launch { pro.scope(id) }; app.call("project.state") { p -> if (p is JSONObject) app.project = p } }; return }
        if (key == null && mode == Mode.Pro && question == null) { app.call("presets.discard", jobj("type" to ProSettings.TYPES.getValue(rawTab))) { if (it is JSONObject) app.presets = it }; return }
        for (x in groups.flatMap { it.settings }) if (x.changed && (key == null || x.key == key)) { val home = MIDDLE.flatMap { it.defs }.first { it.keys[0] == x.key }; if (home.home != "project") for (k in home.keys + listOfNotNull(bench.model.HOLDS[x.key]?.first)) if (k.startsWith("filament_")) noOwn(k) else preset(k)?.let { put(home.home, k, it) } } }
    override fun layer(to: Int) { layer = to; range() }
    override fun fromLayer(from: Int) { lowLayer = from; range() }
    private fun range() { move = 1f; Native.previewSet(jobj("layer_range" to JSONArray().put(lowLayer - 1).put(layer - 1)).toString()); app.redraw() }
    override fun colorBy(by: ColorBy) { Native.previewSet(jobj("view_type" to VIEWS.getValue(by)).toString()); app.redraw() }
    override fun showKind(id: String) {
        val family = mapOf("walls" to listOf("outer", "inner", "gap", "overhang"), "surfaces" to listOf("solid", "top", "bottom", "ironing", "bridge", "innerbridge"), "supports" to listOf("support", "supportface", "supporttransition"), "other" to listOf("brim", "skirt", "tower", "custom", "mixed"))[id] ?: listOf(id)
        if (id == "travel") Native.previewSet("""{"toggle_option":0}""") else { val r = app.preview.optJSONArray("roles").objects().associateBy { it.optInt("role") }; val on = ROLES.filter { it.id in family }.mapNotNull { r[it.number] }; val any = on.any { it.optBoolean("visible", true) }; for (x in on) if (x.optBoolean("visible", true) == any) Native.previewSet(jobj("toggle_role" to x.optInt("role")).toString()) }
        app.redraw()
    }
    override fun move(at: Float) { val f = app.preview.optJSONArray("full_range") ?: return; val to = if (at < 0) 0f else at; move = to; Native.previewSet(jobj("view_range" to JSONArray().put(f.optInt(0)).put((f.optInt(0) + to * (f.optInt(1) - f.optInt(0))).roundToInt())).toString()); app.redraw() }
    override fun option(id: String, on: Boolean) { when (id) { "uniform" -> proportions = on; "inches" -> app.inches(on) } }
    override fun sheet() { sheetLarge = !sheetLarge }
    override fun plate(index: Int) { app.projectCall("plate.select", jobj("plate" to index)) }

    /** a wide window shows the present screens themselves: nothing to change to */
    var wide = false
    override fun classic(about: String) {
        if (about == "doctor") { app.doctor = true; return }
        if (about.startsWith("unit-")) { app.units.act(about.removePrefix("unit-")); return }
        if (about == "station") { tool = null; app.openStation(); return }
        if (wide) { when (about) { "settings" -> app.editing = "print"; "connection" -> app.openPrinterHost(); "device" -> app.tab = MainTab.Device; "sites" -> app.tab = MainTab.Models; "off" -> { page = Page.Path; app.useNewLook(false) }; else -> OLD_TOOLS[about]?.let { app.tab = MainTab.Prepare; app.gizmo = it } }; return }
        when (about) {
            "settings" -> { app.editing = "print"; return }
            "connection" -> { app.openPrinterHost(); return }
            "device" -> { app.tab = MainTab.Device; app.single = "Device" }
            "off" -> { page = Page.Path; app.useNewLook(false); return }
            "sites" -> { app.examples.aside(); app.tab = MainTab.Models; app.single = "Find a model" }
            else -> { app.tab = if (step == Step.Preview && about.isEmpty()) MainTab.Preview else MainTab.Prepare; app.gizmo = OLD_TOOLS[about] }
        }
        tool = null; app.classic = true
    }

    companion object {
        /** what each kind of plugin gets to see or do */
        private val REACH = mapOf("printer-connection" to listOf(Reach.Network, Reach.Printer), "pages" to listOf(Reach.Project, Reach.Page), "analysis" to listOf(Reach.Project), "importer" to listOf(Reach.ChangeProject, Reach.Files), "exporter" to listOf(Reach.Project, Reach.Files), "visualization" to listOf(Reach.Project, Reach.Page),
            "script" to listOf(Reach.ChangeProject), "slicing-pipeline" to listOf(Reach.Lines), "resource-texture" to listOf(Reach.ChangeProject, Reach.Files))
        /** tools that use a handle of the 3D view */
        val GIZMOS = mapOf("move" to "Move", "turn" to "Rotate", "size" to "Scale", "layflat" to "Lay on face")
        /** tools the present screen has */
        val OLD_TOOLS = mapOf("cut" to "Cut", "paintsupports" to "Support painting", "paintseam" to "Seam painting", "paintcolor" to "Color painting", "text" to "Text shape", "heights" to "Variable layer height", "measure" to "Measure", "combine" to "Mesh boolean", "fuzzy" to "Fuzzy skin painting", "paintironing" to "Ironing painting", "assemble" to "Assemble")
        val VIEWS = mapOf(ColorBy.Kind to 1, ColorBy.Speed to 3, ColorBy.Height to 5, ColorBy.Flow to 7, ColorBy.Heat to 12, ColorBy.Material to 2)
    }
}

/** What a part is called: its file, without the ending. */
private fun partName(o: JSONObject) = o.optString("name").replace(Regex("\\.(stl|3mf|obj|step|stp|amf|svg)$", RegexOption.IGNORE_CASE), "")

private fun readCost(j: JSONObject): Cost {
    fun JSONObject.text(k: String) = if (isNull(k)) null else optString(k)
    fun field(f: JSONObject) = CostField(f.optString("id"), f.optString("label"), f.optString("value"), f.optString("unit"), f.optString("hint"))
    fun texts(a: JSONArray?) = List(a?.length() ?: 0) { a!!.optString(it) }
    j.text("none")?.let { return Cost("–", "", "", none = it) }
    return Cost(
        j.optString("line"), j.optString("total"), j.optString("currency"), j.optString("about"), j.optString("missing"), j.text("each"), j.optString("time"), j.optString("old"),
        j.optJSONArray("bar").objects().map { CostShare(it.optString("name"), it.optDouble("share").toFloat(), it.optString("percent"), it.optString("role")) },
        j.optJSONArray("items").objects().map { i -> CostItem(i.optString("id"), i.optString("name"), i.optString("role"), colorOf(i.text("color")), i.text("amount"), i.optString("how"), i.optString("from"), i.optString("source"),
            i.optJSONArray("lines").let { a -> List(a?.length() ?: 0) { texts(a!!.optJSONArray(it)) } }, i.optJSONArray("fields").objects().map(::field), i.optString("note"), i.optBoolean("easy"),
            i.optJSONObject("all")?.let { Triple(it.optString("id"), it.optString("label"), it.optBoolean("on")) }, i.optString("button"), i.text("spool")?.let { it to i.optString("spool_button") }) },
        j.optJSONArray("objects").objects().map { CostObject(it.optString("name"), it.optInt("count"), it.optString("grams"), it.optString("amount"), it.text("each")) }, j.optString("objects_note"),
        j.optJSONArray("waste").objects().map { CostWaste(it.optString("id"), it.optString("text"), it.optString("button")) },
        j.optJSONObject("sell")?.text("amount"), j.optJSONObject("sell")?.optJSONObject("field")?.let(::field), j.optJSONArray("currencies").let { a -> List(a?.length() ?: 0) { a!!.getJSONArray(it).let { c -> c.getString(0) to c.getString(1) } } }, more = j.optString("more"), short = j.optJSONArray("short").objects().map { it.optInt("slot") to it.optString("text") },
    )
}
