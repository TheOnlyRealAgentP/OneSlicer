package bench.model

import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import bench.parts.Draw
import bench.parts.HistoryItem
import bench.parts.LessonStep
import bench.parts.LineKind
import bench.scene.Eye
import bench.scene.P3
import bench.theme.Look

/** The path of every print. */
enum class Step(val title: String) { Model("Prepare"), Settings("Settings"), Preview("Preview"), Print("Print") }

/**
 * The filament unit of the printer. [say]: "1 CFS", empty for none, null when nobody was asked yet. [ask]: a connected printer has another one than was chosen.
 * [take]: it has told what is loaded. [order]: the order of the filaments decides about the slots. [changed]: what hangs there now instead of what was taken over
 */
@Immutable data class UnitRows(val say: String?, val why: String, val builtIn: Boolean, val ask: String?, val take: Boolean, val order: Boolean, val tools: Boolean, val changed: List<String>)

/** How much is shown. It never changes a value. */
enum class Mode(val title: String) { Easy("Easy"), Intermediate("Intermediate"), Pro("Pro") }

/** What fills the window. [Path] is the 3D view with the four steps, everything else comes back to it. */
enum class Page { Path, Welcome, Sites, Site, Learn, Look, LookOwn, Plugins, Design, Make, Command, Calibration, Cost, Spools, Prints, Compare }

enum class Load { Closed, Open, Delta }
enum class Ready { Ready, Printing, Finished, Offline, Attention }

/** A filament where it hangs: slot 0 is the spool at the back, 1.. the slots of a changer. */
@Immutable data class Spool(val slot: Int, val type: String, val maker: String, val color: Color, val colorName: String, val gramsLeft: Int? = null)

@Immutable
data class Printer(
    val id: String, val name: String, val nozzle: Float, val size: P3, val build: Load, val ready: Ready = Ready.Ready, val minutesLeft: Int = 0, val percent: Int = 0,
    val job: String? = null, val spools: List<Spool> = emptyList(), val via: String = "", val nozzleNow: Int = 0, val bedNow: Int = 0,
)

@Immutable
data class Material(val id: String, val type: String, val maker: String, val color: Color, val colorName: String, val nozzle: Int, val bed: Int, val traits: String, val pricePerKg: Float = 20f)

/** A model on the plate and the parts it is made of. */
@Immutable
data class Item(
    val id: String, val name: String, val shape: String, val x: Float, val y: Float, val turn: Float = 0f, val size: P3, val lo: P3 = P3(-size.x / 2, -size.y / 2, 0f), val color: Color? = null, val selected: Boolean = false,
    val parts: List<Piece> = emptyList(), val ownSettings: Int = 0, val problem: String? = null, val copies: Int = 1, val shown: Boolean = true, val grams: Float = 0f, val triangles: Int = 0, val supports: Boolean = false, val blocked: Boolean = false,
    /** where the copies stand */
    val more: List<Pair<Float, Float>> = emptyList(),
    val z: Float = 0f, val scale: P3 = P3(100f, 100f, 100f), val tilt: Pair<Float, Float> = 0f to 0f,
)

enum class PieceKind { Solid, Modifier, Negative, SupportsHere, NoSupports, Text }
@Immutable data class Piece(val id: String, val name: String, val kind: PieceKind, val ownSettings: Int = 0, val selected: Boolean = false)

/** Where a file came from, and what its maker allows. */
@Immutable data class Origin(val site: String?, val address: String?, val author: String?, val license: String?, val allows: String?)

// ---- settings --------------------------------------------------------------------------------------------------------

@Immutable data class Quality(val id: String, val name: String, val layer: Float, val preset: String)
/** What the part has to stand: one of five. [line] says what it is for, [known] time and grams of this plate where they are known. */
@Immutable data class Strength(val id: String, val name: String, val walls: Int, val infill: Int, val line: String, val on: Boolean = false, val known: String = "", /** which of lookkit's patterns of infill */ val pattern: Int = 0)
/** What it has to do beside that; several can be on. [off]: why it can do nothing now. */
@Immutable data class Extra(val id: String, val name: String, val line: String, val on: Boolean = false, val off: String = "", val note: String = "")
/** One setting that comes from the strength or an extra. [plain] and [group]: its name and place in Intermediate, if it has one. */
@Immutable data class ProfileLine(val key: String, val of: String, val name: String, val plain: String, val group: String, val was: String, val to: String, val now: String, val unit: String, val number: Boolean, val by: String, val state: State, val own: String = "") { enum class State { On, Off, Hand } }
/** One way how supports come off (easy.rs, come_off.rs). */
@Immutable data class Way(val id: String, val name: String, val line: String, val on: Boolean = false)
/** "Shelf bracket has its own: 4 walls", and the button that puts [strength] onto it too ("": there is none). */
@Immutable data class OwnStrength(val text: String, val button: String, val strength: String)
/** The strengths and extras and what they set (lookkit/src/easy.rs says all of it). */
@Immutable data class Profile(
    val strengths: List<Strength> = emptyList(), val off: String = "", val extras: List<Extra> = emptyList(), val lines: List<ProfileLine> = emptyList(), val changed: Boolean = false, /** "Strong + Watertight" */ val title: String = "",
    /** "Strong, changed" */ val name: String = "", /** "9 settings changed" */ val count: String = "", /** where it stands (strength, extras, lines) and the sentence */ val notes: List<Pair<String, String>> = emptyList(), val open: Boolean = false,
    /** how supports come off, only when there are some */ val ways: List<Way> = emptyList(), val waysChanged: Boolean = false,
    /** parts that bring their own walls and infill (own.rs) */ val own: OwnStrength? = null,
) { val strength get() = strengths.firstOrNull { it.on } }

/** A setting in plain words. [keys] are the engine's names; the first one is shown and compared, the others follow it. */
@Immutable
data class Setting(
    val keys: List<String>, val name: String, val note: String, val draw: Draw, val kind: Kind, val value: Float, val preset: Float, val unit: String = "", val decimals: Int = 0,
    val from: Float = 0f, val to: Float = 100f, val step: Float = 1f, val label: Int = 5, val options: List<String> = emptyList(), val enabled: Boolean = true, val second: Float = 0f, val home: String = "print", /** the strength or extra its value comes from */ val by: String = "",
) {
    enum class Kind { Number, Switch, Choice }
    val key get() = keys.first()
    val changed get() = value != preset
    fun text(v: Float = value): String = when (kind) { Kind.Choice -> options.getOrElse(v.toInt()) { "" }; Kind.Switch -> if (v > 0) "On" else "Off"; Kind.Number -> number(v, decimals) }
}

@Immutable data class SettingGroup(val id: String, val name: String, val icon: ImageVector, val settings: List<Setting>)

fun number(v: Float, decimals: Int): String {
    var p = 1; repeat(decimals) { p *= 10 }
    val n = kotlin.math.round(kotlin.math.abs(v) * p).toLong()
    val s = if (decimals == 0) "$n" else "${n / p}.${(n % p).toString().padStart(decimals, '0')}"
    return if (v < 0 && n != 0L) "−$s" else s
}

/** One of the engine's settings as it is, for Pro. */
@Immutable
data class RawSetting(
    val tab: Tab, val page: String, val group: String, val key: String, val name: String, val value: String, val unit: String, val kind: RawKind, val options: List<String>, val help: String,
    /** what it was before it was changed */
    val old: String? = null,
    val enabled: Boolean = true,
    /** a value that may also be left to somebody else (a material's own retraction); true: it is */
    val none: Boolean? = null,
    /** also takes something else than digits, for example "110%" */
    val free: Boolean = false,
    /** the engine's word for a choice */
    val word: String = "",
    val id: String = "${tab.name}/$page/$group/$key",
    /** it is not among the others now; this is why */
    val hidden: String? = null,
    /** the engine's words for all [options], where they have drawings */
    val words: List<String> = emptyList(),
)

enum class Tab(val title: String) { Print("Process"), Material("Filament"), Printer("Printer") }
/** [Code] and [Own] have an editor of their own, opened with a press */
enum class RawKind { Number, Switch, Choice, Text, Color, Code, Own }

/** What the settings of Pro are for: the whole print, or one part of it with values of its own. */
@Immutable data class Scope(val id: String, val name: String, val own: Int, val inside: Boolean = false)
/** A test print that finds one value. */
@Immutable data class Calibration(val id: String, val name: String, val finds: String, val lands: String, val icon: ImageVector)

// ---- from slicing to the print ---------------------------------------------------------------------------------------

@Immutable
data class Sliced(val minutes: Int, val grams: Float, val meters: Float, val cost: Float, val layers: Int, val layerHeight: Float, val kinds: List<LineKind>, val materials: List<Pair<Material, Float>> = emptyList(), val pauses: List<Int> = emptyList(),
    /** the height each layer ends at; empty: all are equally high */
    val heights: List<Float> = emptyList(), val currency: String = "€") {
    fun height(layer: Int): Float = heights.getOrNull(layer - 1) ?: (layer * layerHeight)
}

enum class ColorBy(val title: String) { Kind("Line type"), Speed("Speed"), Height("Layer height"), Flow("Flow"), Heat("Temperature"), Material("Material") }

@Immutable data class Running(val percent: Int, val minutesLeft: Int, val minutesGone: Int, val layer: Int, val layers: Int, val nozzle: Pair<Int, Int>, val bed: Pair<Int, Int>, val chamber: Int?, val fan: Int, val speed: Int, val grams: Float, val gramsAll: Float, val heat: List<Float>, val bedHeat: List<Float>, val ends: String, val paused: Boolean = false)

// ---- everything around it --------------------------------------------------------------------------------------------

@Immutable data class Site(val id: String, val name: String, val host: String, val note: String, val start: String)
@Immutable data class Plugin(val id: String, val name: String, val author: String, val version: String, val what: String, val reach: List<Reach>, val on: Boolean, val kind: String, val own: Boolean = false, val problem: String? = null)
enum class Reach(val title: String, val note: String, val strong: Boolean) {
    Project("Reads the project", "Models, plates and settings of what is open", false),
    ChangeProject("Changes the project", "May move, add and remove models and settings", true),
    Lines("Changes the print", "May change the finished lines before they are saved", true),
    Files("Files", "Only the folder of the plugin", false),
    Network("Network", "May talk to other devices and to the internet", true),
    Printer("Printer", "May send commands to a printer", true),
    Page("Own page", "Shows a page of its own in the app", false),
}
@Immutable data class Lesson(val id: String, val name: String, val about: String, val minutes: Int, val steps: List<LessonStep>, val done: Int = 0, val group: String, val icon: ImageVector)
@Immutable data class Recent(val name: String, val whenText: String, val detail: String, val shape: String)

/** [ofFile]: it is about the finished print file, not about what is on the plate */
@Immutable data class NoticeInfo(val tone: bench.parts.Tone, val title: String, val text: String, val fixes: List<FixInfo>, val show: String? = null, val ofFile: Boolean = false)
@Immutable data class FixInfo(val id: String, val text: String, val main: Boolean = false, val icon: ImageVector? = null)

/** A question over the page: a sheet on phones, a dialog elsewhere. */
sealed interface Ask {
    /** a model came in: from a site, from another app, or tapped on the plate */
    @Immutable data class PrintOrEdit(val name: String, val detail: String, val shape: String, val origin: Origin, val mode: Mode) : Ask
    /** Pro only: how a mesh is made ready for editing */
    @Immutable data class Prepare(val name: String, val triangles: Int, val found: String, val choice: Int = 0, val remember: Boolean = false) : Ask
    /** what is done to a model before it is edited, step by step; [tolerance] and [unit] are places in their lists, 0: found automatically */
    @Immutable data class PrepareSteps(val name: String, val repair: Boolean = true, val faces: Boolean = true, val tolerance: Int = 0, val unit: Int = 0, val withUnit: Boolean = false, val remember: Boolean = false) : Ask {
        companion object { val TOLERANCES = listOf("Automatic", "0.01", "0.05", "0.1"); val UNITS = listOf("Automatic", "mm", "in", "m") }
    }
    @Immutable data class PickPrinter(val current: String) : Ask
    @Immutable data class PickMaterial(val current: String, val slot: Int = 0) : Ask
    @Immutable data class Customized(val changes: List<Change>) : Ask
    /** every setting that the strength and the extras changed: the state has them */
    data object WhatChanges : Ask
    /** "What is it for?", and the time a print has to be ready; the state has both */
    @Immutable data class WhatFor(val pick: String? = null) : Ask
    data object ReadyBy : Ask
    /** a strength would replace values that were set by hand; [act] is done when the person says so */
    @Immutable data class Replace(val say: String, val values: List<Change>, val act: String) : Ask
    /** which spool of "My spools" hangs in a filament slot, counted from 1 */
    @Immutable data class PickSpool(val slot: Int, val filament: String, val now: String?, val list: List<SpoolChoice>, /** which spool a print in the list was made with */ val print: String? = null) : Ask
}
@Immutable data class Change(val name: String, val from: String, val to: String, val unit: String, val key: String)

// ---- designing -------------------------------------------------------------------------------------------------------

@Immutable
data class DesignState(
    val name: String, val history: List<HistoryItem>, val selected: String?, val tool: String? = null, val sketch: Boolean = false, val sizeOpen: String? = null, val typed: String = "", val rules: List<String> = emptyList(), val free: Int = 0, val marker: Int = history.size,
    val shape: String = "plate",
)

/** One line of the check before slicing. */
@Immutable data class CheckLine(val good: Boolean, val name: String, val note: String)
/** What the colors of the preview mean when they stand for values. */
@Immutable data class Ramp(val from: String, val to: String, val unit: String, val colors: List<Color> = emptyList())
/** Where the last shown line ends, and how it is printed. */
@Immutable data class Needle(val at: P3, val name: String, val values: List<Pair<String, String>>)

/** Parts of the app that need something behind them. What is missing is not offered. */
enum class Has { Calibration, Learn, Plugins, Search, Design, Sites, Fleet, Classic, Handles, Station, Spools, Colors }

/** Everything a screen can show. It is made by the engine's side and only shown here. */
@Immutable
data class UiState(
    val look: Look = Look(),
    /** the program itself is under these pages and can be seen beside them (the wide arrangement) */
    val over: Boolean = false,
    val mode: Mode = Mode.Easy,
    val page: Page = Page.Path,
    val step: Step = Step.Model,
    val project: String = "Untitled",
    val saved: Boolean = true,
    val canUndo: Boolean = false,
    val canRedo: Boolean = false,
    val items: List<Item> = emptyList(),
    val plates: Int = 1,
    val plate: Int = 0,
    val eye: Eye? = null,
    val tool: String? = null,
    val printer: Printer,
    val printers: List<Printer> = emptyList(),
    val material: Material,
    val materials: List<Material> = emptyList(),
    val qualities: List<Quality> = emptyList(),
    val quality: String = "",
    /** several colors through one nozzle: where the old color goes, and what that throws away ("" before slicing) */ val oldColor: Pair<String, String>? = null,
    val profile: Profile = Profile(),
    /** what Easy has beside quality and strength */
    val easy: Easy = Easy(),
    val readyBy: ReadyBy? = null,
    /** the part is colored right now */
    val colors: Colors? = null,
    /** what of Easy the search found: where it leads, its name and what it is */
    val easyHits: List<Triple<String, String, String>> = emptyList(),
    val supportsAuto: Boolean = true,
    val supportsNote: String = "",
    val groups: List<SettingGroup> = emptyList(),
    val group: String = "",
    val open: String? = null,
    val changes: List<Change> = emptyList(),
    val raw: List<RawSetting> = emptyList(),
    val rawTab: Tab = Tab.Print,
    val rawPage: String = "",
    val search: String = "",
    val onlyChanged: Boolean = false,
    val scope: String? = null,
    val scopes: List<Scope> = emptyList(),
    /** the answer to [search]: ids of [raw], the best first; nothing: not asked */
    val hits: List<String>? = null,
    /** the setting somebody was led to */
    val lit: String? = null,
    /** the print presets by id and name */
    val presets: List<Pair<String, String>> = emptyList(),
    /** the materials of this print, and whose settings are shown */
    val loaded: List<Material> = emptyList(), val rawSlot: Int = 0,
    val nozzles: Int = 1, val rawNozzle: Int = 0,
    val calibrations: List<Calibration> = emptyList(),
    /** what [sliced] shows was made with other settings */
    val stale: Boolean = false,
    /** it is a print file that was opened: there is nothing to slice, only to look at */
    val opened: Boolean = false,
    val sliced: Sliced? = null,
    val slicing: Int? = null,
    val slicingText: String = "",
    val layer: Int = 0,
    val fromLayer: Int = 1,
    val colorBy: ColorBy = ColorBy.Kind,
    val move: Float = 1f,
    val code: List<String> = emptyList(),
    val running: Running? = null,
    val slots: Map<Int, Int> = emptyMap(),
    val options: Map<String, Boolean> = emptyMap(),
    val notices: List<NoticeInfo> = emptyList(),
    val ask: Ask? = null,
    val cost: Cost? = null,
    val spools: Spools? = null,
    val prints: Prints? = null,
    val compare: Compare? = null,
    /** the filament unit of the printer; nothing where there is none to choose */
    val unit: UnitRows? = null,
    /** the filaments of the project with the spools that hang there */
    val hung: List<SpoolSlot> = emptyList(),
    val lesson: Lesson? = null,
    val lessonStep: Int = 0,
    val lessons: List<Lesson> = emptyList(),
    val recents: List<Recent> = emptyList(),
    val sites: List<Site> = emptyList(),
    val site: String? = null,
    val plugins: List<Plugin> = emptyList(),
    val plugin: String? = null,
    val welcome: Int = 0,
    val welcomeSearch: String = "",
    val design: DesignState? = null,
    /** the design tool of the app; [design] is the example in the pictures */
    val cad: CadState? = null,
    /** the maker that is open, on its page */
    val make: MakeState? = null,
    val sheetLarge: Boolean = false,
    val has: Set<Has> = emptySet(),
    /** how many useful objects and guides there are; nothing until they are read, or where there are none */
    val shelf: Pair<Int, Int>? = null,
    val checks: List<CheckLine> = emptyList(),
    /** the box around the selection, in the coordinates of the plate */
    val box: Pair<P3, P3>? = null,
    val ramp: Ramp? = null,
    /** the lines of the shown layer: how many, and the one shown last */
    val moves: Int = 0,
    val needle: Needle? = null,
    /** where a print can be sent; nothing: it is saved as a file */
    val sendsTo: String? = null,
    /** the slicer's web page may print through this device right now */
    val station: Boolean = false,
    /** a printer of the Device page, which has a panel of its own for the start */
    val ownPrinter: String? = null,
    /** the printer tells what it does and takes a start (else its state is not shown) */
    val connected: Boolean = true,
    val corner: Pair<Float, Float> = 0f to 0f, val count: Pair<Float, Float> = 0f to 0f,
    val keepProportions: Boolean = true,
) {
    val selected get() = items.firstOrNull { it.selected }
    val site1 get() = sites.firstOrNull { it.id == site }
}

/**
 * Everything a screen can ask for. One function for each thing a person can do, so this is also the list of what the
 * engine has to offer (see DESIGN.md, "What the engine has to offer").
 */
interface Actions {
    fun look(look: Look) {}
    /** "save" a look ([text]: its lines) as a file, or "open" one */
    fun lookFile(what: String, text: String) {}
    fun mode(mode: Mode) {}
    fun go(step: Step) {}
    fun page(page: Page, about: String? = null) {}
    fun back() {}
    fun main() {}
    fun stop() {}
    fun open() {}
    /** the settings of a print file as presets of one's own */
    fun settingsFile() {}
    fun save(how: String = "") {}
    fun undo() {}
    fun redo() {}
    fun tool(id: String?) {}
    fun select(item: String?, piece: String? = null) {}
    fun item(id: String, what: String) {}
    fun choosePrinter(id: String) {}
    fun chooseMaterial(id: String, slot: Int = 0) {}
    fun quality(id: String) {}
    fun strength(id: String) {}
    fun extra(id: String, on: Boolean) {}
    /** how supports come off */
    fun way(id: String) {}
    /** "for" a use, "pull", "more", "back", "copies", "fill", "seam", "by" and what belongs to it, "wrong" */
    fun easy(what: String, about: String = "") {}
    /** "Colors": "open", "done", "slot", "tool", "angle", "from", "list", "pick", "alike", "go", "height", "part", "undo", "clear", "hint", "old", "brush" */
    fun colors(what: String, about: String = "") {}
    /** [to]: "on", "off" (as the preset has it) or a number. Says what is wrong with it. */
    fun profileLine(key: String, of: String, to: String): String? = null
    fun profileOpen(open: Boolean) {}
    /** what [Ask.Replace] asked for is done */
    fun replace(act: String) {}
    /** to the place of a setting: in its group, or in Pro when only Pro has it */
    fun findSetting(key: String, group: String, material: Boolean) {}
    fun supports(auto: Boolean) {}
    fun ask(ask: Ask?) {}
    fun answer(what: String) {}
    fun fix(id: String) {}
    fun group(id: String) {}
    fun openSetting(key: String?) {}
    fun set(key: String, value: Float) {}
    fun reset(key: String?) {}
    fun rawTab(tab: Tab) {}
    fun rawPage(page: String) {}
    /** [id]: of a [RawSetting]; false: not a value for it */
    fun setRaw(id: String, value: String): Boolean = true
    fun resetRaw(id: String) {}
    /** leave it to somebody else, or give it a value of its own */
    fun leaveRaw(id: String, on: Boolean) {}
    fun editRaw(id: String) {}
    /** from a search: the settings open at this one */
    fun showRaw(id: String) {}
    fun rawSlot(index: Int) {}
    fun rawNozzle(index: Int) {}
    fun scope(id: String?) {}
    /** add, remove, color */
    fun filament(what: String, index: Int) {}
    fun slice(all: Boolean = false) {}
    /** to the printer it is connected with */
    fun print() {}
    fun choosePreset(id: String) {}
    fun calibrate(id: String) {}
    fun search(text: String) {}
    fun onlyChanged(on: Boolean) {}
    fun layer(to: Int) {}
    fun fromLayer(from: Int) {}
    fun colorBy(by: ColorBy) {}
    fun showKind(id: String) {}
    fun move(at: Float) {}
    fun slot(material: Int, slot: Int) {}
    fun option(id: String, on: Boolean) {}
    /** a number of "What it costs"; what is wrong with it, or nothing */
    fun cost(field: String, text: String): String? = null
    /** "My spools" and "Prints" (lookkit/src/stock.rs): what is wanted, of which one, and with what */
    fun shelf(what: String, id: String = "", text: String = "") {}
    /** kind, pick, start, stop, use */
    fun compare(what: String, id: String = "") {}
    /** a typed value of a spool or a print; what is wrong with it, or nothing */
    fun shelfSet(field: String, text: String): String? = null
    /** a new spool out of the form; what is wrong: the field and a sentence */
    fun spoolAdd(color: String, price: String, full: String, count: Int, hang: Boolean): Pair<String, String>? = null
    /** "csv" or "text" */
    fun costSave(kind: String) {}
    fun pause() {}
    fun lesson(id: String?, step: Int = 0) {}
    fun plugin(id: String?, on: Boolean? = null) {}
    fun welcome(step: Int) {}
    fun welcomeSearch(text: String) {}
    /** a maker: "open" with its id, "set" with "key=value", "picture", "crop" with four numbers, "left", "right", "mirror", "fit", "print", "close" */
    fun make(what: String, about: String = "") {}
    fun design(what: String, about: String = "") {}
    fun sheet() {}
    fun plate(index: Int) {}
    /** the present screens, for what the new ones do not have yet; [about]: which tool or page */
    fun classic(about: String = "") {}
}
