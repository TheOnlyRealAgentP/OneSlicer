package bench.screens

import bench.parts.overKeys
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import bench.icons.Ico
import bench.icons.Icons
import bench.model.Actions
import bench.model.Page
import bench.model.UiState
import bench.parts.Btn
import bench.parts.BtnKind
import bench.parts.FormField
import bench.parts.IconBtn
import bench.parts.LookPicture
import bench.parts.Marks
import bench.parts.Menu
import bench.parts.MenuItem
import bench.parts.PanelHead
import bench.parts.Scale
import bench.parts.Section
import bench.parts.Segments
import bench.parts.Swatch
import bench.parts.SwitchRow
import bench.parts.Txt
import bench.parts.press
import bench.parts.solid
import bench.platform.LocalPlatform
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Frame
import bench.theme.Gap
import bench.theme.Light
import bench.theme.Look
import bench.theme.Looks
import bench.theme.Side
import bench.theme.Theme
import bench.theme.hexOf
import bench.theme.isDark
import bench.theme.line
import kotlin.math.abs
import kotlin.math.roundToInt

// ---- the page "Look" ---------------------------------------------------------------------------------------------------

/** One touch on a card changes everything at once; dark stays dark and light stays light, in the cards as well. */
private fun Look.choose(id: String, night: Boolean): Look = if (!turns) copy(scheme = id) else if (night) copy(night = id) else copy(scheme = id, night = this.night.ifEmpty { scheme })

@Composable
private fun LookCard(id: String, name: String, text: String?, on: Boolean, dark: Boolean, onPick: () -> Unit, modifier: Modifier, menu: List<MenuItem> = emptyList()) {
    val c = Bench.colors; var open by remember { mutableStateOf(false) }
    Column(modifier.press(onPick, label = name, role = Role.RadioButton, selected = on, fill = if (on) c.mainSoft else c.field, edge = if (on) c.signal else c.line, edgeWidth = if (on) 2.dp else 1.dp, onLong = if (menu.isEmpty()) null else ({ open = true })).padding(2.dp)) {
        Box(Modifier.fillMaxWidth().aspectRatio(1.6f).clip(Corner.control)) { if (text != null) LookPicture(text, dark, Modifier.fillMaxSize()) }
        Row(Modifier.fillMaxWidth().heightIn(min = 42.dp).padding(start = 9.dp), verticalAlignment = Alignment.CenterVertically) {
            Txt(name, Modifier.weight(1f), Bench.type.strong, lines = 1)
            if (on) Ico(Icons.Check, Modifier.padding(horizontal = 6.dp), 18.dp, c.signal)
            if (menu.isNotEmpty()) Box { IconBtn(Icons.More, "$name: more", { open = true }, size = 40.dp); Menu(open, { open = false }, menu) }
        }
    }
}

/** the next free name for a look of one's own */
private fun Look.free(): String = "m" + ((mine.mapNotNull { Theme.of(it).id.removePrefix("m").toIntOrNull() }.maxOrNull() ?: 0) + 1)
/** a copy of a look to be changed, and which one it is */
private fun Look.copyOf(from: Theme, name: String): Pair<Look, String> { val id = free(); return copy(mine = mine + from.with("id" to id, "name" to name.take(32), "note" to "", "from" to from["from"].ifEmpty { from.id }).text) to id }

@Composable
private fun rememberTheme(look: Look, id: String, dark: Boolean): Theme {
    val own = hexOf(look.own)
    return remember(id, look.mine, own) { when (id) { Look.OWN, Look.DEVICE -> Theme.of(Looks.made("graphite", dark)!!.theme.text).let { Looks.presets[0].with("main" to own, "tint" to own, "name" to "My color") }; else -> Looks.presets.firstOrNull { it.id == id } ?: Theme.of(look.text(id)) } }
}

@Composable
fun LookPage(s: UiState, a: Actions) = PageFrame("Look", a::back) { lanes ->
    val look = s.look; val c = Bench.colors
    val cols = when { lanes.width < 560.dp -> 2; lanes.width < 900.dp -> 3; else -> 4 }
    var night by remember { mutableStateOf<Boolean?>(null) }
    val now = isDark(look); val dark = if (look.turns) night ?: now else now
    val chosen = look.id(dark); val theme = rememberTheme(look, chosen, dark)
    fun edit(from: Theme, name: String) { val (l, id) = look.copyOf(from, name); a.look(l.choose(id, dark)); a.page(Page.LookOwn) }
    fun pick(id: String) = a.look(look.choose(id, dark))

    @Composable fun grid(cards: List<@Composable (Modifier) -> Unit>) { for (row in cards.chunked(cols)) Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(Gap.m)) { for (x in row) x(Modifier.weight(1f)); repeat(cols - row.size) { Spacer(Modifier.weight(1f)) } } }
    @Composable fun cards(m: Modifier) = Column(m, Arrangement.spacedBy(Gap.m)) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(Gap.m), Alignment.CenterVertically) { Segments(listOf("Dark", "Light", if (cols == 2) "Device" else "As the device", if (cols == 2) "Clock" else "By the clock"), ORDER.indexOf(look.light), { a.look(look.copy(light = ORDER[it])); night = null }, Modifier.widthIn(max = 520.dp).weight(1f)) }
        if (look.turns) Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(Gap.m), Alignment.CenterVertically) {
            Segments(listOf("By day", "By night"), if (dark) 1 else 0, { night = it == 1 }, Modifier.widthIn(max = 260.dp).weight(1f))
            if (look.light == Light.Clock) for ((name, hour, set) in listOf<Triple<String, Int, (Int) -> Unit>>(Triple("Light from", look.dawn) { a.look(look.copy(dawn = it)) }, Triple("to", look.dusk) { a.look(look.copy(dusk = it)) })) Hours(name, hour, set)
        }
        grid(Looks.presets.map { t -> card { m -> LookCard(t.id, t.name, t.id, t.id == chosen, dark, { pick(t.id) }, m) } }
            + listOfNotNull(if (LocalPlatform.current.deviceColors(dark) != null) card { m -> LookCard(Look.DEVICE, "Match my device", null, chosen == Look.DEVICE, dark, { pick(Look.DEVICE) }, m) } else null))
        Section("My looks", Modifier.padding(top = Gap.s))
        grid(look.mine.map { text -> val t = Theme.of(text); card { m ->
            LookCard(t.id, t.name, text, t.id == chosen, dark, { pick(t.id) }, m, listOf(
                MenuItem("Change it", Icons.Pencil) { pick(t.id); a.page(Page.LookOwn) }, MenuItem("Copy", Icons.Copies) { edit(t, "${t.name} 2") }, MenuItem("Save as a file", Icons.Share) { a.lookFile("save", text) }, MenuItem.LINE,
                MenuItem("Delete", Icons.Trash, danger = true) { a.look(look.copy(mine = look.mine - text, scheme = if (look.scheme == t.id) "graphite" else look.scheme, night = if (look.night == t.id) "" else look.night)) }))
        } } + card { m -> MakeCard(theme.name, { edit(theme, "My look ${look.mine.size + 1}") }, { a.lookFile("open", "") }, m) })
    }
    @Composable fun switches(m: Modifier) = Column(m) {
        Section("Units", Modifier.padding(start = Gap.l, top = Gap.l, bottom = Gap.xs))
        Row(Modifier.fillMaxWidth().heightIn(min = 56.dp).padding(horizontal = Gap.l), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f).padding(end = Gap.m)) { Txt("Size of things", style = Bench.type.strong); Txt("Layer heights, nozzles and speeds stay in mm: printers and presets use them", style = Bench.type.note, color = c.ink2) }
            bench.parts.UnitSwitch({ a.option("inches", it) })
        }
        Section("Layout", Modifier.padding(start = Gap.l, top = Gap.l, bottom = Gap.xs))
        SwitchRow("Settings on the other side", look.leftHanded, { a.look(look.copy(leftHanded = it)) }, note = "Where the column with printer, filament and settings stands")
        SwitchRow("Narrow rows", look.dense, { a.look(look.copy(dense = it)) }, note = "For a mouse, more on one screen")
        SwitchRow("No motion", look.still, { a.look(look.copy(still = it)) }, note = "Always off when the system asks for that")
        if (bench.model.Has.Classic in s.has) SwitchRow("New look (preview)", true, { a.classic("off") }, note = "Off: the screens as they were before")
        Section("Reading", Modifier.padding(start = Gap.l, top = Gap.l, bottom = Gap.xs))
        Txt("The size of the text follows the setting of your device, up to twice as large.", Modifier.padding(horizontal = Gap.l), Bench.type.note, c.ink2)
        Txt("Every look is measured: text has a contrast of at least 4.5 to 1, in High contrast at least 7 to 1.", Modifier.padding(horizontal = Gap.l).padding(top = Gap.s), Bench.type.note, c.ink2)
    }
    if (lanes.frame == Frame.Wide) Row(Modifier.fillMaxSize()) {
        cards(Modifier.weight(1f).fillMaxHeight().background(c.ground).overKeys().verticalScroll(rememberScrollState()).padding(Gap.xl))
        switches(Modifier.width(lanes.right).fillMaxHeight().line(c.line, Side.Start).overKeys().verticalScroll(rememberScrollState()))
    } else Column(Modifier.fillMaxSize().overKeys().verticalScroll(rememberScrollState())) { cards(Modifier.padding(Gap.l)); switches(Modifier); Spacer(Modifier.height(Gap.xl)) }
}
private fun card(f: @Composable (Modifier) -> Unit) = f
private val ORDER = listOf(Light.Dark, Light.Light, Light.System, Light.Clock)

@Composable
private fun Hours(name: String, hour: Int, set: (Int) -> Unit) = Row(verticalAlignment = Alignment.CenterVertically) {
    Txt(name, Modifier.padding(end = 4.dp), Bench.type.note, Bench.colors.ink2, 1)
    IconBtn(Icons.Minus, "$name: earlier", { set((hour + 23) % 24) }, size = 36.dp); Txt("$hour:00", style = Bench.type.strong, lines = 1); IconBtn(Icons.Plus, "$name: later", { set((hour + 1) % 24) }, size = 36.dp)
}

/** the last place among one's own looks: a new one from the one that is on, or one out of a file */
@Composable
private fun MakeCard(from: String, onMake: () -> Unit, onOpen: () -> Unit, modifier: Modifier) {
    val c = Bench.colors
    Column(modifier.border(Bench.outline, c.line, Corner.control).padding(Gap.m), Arrangement.spacedBy(Gap.s)) {
        Txt("Make your own", style = Bench.type.strong); Txt("Begins as a copy of $from.", style = Bench.type.note, color = c.ink2)
        Btn("Begin", onMake, icon = Icons.Plus); Btn("Open a file", onOpen, kind = BtnKind.Quiet, icon = Icons.Folder)
    }
}

/** the first looks in a row, for the beginning */
@Composable
internal fun LookStrip(s: UiState, a: Actions, cols: Int) = Column(verticalArrangement = Arrangement.spacedBy(Gap.s)) {
    val few = listOf("graphite", "midnight", "blueprint", "walnut", "paper", "arctic", "sunset", "neon").take(if (cols == 2) 4 else 8)
    for (row in few.mapNotNull { id -> Looks.presets.firstOrNull { it.id == id } }.chunked(cols)) Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(Gap.s)) {
        for (t in row) { val on = t.id == s.look.scheme; LookCard(t.id, t.name, t.id, on, isDark(s.look), { a.look(s.look.choose(t.id, false)) }, Modifier.weight(1f)) }
    }
}

// ---- make your own -----------------------------------------------------------------------------------------------------

/**
 * The builder stands beside the program itself: every change is seen where it counts. [room]: the place it takes, at the side or from below.
 */
@Composable
fun LookBuilder(s: UiState, a: Actions, modifier: Modifier) {
    val c = Bench.colors; val look = s.look; val dark = isDark(look); val id = look.id(dark)
    val text = look.mine.firstOrNull { Theme.of(it).id == id }
    if (text == null) { Column(modifier.background(c.panel).solid()) { PanelHead("Make your own") { IconBtn(Icons.Close, "Close", a::back, color = c.ink2) } }; return }
    val t = Theme.of(text); val made = Looks.made(text, dark)
    // each step back is one thing that was changed, not every dot of a slider that was dragged
    val past = remember(id) { mutableStateListOf<String>() }; var last by remember(id) { mutableStateOf("") }
    fun put(new: Theme) { a.look(look.copy(mine = look.mine.map { if (it == text) new.text else it })) }
    fun set(key: String, value: String) { if (t[key] == value) return; if (last != key) { past += text; if (past.size > 100) past.removeAt(0); last = key }; put(t.with(key to value)) }
    Column(modifier.background(c.panel).solid()) {
        PanelHead(t.name, Modifier.line(c.line, Side.Bottom)) {
            IconBtn(Icons.Undo, "Back one step", { past.removeLastOrNull()?.let { last = ""; put(Theme.of(it)) } }, enabled = past.isNotEmpty())
            IconBtn(Icons.Close, "Close", a::back, color = c.ink2)
        }
        Column(Modifier.weight(1f, false).verticalScroll(rememberScrollState()).padding(bottom = Gap.l)) {
            Row(Modifier.fillMaxWidth().padding(start = Gap.l, end = Gap.l, top = Gap.m), Arrangement.spacedBy(Gap.s), Alignment.CenterVertically) {
                FormField(t.name, "Name", { set("name", it.take(32)) }, Modifier.weight(1f))
                Segments(listOf("Dark", "Light"), if (dark) 0 else 1, { put(t.with("light" to "${it == 1}")); a.look(look.copy(mine = look.mine.map { x -> if (x == text) t.with("light" to "${it == 1}").text else x }, light = if (look.turns) look.light else if (it == 1) Light.Light else Light.Dark)) }, Modifier.width(132.dp))
            }
            for (n in made?.notes.orEmpty()) Row(Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.s)) { Ico(Icons.Info, Modifier.padding(top = 1.dp), 16.dp, c.ink3); Spacer(Modifier.width(Gap.s)); Txt(n, style = Bench.type.note, color = c.ink2) }

            Part("Colors")
            ColorRow("Main color", "The button that matters most", t.color("main"), { set("main", hexOf(it)) })
            ColorRow("Marks", "What is chosen, and links", t.color("second"), { set("second", hexOf(it)) }, none = "As the main color", onNone = { set("second", "") }, start = t.color("main"))
            ColorRow("Ground", "The tint of all surfaces", t.color("tint"), { set("tint", hexOf(it)) })
            // the middle is what the preset has that this look began as
            val was = Looks.presets.firstOrNull { it.id == t["from"] } ?: Looks.presets[0]
            for ((key, name, ends) in listOf(Triple("warmth", "Warmth", "cool" to "warm"), Triple("level", "Brightness", if (dark) "black" to "raised" else "dim" to "white"), Triple("contrast", "Contrast", "soft" to "strong"))) {
                val b = was.number(key).coerceAtMost(1f); val at = bench.platform.lookkitLook("to ${t.number(key).coerceAtMost(1f)}", "$b").toFloatOrNull() ?: 0f
                Slide(name, at, -1f, 1f, 0.1f, 10, { if (it < -0.94f) ends.first else if (it > 0.94f) ends.second else if (abs(it) < 0.04f) "as the preset" else "" }, { set(key, bench.platform.lookkitLook("from $it", "$b")) })
            }

            Part("Shape and letters")
            Slide("Corners", t.number("corner"), 0f, 16f, 1f, 4, { "${it.roundToInt()}" }, { set("corner", short(it)) })
            Slide("Outlines", t.number("line"), 1f, 3f, 0.25f, 4, { short(it) }, { set("line", short(it)) })
            Slide("Icons", t.number("icons"), 0.7f, 1.5f, 0.1f, 4, { "${(it * 100).roundToInt()} %" }, { set("icons", short(it)) })
            Slide("Size of the text", t.number("text"), 0.9f, 1.3f, 0.05f, 2, { "${(it * 100).roundToInt()} %" }, { set("text", short(it)) })
            Pickers("Rows", listOf("0" to "Compact", "1" to "Normal", "2" to "Large"), t["rows"]) { set("rows", it) }
            Pickers("Letters", listOf("sans" to "Plain", "narrow" to "Narrow", "mono" to "Typewriter"), t["letters"]) { set("letters", it) }

            Part("3D view")
            ColorRow("Sky", "What the background turns into", t.color("sky"), { set("sky", hexOf(it)) }, none = "Plain background", onNone = { set("sky", "") }, start = t.color("tint"))
            Slide("Grid on the plate", t.number("grid"), 0f, 2f, 0.1f, 5, { if (it < 0.04f) "none" else if (it > 1.94f) "strong" else if (abs(it - 1f) < 0.04f) "usual" else "" }, { set("grid", short(it)) })
            ColorRow("Parts", "Until they have a filament with a color", t.color("part"), { set("part", hexOf(it)) }, none = "Gray", onNone = { set("part", "") }, start = Color(0xFFB9BFC6))

            Part("Lines in the preview")
            Column(Modifier.padding(horizontal = Gap.l), Arrangement.spacedBy(6.dp)) {
                for ((key, name, about) in LINES) { val on = t["lines"] == key; val p = Looks.made(t.with("lines" to key).text, dark)?.palette ?: c
                    Row(Modifier.fillMaxWidth().press({ set("lines", key) }, role = Role.RadioButton, selected = on, fill = if (on) c.mainSoft else c.field, edge = if (on) c.signal else c.line, edgeWidth = if (on) 1.5.dp else 1.dp).heightIn(min = 48.dp).padding(horizontal = 10.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) { Txt(name, style = Bench.type.strong, lines = 1); Txt(about, style = Bench.type.note, color = c.ink2) }
                        Spacer(Modifier.width(Gap.s)); for (x in listOf(p.pathOuter, p.pathInner, p.pathSolid, p.pathInfill, p.pathBridge, p.pathSupport)) Box(Modifier.size(11.dp, 22.dp).background(x))
                    }
                }
            }
            Row(Modifier.fillMaxWidth().padding(start = Gap.l, end = Gap.l, top = Gap.xl), Arrangement.spacedBy(Gap.s)) { Btn("Save as a file", { a.lookFile("save", text) }, icon = Icons.Share); Btn("All looks", { a.page(Page.Look) }, kind = BtnKind.Quiet) }
        }
    }
}
private val LINES = listOf(Triple("standard", "Standard", "Each kind of line has its own hue"), Triple("safe", "Safe for color blindness", "Apart also without red, green or blue"), Triple("vivid", "Vivid", "Louder, for bright rooms"), Triple("soft", "Soft", "Quieter, close to each other"))
private fun short(v: Float): String = ((v * 100).roundToInt() / 100f).let { if (it == it.roundToInt().toFloat()) "${it.roundToInt()}" else "$it" }

@Composable
private fun Part(name: String) = Section(name, Modifier.padding(start = Gap.l, top = Gap.xl, bottom = Gap.xs))

@Composable
private fun Slide(name: String, value: Float, from: Float, to: Float, step: Float, label: Int, say: (Float) -> String, onChange: (Float) -> Unit) = Column(Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.s)) {
    Txt(name, Modifier.padding(bottom = 4.dp), Bench.type.strong); Scale(value, Marks(from, to, step, label, say), onChange, name, height = 40.dp, say = say(value).ifEmpty { short(value) })
}

@Composable
private fun Pickers(name: String, options: List<Pair<String, String>>, now: String, onPick: (String) -> Unit) = Column(Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.m)) {
    Txt(name, Modifier.padding(bottom = 4.dp), Bench.type.strong); Segments(options.map { it.second }, options.indexOfFirst { it.first == now }, { onPick(options[it].first) }, Modifier.fillMaxWidth())
}

/** A color with its name; a touch opens the field to choose it. [none]: what it can be instead of a color of its own. */
@Composable
private fun ColorRow(name: String, about: String, color: Color?, onColor: (Color) -> Unit, none: String? = null, onNone: () -> Unit = {}, start: Color? = null) {
    val c = Bench.colors; var open by remember { mutableStateOf(false) }
    Column(Modifier.fillMaxWidth()) {
        Row(Modifier.fillMaxWidth().press({ open = !open }, label = name, state = if (open) "Open" else "Closed", shape = RectangleShape).heightIn(min = 52.dp).padding(horizontal = Gap.l), verticalAlignment = Alignment.CenterVertically) {
            if (color != null) Swatch(color, size = 28.dp) else Box(Modifier.size(28.dp).border(Bench.outline, c.edge, Corner.mark))
            Spacer(Modifier.width(Gap.m))
            Column(Modifier.weight(1f)) { Txt(name, style = Bench.type.strong, lines = 1); Txt(if (color == null && none != null) none else about, style = Bench.type.note, color = c.ink2, lines = 1) }
            if (color != null) Txt(hexOf(color), style = Bench.type.code, color = c.ink3, lines = 1)
            Ico(if (open) Icons.Up else Icons.Down, Modifier.padding(start = 6.dp), 16.dp, c.ink3)
        }
        if (open) Column(Modifier.padding(start = Gap.l, end = Gap.l, bottom = Gap.s), Arrangement.spacedBy(Gap.s)) {
            ColorField(color ?: start ?: c.main, onColor, name)
            if (none != null && color != null) Btn(none, onNone, kind = BtnKind.Quiet)
        }
    }
}

/** Hue on a strip, strength and lightness in the field above it. */
@Composable
private fun ColorField(color: Color, onColor: (Color) -> Unit, name: String) {
    val (h0, s0, v0) = hsv(color)
    // gray has no hue, and black no strength: what the finger said last is kept
    var hue by remember { mutableStateOf(h0) }; var sat by remember { mutableStateOf(s0) }; var bright by remember { mutableStateOf(v0) }
    if (hexOf(Color.hsv(hue, sat, bright)) != hexOf(color)) { if (s0 > 0.01f && v0 > 0.01f) hue = h0; if (v0 > 0.01f) sat = s0; bright = v0 }
    val c = Bench.colors; val say by rememberUpdatedState(onColor)
    fun set() = say(Color.hsv(hue.coerceIn(0f, 359.9f), sat, bright))
    fun Modifier.drag(at: (x: Float, y: Float) -> Unit) = pointerInput(Unit) { awaitEachGesture { val d = awaitFirstDown(); d.consume(); at((d.position.x / size.width).coerceIn(0f, 1f), (d.position.y / size.height).coerceIn(0f, 1f)); while (true) { val e = awaitPointerEvent().changes.firstOrNull { it.id == d.id } ?: break; if (!e.pressed) break; if (e.positionChange() != Offset.Zero) { e.consume(); at((e.position.x / size.width).coerceIn(0f, 1f), (e.position.y / size.height).coerceIn(0f, 1f)) } } } }
    val ring: androidx.compose.ui.graphics.drawscope.DrawScope.(Offset) -> Unit = { p -> drawCircle(Color.Black, 9.dp.toPx(), p, style = Stroke(1.5.dp.toPx())); drawCircle(Color.White, 7.5.dp.toPx(), p, style = Stroke(2.dp.toPx())) }
    Canvas(Modifier.fillMaxWidth().height(116.dp).clip(Corner.control).border(Bench.outline, c.edge, Corner.control).semantics { contentDescription = "$name: strength and lightness"; stateDescription = hexOf(color) }.drag { x, y -> sat = x; bright = 1 - y; set() }) {
        drawRect(Brush.horizontalGradient(listOf(Color.White, Color.hsv(hue.coerceIn(0f, 359.9f), 1f, 1f)))); drawRect(Brush.verticalGradient(listOf(Color.Transparent, Color.Black)))
        ring(Offset((sat * size.width).coerceIn(10.dp.toPx(), size.width - 10.dp.toPx()), ((1 - bright) * size.height).coerceIn(10.dp.toPx(), size.height - 10.dp.toPx())))
    }
    Canvas(Modifier.fillMaxWidth().height(36.dp).clip(Corner.control).border(Bench.outline, c.edge, Corner.control).semantics { contentDescription = "$name: hue"; stateDescription = "${hue.roundToInt()}"; progressBarRangeInfo = ProgressBarRangeInfo(hue, 0f..360f); setProgress { hue = it; set(); true } }.drag { x, _ -> hue = x * 359.9f; if (sat < 0.05f) sat = 0.6f; if (bright < 0.05f) bright = 0.6f; set() }) {
        drawRect(Brush.horizontalGradient(List(7) { Color.hsv((it * 60f).coerceAtMost(359.9f), 1f, 1f) })); ring(Offset((hue / 360f * size.width).coerceIn(10.dp.toPx(), size.width - 10.dp.toPx()), size.height / 2))
    }
}

private fun hsv(c: Color): Triple<Float, Float, Float> {
    val mx = maxOf(c.red, c.green, c.blue); val d = mx - minOf(c.red, c.green, c.blue)
    val h = if (d < 1e-4f) 0f else when (mx) { c.red -> (c.green - c.blue) / d % 6; c.green -> (c.blue - c.red) / d + 2; else -> (c.red - c.green) / d + 4 } * 60
    return Triple((h + 360) % 360, if (mx < 1e-4f) 0f else d / mx, mx)
}
