package bench.screens

import bench.model.Units
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import androidx.compose.ui.text.drawText
import bench.APP_NAME
import bench.icons.AppMark
import bench.icons.Ico
import bench.icons.Icons
import bench.model.Actions
import bench.model.Has
import bench.model.Mode
import bench.model.Page
import bench.model.Step
import bench.model.UiState
import bench.parts.Btn
import bench.parts.BtnKind
import bench.parts.IconBtn
import bench.parts.Menu
import bench.parts.MenuItem
import bench.parts.ModeSwitch
import bench.parts.PathBar
import bench.parts.PathRail
import bench.parts.Push
import bench.parts.SearchField
import bench.parts.Stand
import bench.parts.Station
import bench.parts.Tool
import bench.parts.ToolColumn
import bench.parts.ToolRow
import bench.parts.Txt
import bench.parts.lessonTarget
import bench.parts.numbers
import bench.parts.press
import bench.parts.solid
import bench.parts.timeParts
import bench.platform.LocalPlatform
import bench.scene.SceneSpec
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Frame
import bench.theme.Gap
import bench.theme.Lanes
import bench.theme.LocalLanes
import bench.theme.LocalLook
import bench.theme.Side
import bench.theme.line

/** The room the system takes, in the direction of reading. */
class Bars(val start: Dp, val top: Dp, val end: Dp, val bottom: Dp)

@Composable
private fun PaddingValues.bars(): Bars { val d = LocalLayoutDirection.current; return Bars(calculateStartPadding(d), calculateTopPadding(), calculateEndPadding(d), calculateBottomPadding()) }

/** Gives a page its window: the lanes that follow from its size, and the room of the system's bars. [open]: what lies under it stays in sight. */
@Composable
fun Window(open: Boolean = false, content: @Composable (Lanes, Bars) -> Unit) {
    val bars = LocalPlatform.current.bars().bars()
    // A page with a ground of its own covers what is behind it for every finger and mouse button, too: what nothing on the page wants ends here.
    BoxWithConstraints(if (open) Modifier.fillMaxSize() else Modifier.fillMaxSize().background(Bench.colors.ground).pointerInput(Unit) {}) {
        val scale = LocalDensity.current.fontScale
        val lanes = remember(maxWidth, maxHeight, bars.top, bars.bottom, bars.start, bars.end, scale) { Lanes.of(maxWidth - bars.start - bars.end, maxHeight - bars.top - bars.bottom, scale) }
        CompositionLocalProvider(LocalLanes provides lanes) { content(lanes, bars) }
    }
}

/**
 * The stage every step stands on. The 3D view fills the window; tools, panel, path and main action lie on fixed lanes over
 * it, and what the eye looks at is centered in the part that stays free.
 *
 * [sheetPart]: how much of the height the panel takes where it is a sheet; [inset]: extra room inside the view (a scale).
 */
@Composable
fun Stage(
    s: UiState, a: Actions, tools: List<List<Tool>>, scene: (free: Rect, lanes: Lanes) -> SceneSpec?, main: @Composable (Modifier) -> Unit, modifier: Modifier = Modifier, foot: List<Tool> = emptyList(),
    active: String? = s.tool, onTool: (String) -> Unit = { a.tool(if (it == s.tool) null else it) }, sheetPart: Float = 0.5f, insetEnd: Dp = 0.dp, top: (@Composable () -> Unit)? = null,
    over: @Composable BoxScope.(SceneSpec, FreeRoom) -> Unit = { _, _ -> }, panel: (@Composable ColumnScope.() -> Unit)?,

) = Window(LocalPlatform.current.scene.under) { lanes, bars ->
    val c = Bench.colors
    val d = LocalDensity.current
    val left = LocalLook.current.leftHanded
    val ltr = LocalLayoutDirection.current == LayoutDirection.Ltr
    BoxWithConstraints(modifier.fillMaxSize()) {
        val w = maxWidth; val h = maxHeight
        val hasTools = tools.isNotEmpty() || foot.isNotEmpty()
        // ---- how much of the window stays free
        val topEdge = bars.top + if (lanes.frame == Frame.Low) 0.dp else lanes.top
        val mainRow = 72.dp * (1f + (lanes.textScale - 1f) * 0.5f)
        val toolRow = 58.dp * (1f + (lanes.textScale - 1f) * 0.45f)
        val below = when (lanes.frame) {
            Frame.Wide -> lanes.path + bars.bottom
            Frame.Low -> bars.bottom + if (hasTools) toolRow else 0.dp
            Frame.Tall -> lanes.path + bars.bottom + if (hasTools) toolRow else 0.dp
            Frame.Phone -> lanes.path + bars.bottom + mainRow + if (hasTools) toolRow else 0.dp
        }
        val sheet = if (lanes.sheet && panel != null) (h - topEdge - below) * (if (s.sheetLarge) 0.86f else sheetPart) else 0.dp
        val grown by animateFloatAsState(sheet.value, Bench.motion.panel())
        val toolLane = when { lanes.frame == Frame.Low -> lanes.left; lanes.frame == Frame.Wide && hasTools -> lanes.left; else -> 0.dp }
        val panelLane = if (panel != null || lanes.frame == Frame.Low) lanes.right else 0.dp
        val startLane = bars.start + if (left && !lanes.sheet) panelLane else toolLane
        val endLane = bars.end + if (left && !lanes.sheet) toolLane else panelLane
        val room = FreeRoom(if (ltr) startLane else endLane + insetEnd, topEdge, w - if (ltr) endLane + insetEnd else startLane, h - below - grown.dp)
        val free = with(d) { Rect(room.left.toPx(), room.top.toPx(), room.right.toPx(), room.bottom.toPx()) }
        val spec = scene(free, lanes)
        // ---- the 3D view under everything
        if (spec != null) {
            LocalPlatform.current.scene.View(spec, c, Bench.dark, Modifier.fillMaxSize())
            // numbers over the view keep their places in every reading direction
            CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) { Box(Modifier.fillMaxSize()) { if (!LocalPlatform.current.scene.numbers && spec.numbers && spec.plate.first > 0) PlateNumbers(spec); over(spec, room) } }
        }
        val go: (Step) -> Unit = { a.go(it) }
        val stations = stations(s)
        when (lanes.frame) {
            Frame.Wide -> {
                val toolSide = if (left) Alignment.TopEnd else Alignment.TopStart
                val panelSide = if (left) Alignment.TopStart else Alignment.TopEnd
                if (hasTools) Box(Modifier.align(toolSide).padding(top = topEdge, bottom = below).padding(start = bars.start, end = bars.end).width(lanes.left).fillMaxHeight()) {
                    ToolColumn(tools, active, onTool, Modifier.fillMaxSize(), if (left) Side.Start else Side.End, foot)
                }
                if (panel != null) Column(Modifier.align(panelSide).padding(top = topEdge, bottom = below).padding(start = bars.start, end = bars.end).width(lanes.right).fillMaxHeight().solid().background(c.panel).line(c.line, if (left) Side.End else Side.Start), content = panel)
                Row(Modifier.align(Alignment.BottomCenter).fillMaxWidth().solid().background(c.frame).line(c.line, Side.Top).padding(bottom = bars.bottom).padding(start = bars.start, end = bars.end).height(lanes.path)) {
                    val keys = @Composable { Box(Modifier.width(lanes.right).fillMaxHeight().line(c.line, if (left) Side.End else Side.Start).padding(horizontal = 10.dp), Alignment.Center) { main(Modifier.fillMaxWidth()) } }
                    if (left) keys()
                    PathBar(stations, s.step, go, Modifier.weight(1f).fillMaxHeight())
                    if (!left) keys()
                }
                Box(Modifier.fillMaxWidth().solid().background(c.frame).padding(top = bars.top)) { if (top != null) top() else TopStrip(s, a, lanes, Modifier.padding(start = bars.start, end = bars.end)) }
            }
            Frame.Low -> {
                Column(Modifier.align(if (left) Alignment.CenterEnd else Alignment.CenterStart).fillMaxHeight().solid().background(c.frame).line(c.line, if (left) Side.Start else Side.End).padding(start = if (left) 0.dp else bars.start, end = if (left) bars.end else 0.dp).padding(top = bars.top, bottom = bars.bottom).width(lanes.left)) {
                    MainMenu(s, a, Modifier.fillMaxWidth().height(48.dp))
                    PathRail(stations, s.step, go, Modifier.weight(1f).fillMaxWidth())
                }
                if (hasTools) Box(Modifier.align(Alignment.BottomStart).padding(start = startLane, end = endLane).padding(bottom = bars.bottom)) { ToolRow(tools + listOf(foot).filter { it.isNotEmpty() }, active, onTool) }
                Column(Modifier.align(if (left) Alignment.CenterStart else Alignment.CenterEnd).fillMaxHeight().solid().background(c.panel).line(c.line, if (left) Side.End else Side.Start).padding(start = if (left) bars.start else 0.dp, end = if (left) 0.dp else bars.end).padding(top = bars.top, bottom = bars.bottom).width(lanes.right)) {
                    if (top != null) top() else LowStrip(s, a)
                    Column(Modifier.weight(1f)) { if (panel != null) panel() }
                    Box(Modifier.background(c.frame).line(c.line, Side.Top).padding(Gap.s)) { main(Modifier.fillMaxWidth()) }
                }
            }
            Frame.Phone, Frame.Tall -> {
                Column(Modifier.align(Alignment.BottomCenter).fillMaxWidth()) {
                    if (panel != null && sheet > 0.dp) SheetFrame(a, Modifier.height(grown.dp), panel)
                    if (hasTools) ToolRow(tools + listOf(foot).filter { it.isNotEmpty() }, active, onTool)
                    Column(Modifier.fillMaxWidth().solid().background(c.frame).line(c.line, Side.Top).padding(bottom = bars.bottom)) {
                        if (lanes.frame == Frame.Phone) {
                            Box(Modifier.fillMaxWidth().height(mainRow).padding(horizontal = Gap.m), Alignment.Center) { main(Modifier.fillMaxWidth()) }
                            PathBar(stations, s.step, go, Modifier.fillMaxWidth().height(lanes.path), tight = true)
                        } else Row(Modifier.fillMaxWidth().height(lanes.path)) {
                            PathBar(stations, s.step, go, Modifier.weight(1f).fillMaxHeight(), tight = true)
                            Box(Modifier.widthIn(min = 200.dp, max = 260.dp).fillMaxHeight().padding(horizontal = Gap.s), Alignment.Center) { main(Modifier.fillMaxWidth()) }
                        }
                    }
                }
                Box(Modifier.fillMaxWidth().solid().background(c.frame).padding(top = bars.top)) { if (top != null) top() else NarrowStrip(s, a) }
            }
        }
    }
}

/** What stays free of the window, in dp from its left and top edge. */
class FreeRoom(val left: Dp, val top: Dp, val right: Dp, val bottom: Dp) { val width get() = right - left; val height get() = bottom - top }

@Composable
private fun SheetFrame(a: Actions, modifier: Modifier, panel: @Composable ColumnScope.() -> Unit) {
    val c = Bench.colors
    Column(modifier.fillMaxWidth().solid().background(c.panel, Corner.sheet).line(c.line, Side.Top)) {
        Box(Modifier.fillMaxWidth().height(16.dp).press({ a.sheet() }, label = "Make the panel larger or smaller"), Alignment.Center) { Box(Modifier.width(36.dp).height(3.dp).background(c.edge, Corner.mark)) }
        Column(Modifier.weight(1f), content = panel)
    }
}

/** The four stations with what is known about the job so far. */
@Composable
fun stations(s: UiState): List<Station> {
    val n = s.items.sumOf { it.copies }
    val quality = s.qualities.firstOrNull { it.id == s.quality }
    val problem = s.notices.any { it.tone == bench.parts.Tone.Bad && !it.ofFile } || s.easy.items.any { it.tone == bench.parts.Tone.Bad && !it.id.startsWith("file:") }
    val model = when { n == 0 -> numbers("" to "Nothing yet"); n == 1 -> numbers("1" to "part"); else -> numbers("$n" to "parts") }
    val settings = if (quality == null) numbers("" to "–") else numbers(bench.model.number(quality.layer, 2) to "mm", s.material.type to "")
    val preview = when { s.slicing != null -> numbers("${s.slicing}" to "%"); s.sliced != null -> numbers(*timeParts(s.sliced.minutes)); else -> numbers("" to "Not sliced") }
    val print = when { s.running != null -> numbers("${s.running.percent}" to "%"); else -> numbers(s.printer.name to "") }
    return listOf(
        Station(Step.Model, Step.Model.title, model, if (problem && s.step == Step.Model) Stand.Problem else if (n > 0) Stand.Done else Stand.Ahead),
        Station(Step.Settings, Step.Settings.title, settings, if (s.sliced != null || s.step > Step.Settings) Stand.Done else Stand.Ahead),
        Station(Step.Preview, Step.Preview.title, preview, if (s.slicing != null) Stand.Busy else if (s.sliced != null) Stand.Done else Stand.Ahead),
        Station(Step.Print, Step.Print.title, print, if (s.running != null) Stand.Busy else Stand.Ahead),
    )
}

// ---- strips at the top -------------------------------------------------------------------------------------------------

/** The millimeters along the front and the left edge, for a 3D view that does not write them on the ground itself. */
@Composable
fun PlateNumbers(spec: SceneSpec) {
    val m = androidx.compose.ui.text.rememberTextMeasurer(); val style = Bench.type.small; val c = Bench.colors
    androidx.compose.foundation.Canvas(Modifier.fillMaxSize()) {
        val cam = spec.camera
        fun put(v: Int, x: Float, y: Float) { val l = m.measure("$v", style); val p = cam.at(x, y, 0f); if (spec.free.contains(p) && spec.free.contains(p + androidx.compose.ui.geometry.Offset(l.size.width / 2f + 4.dp.toPx(), 0f)) && spec.free.contains(p - androidx.compose.ui.geometry.Offset(l.size.width / 2f + 4.dp.toPx(), 0f))) drawText(l, c.sceneNumber, androidx.compose.ui.geometry.Offset(p.x - l.size.width / 2, p.y - l.size.height / 2)) }
        val (w, h) = spec.plate; val (ox, oy) = spec.corner; val (cx, cy) = spec.count; val far = 10.dp.toPx() / cam.scale(bench.scene.P3(ox, oy, 0f)) + maxOf(w, h) * 0.02f
        // on a small picture of the plate only every second, fifth or tenth number: they never lie on each other
        val gap = 3.dp.toPx()
        fun every(n: Int, text: (Int) -> String, at: (Int) -> androidx.compose.ui.geometry.Offset) = listOf(1, 2, 5, 10).firstOrNull { k ->
            (k..n step k).all { i -> val (x, y) = at(i) - at(i - k); val l = m.measure(text(i), style).size; kotlin.math.abs(x) > l.width + gap || kotlin.math.abs(y) > l.height * 0.8f }
        } ?: 10
        val across = every((w / 50).toInt(), { "${it * 50 + cx.toInt()}" }) { cam.at(ox + it * 50f, oy - far, 0f) }; val deep = every((h / 50).toInt(), { "${it * 50 + cy.toInt()}" }) { cam.at(ox - far, oy + it * 50f, 0f) }
        for (i in 0..(w / 50).toInt() step across) put(i * 50 + cx.toInt(), ox + i * 50f, oy - far)
        for (i in deep..(h / 50).toInt() step deep) put(i * 50 + cy.toInt(), ox - far, oy + i * 50f)
    }
}

private val UiState.lessonInMm get() = page == Page.Design && lesson != null
private val MODES = Mode.entries.map { it to it.title }

@Composable
private fun TopStrip(s: UiState, a: Actions, lanes: Lanes, modifier: Modifier) {
    val c = Bench.colors
    Box(modifier.fillMaxWidth().heightIn(min = lanes.top).line(c.line, Side.Bottom)) {
        Row(Modifier.align(Alignment.CenterStart), verticalAlignment = Alignment.CenterVertically) {
            MainMenu(s, a, Modifier.width(lanes.left).height(lanes.top))
            Project(s, a, Modifier.widthIn(max = if (lanes.roomy) 320.dp else 200.dp))
            IconBtn(Icons.Undo, "Undo", a::undo, Modifier.lessonTarget("undo"), enabled = s.canUndo)
            IconBtn(Icons.Redo, "Redo", a::redo, enabled = s.canRedo)
        }
        ModeSwitch(MODES, s.mode, a::mode, Modifier.align(Alignment.Center).lessonTarget("mode"))
        Row(Modifier.align(Alignment.CenterEnd).width(lanes.right).padding(end = Gap.xs), verticalAlignment = Alignment.CenterVertically) {
            if (Has.Search !in s.has || s.mode == Mode.Easy && Has.Classic in s.has) Push()
            else if (s.mode == Mode.Pro && lanes.right >= 440.dp) SearchField("", { a.page(Page.Command, it) }, "Find", Modifier.weight(1f).padding(start = 10.dp, end = Gap.xs), null)
            else { Push(); IconBtn(Icons.Search, "Find anything", { a.page(Page.Command) }) }
            if (Has.Learn in s.has) IconBtn(Icons.Learn, "Learn", { a.page(Page.Learn) }, Modifier.lessonTarget("learn"))
            if (s.mode == Mode.Pro && Has.Calibration in s.has && lanes.roomy) IconBtn(Icons.Gauge, "Calibration", { a.page(Page.Calibration) })
            if (s.mode != Mode.Easy && Has.Plugins in s.has) IconBtn(Icons.Plugins, "Plugins", { a.page(Page.Plugins) })
            if (lanes.roomy || lanes.right >= 320.dp) bench.parts.UnitSwitch({ a.option("inches", it) }, Modifier.padding(horizontal = Gap.xs), onlyMm = s.lessonInMm)
            IconBtn(Icons.Look, "Look", { a.page(Page.Look) })
        }
    }
}

@Composable
private fun NarrowStrip(s: UiState, a: Actions) {
    val c = Bench.colors
    Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).line(c.line, Side.Bottom), verticalAlignment = Alignment.CenterVertically) {
        MainMenu(s, a, Modifier.width(52.dp).height(48.dp))
        Project(s, a, Modifier.weight(1f), tight = true)
        IconBtn(Icons.Undo, "Undo", a::undo, Modifier.lessonTarget("undo"), enabled = s.canUndo)
        ModeButton(s, a)
        More(s, a)
    }
}

@Composable
private fun LowStrip(s: UiState, a: Actions) {
    val c = Bench.colors
    Row(Modifier.fillMaxWidth().background(c.frame).heightIn(min = 48.dp).line(c.line, Side.Bottom).padding(start = Gap.xs), verticalAlignment = Alignment.CenterVertically) {
        ModeButton(s, a); Push()
        IconBtn(Icons.Undo, "Undo", a::undo, Modifier.lessonTarget("undo"), enabled = s.canUndo)
        if (Has.Search in s.has) IconBtn(Icons.Search, "Find anything", { a.page(Page.Command) })
        More(s, a)
    }
}

/** The mode on small screens: its name, and the other two behind it. */
@Composable
fun ModeButton(s: UiState, a: Actions) {
    var open by remember { mutableStateOf(false) }
    Box(Modifier.lessonTarget("mode")) {
        Btn(s.mode.title, { open = true }, kind = BtnKind.Quiet, end = Icons.Down)
        Menu(open, { open = false }, Mode.entries.map { m -> MenuItem(m.title, on = m == s.mode) { a.mode(m) } })
    }
}

@Composable
private fun More(s: UiState, a: Actions) {
    var open by remember { mutableStateOf(false) }
    Box {
        IconBtn(Icons.More, "More", { open = true })
        Menu(open, { open = false }, listOfNotNull(
            MenuItem("Redo", Icons.Redo, enabled = s.canRedo) { a.redo() }, MenuItem(if (s.lessonInMm) "This lesson is in mm" else if (Units.inches) "Sizes in mm" else "Sizes in inches", Icons.Ruler, enabled = !s.lessonInMm) { a.option("inches", !Units.inches) }, if (Has.Search in s.has) MenuItem("Find anything", Icons.Search) { a.page(Page.Command) } else null, MenuItem.LINE,
            if (Has.Learn in s.has) MenuItem("Learn", Icons.Learn) { a.page(Page.Learn) } else null, if (Has.Calibration in s.has && s.mode == Mode.Pro) MenuItem("Calibration", Icons.Gauge) { a.page(Page.Calibration) } else null, if (Has.Plugins in s.has) MenuItem("Plugins", Icons.Plugins) { a.page(Page.Plugins) } else null, if (Has.Spools in s.has) MenuItem("My spools", Icons.Spool) { a.page(Page.Spools) } else null, if (Has.Spools in s.has) MenuItem("Prints", Icons.History) { a.page(Page.Prints) } else null, deviceItem(s, a), stationItem(s, a), if (Has.Classic in s.has) MenuItem("More tools", Icons.Gear) { a.classic() } else null, MenuItem("Look", Icons.Look) { a.page(Page.Look) },
        ))
    }
}

/** The project's name; tapping it offers what one does with files. */
@Composable
fun Project(s: UiState, a: Actions, modifier: Modifier = Modifier, tight: Boolean = false) {
    var open by remember { mutableStateOf(false) }
    val c = Bench.colors
    Box(modifier) {
        Row(Modifier.press({ open = true }, label = "Project ${s.project}").heightIn(min = 48.dp).padding(horizontal = if (tight) 4.dp else 10.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f, fill = false)) {
                Txt(s.project, style = Bench.type.strong, lines = 1)
                Txt(if (s.saved) "Saved" else "Not saved", style = Bench.type.small, color = c.ink3, lines = 1)
            }
            if (!tight) { Spacer(Modifier.width(Gap.xs)); Ico(Icons.Down, size = 16.dp, color = c.ink3) }
        }
        Menu(open, { open = false }, fileMenu(s, a))
    }
}

const val STATION = "Print from the web page"

/** marked while it is on */
/** The printers themselves, before anything is sliced too. (Where there is a station there is the page Device.) */
private fun deviceItem(s: UiState, a: Actions) = if (Has.Station in s.has) MenuItem("Device", Icons.Printer) { a.classic("device") } else null
private fun stationItem(s: UiState, a: Actions) = if (Has.Station in s.has) MenuItem(STATION, Icons.Globe, if (s.station) "On" else null, on = s.station) { a.classic("station") } else null

fun fileMenu(s: UiState, a: Actions) = listOfNotNull(
    MenuItem("New", Icons.Newfile, "Ctrl N") { a.save("new") }, MenuItem("Open", Icons.Folder, "Ctrl O") { a.open() }, if (Has.Sites in s.has) MenuItem("Find a model online", Icons.Globe) { a.page(Page.Sites) } else null, if (Has.Sites in s.has) MenuItem("Examples and useful objects", Icons.Learn) { a.fix("examples-menu") } else null, if (Has.Design in s.has) MenuItem("Design a part", Icons.Sketch) { a.page(Page.Design) } else null, MenuItem("Settings from a print file", Icons.Gear) { a.settingsFile() }, MenuItem.LINE,
    MenuItem("Save", Icons.Save, "Ctrl S") { a.save() }, MenuItem("Save as", null) { a.save("as") }, MenuItem("Share", Icons.Share) { a.save("share") },
)

@Composable
fun MainMenu(s: UiState, a: Actions, modifier: Modifier = Modifier) {
    var open by remember { mutableStateOf(false) }
    val c = Bench.colors
    Box(modifier.press({ open = true }, label = "$APP_NAME menu", shape = androidx.compose.ui.graphics.RectangleShape), Alignment.Center) {
        AppMark(size = 26.dp, ink = c.ink, lit = c.main)
        Menu(open, { open = false }, fileMenu(s, a) + listOfNotNull(MenuItem.LINE, MenuItem("Printers", Icons.Printer) { a.go(Step.Print) }, if (Has.Learn in s.has) MenuItem("Learn", Icons.Learn) { a.page(Page.Learn) } else null, if (Has.Calibration in s.has && s.mode == Mode.Pro) MenuItem("Calibration", Icons.Gauge) { a.page(Page.Calibration) } else null, if (Has.Plugins in s.has) MenuItem("Plugins", Icons.Plugins) { a.page(Page.Plugins) } else null, if (Has.Spools in s.has) MenuItem("My spools", Icons.Spool) { a.page(Page.Spools) } else null, if (Has.Spools in s.has) MenuItem("Prints", Icons.History) { a.page(Page.Prints) } else null, deviceItem(s, a), stationItem(s, a), if (Has.Classic in s.has) MenuItem("More tools", Icons.Gear) { a.classic() } else null, MenuItem("Look", Icons.Look) { a.page(Page.Look) }, MenuItem("Wiki", Icons.Globe) { a.fix("wiki:") }, MenuItem("About $APP_NAME", Icons.Info) { a.page(Page.Command, "about") }))
    }
}

/** The strip of a page that is not the path: a way back, its name, what it offers. */
@Composable
fun PageStrip(title: String, onBack: () -> Unit, modifier: Modifier = Modifier, note: String? = null, end: @Composable androidx.compose.foundation.layout.RowScope.() -> Unit = {}) {
    val c = Bench.colors
    Row(modifier.fillMaxWidth().heightIn(min = 48.dp).background(c.frame).line(c.line, Side.Bottom).padding(end = Gap.xs), verticalAlignment = Alignment.CenterVertically) {
        IconBtn(Icons.Back, "Back", onBack, Modifier.padding(horizontal = 2.dp))
        Column(Modifier.weight(1f)) {
            bench.parts.Title(title)
            if (note != null) Txt(note, style = Bench.type.small, color = c.ink3, lines = 1)
        }
        end()
    }
}

/** A page of its own: strip at the top, content with a sensible width, nothing in the way. */
@Composable
fun PageFrame(title: String, onBack: () -> Unit, note: String? = null, end: @Composable androidx.compose.foundation.layout.RowScope.() -> Unit = {}, content: @Composable BoxScope.(Lanes) -> Unit) = Window { lanes, bars ->
    // what was being typed under this page is taken, and its cursor and keyboard go
    val focus = androidx.compose.ui.platform.LocalFocusManager.current
    androidx.compose.runtime.LaunchedEffect(Unit) { focus.clearFocus() }
    Column(Modifier.fillMaxSize().background(Bench.colors.panel)) {
        Box(Modifier.fillMaxWidth().background(Bench.colors.frame).padding(top = bars.top)) { PageStrip(title, onBack, Modifier.padding(start = bars.start, end = bars.end), note, end) }
        Box(Modifier.weight(1f).fillMaxWidth().padding(start = bars.start, end = bars.end, bottom = bars.bottom)) { content(lanes) }
    }
}

fun Modifier.at(x: Dp, y: Dp) = absoluteOffset(x, y)
fun least(a: Dp, b: Dp) = min(a, b)
