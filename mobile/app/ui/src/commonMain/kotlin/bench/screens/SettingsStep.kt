package bench.screens

import bench.parts.overKeys
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import androidx.compose.ui.focus.focusRequester
import bench.icons.Ico
import bench.icons.Icons
import bench.model.Actions
import bench.model.Has
import bench.model.Ask
import bench.model.Load
import bench.model.Mode
import bench.model.Printer
import bench.model.RawKind
import bench.model.RawSetting
import bench.model.Setting
import bench.model.SettingGroup
import bench.model.Tab
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.LaunchedEffect
import bench.model.UiState
import bench.model.number
import bench.parts.Btn
import bench.parts.BtnKind
import bench.parts.ChoiceCell
import bench.parts.Draw
import bench.parts.Drawing
import bench.parts.Hair
import bench.parts.IconBtn
import bench.parts.Link
import bench.parts.Marks
import bench.parts.Menu
import bench.parts.MenuItem
import bench.parts.NumberField
import bench.parts.OpenRow
import bench.parts.PanelHead
import bench.parts.Pick
import bench.parts.Push
import bench.parts.Scale
import bench.parts.SearchField
import bench.parts.Section
import bench.parts.Segments
import bench.parts.SpoolDisc
import bench.parts.Swatch
import bench.parts.Switch
import bench.parts.SwitchRow
import bench.parts.Tag
import bench.parts.Txt
import bench.parts.lessonTarget
import bench.parts.mark
import bench.parts.numbers
import bench.parts.press
import bench.scene.SceneSpec
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Frame
import bench.theme.Gap
import bench.theme.LocalLanes
import bench.theme.Side
import bench.theme.line

@Composable
fun SettingsStep(s: UiState, a: Actions) = Stage(
    s, a, emptyList(), { free, lanes -> SceneSpec(if (lanes.sheet) partEye(s) else plateEye(s), free, sceneParts(s), s.printer.size.x to s.printer.size.y, corner = s.corner, count = s.count) }, { MainFor(s, a, it) }, sheetPart = if (s.mode == Mode.Easy) 0.60f else 0.66f,
    panel = { if (s.colors != null) ColorsPanel(s, a) else when (s.mode) { Mode.Easy -> EasySettings(s, a); Mode.Intermediate -> MiddleSettings(s, a); Mode.Pro -> if (s.raw.isEmpty()) MiddleSettings(s, a) else ProSettings(s, a) } },
)

/** A printer as a line drawing by the way it is built: no brand's picture, the same hand as everything else. */
@Composable
fun PrinterDrawing(p: Printer, modifier: Modifier = Modifier, color: Color = Bench.colors.ink) = Box(modifier.background(Bench.colors.field, Corner.control).border(Bench.outline, Bench.colors.line, Corner.control), Alignment.Center) { Ico(if (p.build == Load.Closed) Icons.Printer else Icons.Printeropen, size = 26.dp, color = color) }

// ---- Easy --------------------------------------------------------------------------------------------------------------

@Composable
fun ColumnScope.EasySettings(s: UiState, a: Actions, bare: Boolean = false) {
    val c = Bench.colors
    // what the strength and the extras set is told there, and what Easy has a switch for is seen there
    val other = s.changes.filter { x -> x.key !in setOf("enable_support", "support_type", "brim_type", "seam_position") && s.profile.lines.none { it.key == x.key && it.state != bench.model.ProfileLine.State.Off } }
    val back = s.easy.back
    @Composable fun backButton() { if (back != null) Btn("Back: $back", { a.easy("back") }, kind = BtnKind.Quiet, icon = Icons.Undo, modifier = Modifier.lessonTarget("easy-back")) }
    if (bare && (other.isNotEmpty() || back != null)) Row(Modifier.fillMaxWidth().line(c.line, Side.Bottom).padding(start = Gap.l, end = Gap.xs), verticalAlignment = Alignment.CenterVertically) {
        if (other.isNotEmpty()) { Txt("${other.size} ${if (other.size == 1) "value" else "values"} changed", Modifier.weight(1f), Bench.type.note, c.ink2, 1); Btn("Show", { a.ask(Ask.Customized(other)) }, kind = BtnKind.Quiet) } else Spacer(Modifier.weight(1f))
        backButton()
    }
    if (!bare) PanelHead("Settings", Modifier.line(c.line, Side.Bottom)) {
        backButton()
        // both words do not fit beside "Settings" on a phone
        if (other.isNotEmpty() && back != null) IconBtn(Icons.Pencil, "Customized: ${other.size} values were changed in another mode", { a.ask(Ask.Customized(other)) })
        else if (other.isNotEmpty()) Btn("Customized", { a.ask(Ask.Customized(other)) }, kind = BtnKind.Quiet, icon = Icons.Pencil, modifier = Modifier.semantics { contentDescription = "Customized: ${other.size} values were changed in another mode" })
    }
    Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
        if (!bare) Notices(s, a)
        if (!bare) OpenRow(s.printer.name, { a.ask(Ask.PickPrinter(s.printer.id)) }, Modifier.lessonTarget("printer"), "${number(s.printer.nozzle, 1)} mm nozzle", { PrinterDrawing(s.printer, Modifier.size(44.dp)) }, min = 64.dp, divider = true, arrow = Icons.Right)
        if (!bare) OpenRow(listOf(s.material.type, s.material.colorName).filter { it.isNotBlank() }.joinToString(", "), { a.ask(Ask.PickMaterial(s.material.id)) }, Modifier.lessonTarget("material"), listOf(s.material.maker, "${s.material.nozzle} °C").filter { it.isNotBlank() }.joinToString(" · "), { Swatch(s.material.color, size = 44.dp) }, min = 64.dp, divider = true)
        if (!bare) Hung(s, a)
        if (!bare) OldColor(s, a)
        if (!bare) s.unit?.let { UnitPart(it, { x -> a.classic("unit-$x") }) }
        UseRow(s, a)
        ReadyBox(s, a)
        Choices("Quality", "Layer height", "quality", s.qualities.map { Choice(it.id, it.name, number(it.layer, 2), "mm") { m -> Drawing(Draw.Dome, it.layer, m, frame = false) } }, s.quality, a::quality, s.changes.any { it.key == "layer_height" })
        Strengths(s, a); Changing(s, a)
        // how the first layer holds on: the maker's "where needed", or by hand
        val hold = remember(s.groups) { s.groups.flatMap { it.settings }.firstOrNull { it.key == "brim_type" } }
        MoreForPart(s, a) { when (it) {
            "extras" -> Extras(s, a)
            "supports" -> { SwitchRow("Supports where needed", s.supportsAuto, a::supports, Modifier.lessonTarget("supports"), s.easy.supportsNote.ifEmpty { s.supportsNote }); Ways(s, a) }
            "hold" -> if (hold != null && hold.options.size >= 3)
                Choices("Hold on the plate", s.easy.holdNote.ifEmpty { "Edge around the first layer" }, "hold", listOf(1 to "Auto", 0 to "Off", 2 to "Always").map { (i, n) -> Choice("$i", n, "", "") { m -> Drawing(Draw.Brim, i.toFloat(), m, choice = i, frame = false) } }, "${hold.value.toInt()}", { a.set(hold.key, it.toFloat()) }, false)
        } }
        Spacer(Modifier.height(Gap.s))
    }
}

private class Choice(val id: String, val name: String, val number: String, val unit: String, val drawing: @Composable (Modifier) -> Unit)

@Composable
private fun Choices(name: String, note: String, target: String, list: List<Choice>, now: String, onPick: (String) -> Unit, custom: Boolean) {
    val c = Bench.colors
    Row(Modifier.fillMaxWidth().padding(start = Gap.l, end = Gap.l, top = Gap.l, bottom = Gap.s), verticalAlignment = Alignment.CenterVertically) {
        Txt(name, style = Bench.type.strong); Spacer(Modifier.width(Gap.s)); Txt(note, Modifier.weight(1f), Bench.type.note, c.ink3, 1); if (custom) Tag("customized", signal = true)
    }
    Row(Modifier.fillMaxWidth().padding(horizontal = Gap.l).lessonTarget(target).selectableGroup(), Arrangement.spacedBy(Gap.s)) {
        for (x in list) ChoiceCell(if (x.number.isEmpty()) "" else x.name, if (x.number.isEmpty()) androidx.compose.ui.text.AnnotatedString(x.name) else numbers(x.number to x.unit), x.id == now, { onPick(x.id) }, Modifier.weight(1f), x.drawing)
    }
}

// ---- Intermediate ------------------------------------------------------------------------------------------------------

/** What the print is based on: printer, material, the maker's preset. Everything below starts from there. */
@Composable
private fun Basis(s: UiState, a: Actions) {
    val c = Bench.colors
    Row(Modifier.fillMaxWidth().padding(horizontal = Gap.m, vertical = 6.dp), Arrangement.spacedBy(6.dp)) {
        Pick(s.printer.name, { a.ask(Ask.PickPrinter(s.printer.id)) }, Modifier.weight(1f).lessonTarget("printer"), "Printer")
        Pick(s.material.type, { a.ask(Ask.PickMaterial(s.material.id)) }, Modifier.weight(1f).lessonTarget("material"), "Material", lead = { Swatch(s.material.color, size = 16.dp) })
        var open by remember { mutableStateOf(false) }
        val q = s.qualities.firstOrNull { it.id == s.quality }
        Box(Modifier.weight(1.1f)) {
            Pick(q?.let { "${number(it.layer, 2)} mm" } ?: "–", { open = true }, Modifier.fillMaxWidth(), "Preset")
            Menu(open, { open = false }, s.qualities.map { MenuItem("${number(it.layer, 2)} mm, ${it.name}", on = it.id == s.quality) { a.quality(it.id) } })
        }
    }
    Hung(s, a); OldColor(s, a)
    s.unit?.let { UnitPart(it, { x -> a.classic("unit-$x") }) }
    Box(Modifier.fillMaxWidth().line(c.line, Side.Bottom))
}

/** "Old color: into a tower": whoever looks for "no purge tower" finds it below the filaments. On a tablet it is there already (prepare/Sidebar.kt). */
@Composable
private fun OldColor(s: UiState, a: Actions) { val (where, waste) = s.oldColor ?: return; OpenRow("Old color", { a.fix("colors-place") }, Modifier.lessonTarget("old-color"), listOf(where, waste).filter { it.isNotEmpty() }.joinToString(" · "), { Ico(Icons.Tower, Modifier.size(20.dp), color = Bench.colors.ink2) }, min = 56.dp) }

/** The spools of "My spools" that hang in the filament slots: what is left of each, and the way to choose another one. */
@OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
@Composable
private fun Hung(s: UiState, a: Actions) {
    if (bench.model.Has.Spools !in s.has || s.hung.isEmpty()) return
    val c = Bench.colors; val many = s.hung.size > 1
    androidx.compose.foundation.layout.FlowRow(Modifier.fillMaxWidth().padding(start = Gap.l - 6.dp, end = Gap.l, bottom = 6.dp), horizontalArrangement = Arrangement.spacedBy(Gap.s)) {
        for (x in s.hung) Row(Modifier.press({ a.shelf("choose", "${x.slot}") }, label = if (x.spool == null) "No spool is chosen for filament ${x.slot}" else "Filament ${x.slot}: ${x.text}").heightIn(min = 40.dp).padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
            if (many) Txt("${x.slot}", Modifier.padding(end = 6.dp), Bench.type.note, c.ink3, 1)
            if (x.spool == null) { Ico(Icons.Spool, size = 18.dp, color = c.ink3); Txt(if (many) "–" else "Choose the loaded spool", Modifier.padding(start = 7.dp), Bench.type.note, c.ink2, 1) }
            else { SpoolDisc(x.color, 1f, 18.dp); Txt(x.text, Modifier.padding(start = 7.dp), Bench.type.note, c.ink2, 1) }
            Ico(Icons.Right, Modifier.padding(start = 3.dp), size = 14.dp, color = c.ink3)
        }
    }
}

@Composable
fun ColumnScope.MiddleSettings(s: UiState, a: Actions, bare: Boolean = false) {
    val c = Bench.colors
    val lanes = LocalLanes.current
    val g = s.groups.firstOrNull { it.id == s.group } ?: s.groups.firstOrNull() ?: return   // still loading
    if (bare) Row(Modifier.fillMaxWidth().line(c.line, Side.Bottom).padding(start = Gap.m, end = Gap.xs), verticalAlignment = Alignment.CenterVertically) {
        var open by remember { mutableStateOf(false) }
        Box(Modifier.weight(1f)) {
            Pick(s.presets.firstOrNull { it.first == s.quality }?.second ?: s.qualities.firstOrNull { it.id == s.quality }?.let { "${number(it.layer, 2)} mm, ${it.name}" } ?: "–", { open = true }, Modifier.fillMaxWidth(), "Quality preset", changed = s.changes.isNotEmpty())
            Menu(open, { open = false }, if (s.presets.isNotEmpty()) s.presets.map { (id, n) -> MenuItem(n, on = id == s.quality) { a.choosePreset(id) } } else s.qualities.map { MenuItem("${number(it.layer, 2)} mm, ${it.name}", on = it.id == s.quality) { a.quality(it.id) } })
        }
        ChangedButton(s, a)
    }
    if (!bare && (!lanes.sheet || s.sheetLarge)) PanelHead("Settings", Modifier.line(c.line, Side.Bottom)) { ChangedButton(s, a) }
    if (!bare) Basis(s, a)
    ProfileBar(s, a); if (s.profile.open) return   // open it has the place to itself: its lines are what is changed
    if (bare) AllGroups(s, a, Modifier.weight(1f))
    else if (lanes.frame == Frame.Wide && lanes.height > 560.dp) Row(Modifier.weight(1f)) {
        GroupColumn(s, a, g, Modifier.fillMaxHeight())
        GroupSettings(s, a, g, Modifier.weight(1f))
    } else {
        Row(Modifier.fillMaxWidth().background(c.frame).line(c.line, Side.Bottom).horizontalScroll(rememberScrollState())) { for (x in s.groups) GroupTile(x, x.id == g.id, { a.group(x.id) }, Modifier.width(74.dp), Side.Bottom) }
        GroupSettings(s, a, g, Modifier.weight(1f))
    }
}

/** All groups one below the other; the tiles beside them say where one is and lead there. */
@Composable
private fun AllGroups(s: UiState, a: Actions, modifier: Modifier) = Row(modifier) {
    val at = rememberLazyListState()
    val scope = androidx.compose.runtime.rememberCoroutineScope()
    val starts = remember(s.groups.map { it.settings.size }) { var n = 0; s.groups.map { g -> n.also { n += g.settings.size + 1 } } }
    var led by remember { mutableStateOf<Int?>(null) }
    val here by remember(starts) { androidx.compose.runtime.derivedStateOf { val seen = starts.indexOfLast { it <= at.firstVisibleItemIndex }.coerceAtLeast(0); val l = led; if (l != null && (l == seen || !at.canScrollForward)) l else seen } }
    val c = Bench.colors
    Column(Modifier.width(74.dp).fillMaxHeight().background(c.frame).line(c.line, Side.End).verticalScroll(rememberScrollState())) {
        s.groups.forEachIndexed { i, g -> GroupTile(g, i == here, { led = i; scope.launch { at.animateScrollToItem(starts[i]) } }, Modifier.fillMaxWidth(), Side.Start) }
    }
    LazyColumn(Modifier.weight(1f).overKeys().fillMaxHeight(), at) {
        for (g in s.groups) {
            item(key = "group ${g.id}") { Column { Section(g.name, Modifier.fillMaxWidth().line(c.line, Side.Bottom).padding(start = Gap.m, top = Gap.l, bottom = 6.dp)) ; if (g.id == "supports") Ways(s, a, true) } }
            items(g.settings, key = { "${g.id} ${it.key}" }) { x -> SettingRow(x, s.open == x.key, a, Has.Learn in s.has) }
        }
        item { Spacer(Modifier.height(Gap.xl)) }
    }
}

@Composable
private fun ChangedButton(s: UiState, a: Actions) {
    val n = s.groups.sumOf { g -> g.settings.count { it.changed } }
    if (n > 0) Btn("$n changed", { a.ask(Ask.Customized(s.changes)) }, kind = BtnKind.Quiet)
    if (Has.Search !in s.has) { if (Has.Classic in s.has) Btn("All settings", { a.classic("settings") }, kind = BtnKind.Quiet); return }
    IconBtn(Icons.Search, "Find a setting", { a.page(bench.model.Page.Command) })
}

@Composable
private fun GroupColumn(s: UiState, a: Actions, now: SettingGroup, modifier: Modifier) {
    val c = Bench.colors
    Column(modifier.width(74.dp).background(c.frame).line(c.line, Side.End).verticalScroll(rememberScrollState())) { for (x in s.groups) GroupTile(x, x.id == now.id, { a.group(x.id) }, Modifier.fillMaxWidth(), Side.Start) }
}

@Composable
private fun GroupTile(g: SettingGroup, on: Boolean, onClick: () -> Unit, modifier: Modifier, side: Side) {
    val c = Bench.colors
    val n = g.settings.count { it.changed }
    Box(modifier.press(onClick, role = Role.Tab, selected = on, state = if (n > 0) "$n changed" else null, fill = if (on) c.panel else Color.Transparent, shape = RectangleShape).mark(on, c.signal, side, 3.dp).heightIn(min = 60.dp)) {
        Column(Modifier.align(Alignment.Center).padding(horizontal = 3.dp, vertical = 6.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            Ico(g.icon, color = if (on) c.ink else c.ink2); Spacer(Modifier.height(4.dp)); Txt(g.name, style = Bench.type.small, color = if (on) c.ink else c.ink2, lines = 1, align = TextAlign.Center)
        }
        if (n > 0) Box(Modifier.align(Alignment.TopEnd).padding(7.dp).size(7.dp).background(c.signal))
    }
}

@Composable
private fun GroupSettings(s: UiState, a: Actions, g: SettingGroup, modifier: Modifier) = Column(modifier.overKeys().verticalScroll(rememberScrollState())) {
    if (g.id == "supports") { Ways(s, a, true); if (s.profile.ways.isNotEmpty()) Hair() }
    for (x in g.settings) SettingRow(x, s.open == x.key, a, Has.Learn in s.has)
    Spacer(Modifier.height(Gap.xl))
}

/**
 * One setting in plain words with its small drawing. The one that is open shows the drawing large, to scale and with its
 * measure, says what it does, and gets a scale to drag.
 */
@Composable
fun SettingRow(x: Setting, open: Boolean, a: Actions, learn: Boolean = false) {
    val c = Bench.colors
    val number = x.kind == Setting.Kind.Number
    val shown = if (number) "${x.text()} ${x.unit}".trim() else x.text()
    // the engine has more patterns of infill than there are options here: `second` says which one it is
    val pattern = x.draw == Draw.InfillPattern; val choice = if (number || pattern) x.second.toInt() else x.value.toInt(); val second = if (pattern) 15f else x.second
    Column(Modifier.fillMaxWidth().then(if (open) Modifier.background(c.raised) else Modifier).line(c.line, Side.Bottom).mark(x.changed, c.signal, Side.Start, 3.dp).lessonTarget("setting:${x.key}")) {
        Row(
            Modifier.fillMaxWidth().press({ if (x.kind == Setting.Kind.Switch) a.set(x.key, 1 - x.value) else a.openSetting(if (open) null else x.key) }, enabled = x.enabled, role = if (x.kind == Setting.Kind.Switch) Role.Switch else Role.Button, state = if (open) "Open" else null, shape = RectangleShape)
                .heightIn(min = 60.dp).padding(start = Gap.m, end = Gap.m),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Drawing(x.draw, x.value, Modifier.size(46.dp), choice = choice, second = second)
            Spacer(Modifier.width(Gap.m))
            Column(Modifier.weight(1f)) {
                Txt(x.name, style = Bench.type.strong, color = if (x.enabled) c.ink else c.inkOff, lines = 2)
                if (x.by.isNotEmpty()) Txt("Set by ${x.by}", style = Bench.type.note, color = c.ink3, lines = 1)
                if (x.unit == "°C") bench.model.Units.fahrenheit(x.value)?.let { Txt(it, style = Bench.type.note, color = c.ink3, lines = 1) }
            }
            Spacer(Modifier.width(Gap.s))
            when (x.kind) {
                Setting.Kind.Switch -> Switch(x.value > 0, enabled = x.enabled)
                Setting.Kind.Number -> if (open) NumberField(x.text(), x.unit, x.name, { t -> t.toFloatOrNull()?.takeIf { it in x.from..x.to }?.let { a.set(x.key, it); true } ?: false }, step = { up -> a.set(x.key, (x.value + if (up) x.step else -x.step).coerceIn(x.from, x.to)) }, width = 112.dp)
                else Row(verticalAlignment = Alignment.CenterVertically) { Txt(numbers(x.text() to x.unit), style = Bench.type.value, color = if (!x.enabled) c.inkOff else if (x.changed) c.signalInk else c.ink, lines = 1); Spacer(Modifier.width(6.dp)); Ico(Icons.Down, size = 16.dp, color = c.ink3) }
                Setting.Kind.Choice -> Row(verticalAlignment = Alignment.CenterVertically) { Txt(x.text(), style = Bench.type.strong, color = if (x.changed) c.signalInk else c.ink, lines = 1); Spacer(Modifier.width(6.dp)); Ico(if (open) Icons.Up else Icons.Down, size = 16.dp, color = c.ink3) }
            }
        }
        if (open) Column(Modifier.padding(horizontal = Gap.m).padding(bottom = Gap.m)) {
            Drawing(x.draw, x.value, Modifier.fillMaxWidth().height(132.dp), big = true, choice = choice, text = shown, second = second)
            Txt(x.note, Modifier.padding(top = Gap.s, bottom = Gap.m), Bench.type.note, c.ink2)
            when (x.kind) {
                Setting.Kind.Number -> Scale(x.value, Marks(x.from, x.to, x.step, x.label) { v -> number(v, if (x.step * x.label >= 1f && x.from % 1f == 0f) 0 else x.decimals) }, { a.set(x.key, it) }, x.name, suggested = x.preset, say = shown)
                Setting.Kind.Choice -> if (x.options.size <= 3 && x.options.all { it.length <= 13 }) Segments(x.options, x.value.toInt(), { a.set(x.key, it.toFloat()) }, Modifier.fillMaxWidth())
                else Column(Modifier.border(Bench.outline, c.line, Corner.control)) {
                    x.options.forEachIndexed { i, o ->
                        val on = i == x.value.toInt()
                        Row(Modifier.fillMaxWidth().press({ a.set(x.key, i.toFloat()) }, role = Role.RadioButton, selected = on, fill = if (on) c.mainSoft else Color.Transparent, shape = RectangleShape).mark(on, c.signal, Side.Start, 3.dp).heightIn(min = 48.dp).padding(horizontal = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                            Drawing(x.draw, x.value, Modifier.size(34.dp), choice = if (pattern && on) choice else i, second = if (pattern) 15f else 0f); Spacer(Modifier.width(Gap.m)); Txt(o, Modifier.weight(1f), Bench.type.strong); if (on) Ico(Icons.Check, size = 18.dp, color = c.signal)
                        }
                    }
                }
                else -> {}
            }
            Row(Modifier.fillMaxWidth().padding(top = Gap.xs), verticalAlignment = Alignment.CenterVertically) {
                if (learn) Link("Show me", { a.lesson("setting", 0) }, icon = Icons.Learn)
                Link("More in the wiki", { a.fix("wiki:settings#${x.key}") }, icon = Icons.Globe)
                Push()
                if (x.changed) Btn("Back to ${x.text(x.preset)}${if (x.unit.isEmpty()) "" else " " + x.unit}", { a.reset(x.key) }, kind = BtnKind.Quiet, icon = Icons.Reset)
            }
        }
    }
}

// ---- Pro ---------------------------------------------------------------------------------------------------------------

/** Every setting of the engine: a table with names and numbers in columns, a search over all of them, and what differs. */
@Composable
fun ColumnScope.ProSettings(s: UiState, a: Actions) {
    val c = Bench.colors
    val lanes = LocalLanes.current
    val q = s.search.trim()
    val own = s.scopes.firstOrNull { it.id == s.scope }
    val every = if (own != null) s.raw.filter { it.tab == Tab.Print } else s.raw
    val all = remember(every) { every.filter { it.hidden == null } }
    val changed = all.filter { it.old != null }
    Row(Modifier.fillMaxWidth().padding(start = Gap.m, end = Gap.m, top = 2.dp), verticalAlignment = Alignment.CenterVertically) { Segments(Tab.entries.map { it.title }, if (own != null) 0 else s.rawTab.ordinal, { if (own != null) a.scope(null); a.rawTab(Tab.entries[it]) }, Modifier.weight(1f)) }
    PresetRow(s, a, own, changed.any { it.tab == s.rawTab })
    Row(Modifier.fillMaxWidth().line(c.line, Side.Bottom).padding(start = Gap.m, end = Gap.m), Arrangement.spacedBy(Gap.s), Alignment.CenterVertically) {
        SearchField(s.search, a::search, "Search ${all.size} settings", Modifier.weight(1f), onClear = { a.search("") })
        Btn("${changed.size} ${if (own != null) "own" else "changed"}", { a.onlyChanged(!s.onlyChanged) }, on = s.onlyChanged)
    }
    val tab = if (own != null) Tab.Print else s.rawTab
    val hits = remember(q, s.hits, s.onlyChanged, all) {
        when {
            q.isNotEmpty() && s.hits != null -> { val at = every.associateBy { it.id }; s.hits.mapNotNull { at[it] } }
            q.isNotEmpty() -> all.filter { it.name.contains(q, true) || it.key.contains(q, true) }
            s.onlyChanged -> changed
            else -> null
        }
    }
    val pages = remember(all, tab) { all.filter { it.tab == tab }.map { it.page }.distinct() }
    val page = pages.firstOrNull { it == s.rawPage } ?: pages.firstOrNull()
    if (hits == null) Row(Modifier.fillMaxWidth().background(c.frame).line(c.line, Side.Bottom).horizontalScroll(rememberScrollState())) {
        for (p in pages) { val on = p == page; Box(Modifier.press({ a.rawPage(p) }, role = Role.Tab, selected = on, fill = if (on) c.panel else Color.Transparent, shape = RectangleShape).mark(on, c.signal).heightIn(min = 44.dp).padding(horizontal = Gap.m), Alignment.Center) { Txt(p, style = Bench.type.strong, color = if (on) c.ink else c.ink2, lines = 1) } }
    }
    val rows = hits ?: remember(all, tab, page) { all.filter { it.tab == tab && it.page == page } }
    // while searching the order is that of the best match, so a place may come up twice
    val blocks = remember(rows, hits == null) { val out = mutableListOf<Pair<String, MutableList<RawSetting>>>(); for (r in rows) { val g = if (hits != null) "${r.tab.title}, ${r.page}" else r.group; if (out.lastOrNull()?.first != g) out += g to mutableListOf(); out.last().second += r }; out }
    val half = lanes.sheet && lanes.frame == Frame.Tall
    val drawn = remember(rows) { rows.any { hasDrawing(it.key) } }
    val at = rememberLazyListState()
    LaunchedEffect(s.lit, page) {
        val id = s.lit ?: return@LaunchedEffect
        var n = 0
        for ((_, list) in blocks) { val i = list.indexOfFirst { it.id == id }; if (i >= 0) { at.scrollToItem(maxOf(0, n + i)); return@LaunchedEffect }; n += list.size + 1 }
    }
    LaunchedEffect(page, tab, q) { if (s.lit == null) at.scrollToItem(0) }
    InEasy(s, a)
    if (rows.isEmpty() && s.easyHits.isNotEmpty()) Unit
    else if (rows.isEmpty()) bench.parts.Empty(Icons.Search, if (q.isEmpty()) "Nothing changed" else "Nothing found", if (q.isEmpty()) (if (own != null) "${own.name} is printed like everything else." else "Every value is that of the preset.") else "No setting fits “$q”.", Modifier.weight(1f))
    else LazyColumn(Modifier.weight(1f).overKeys().fillMaxWidth(), at) {
        blocks.forEachIndexed { n, (g, list) ->
            item(key = "group $n $g") { Row(Modifier.fillMaxWidth().padding(start = Gap.l, end = Gap.m, top = Gap.m, bottom = 2.dp), verticalAlignment = Alignment.CenterVertically) { Section(g, Modifier.weight(1f)); if (hits != null && list.size > 1) Txt("${list.size}", style = Bench.type.small, color = c.ink3) } }
            items(list, key = { it.id }) { RawRow(it, a, q, if (half) 160.dp else 108.dp, it.id == s.lit, drawn, patternIn(s.raw)) }
        }
        item { Spacer(Modifier.height(Gap.xl)) }
    }
}

/** Whose values these are: the whole print's or those of one part, and the preset they start from. */
@Composable
private fun PresetRow(s: UiState, a: Actions, own: bench.model.Scope?, changed: Boolean) {
    var open by remember { mutableStateOf(false) }
    var parts by remember { mutableStateOf(false) }
    val tab = if (own != null) Tab.Print else s.rawTab
    if (tab == Tab.Material) { Hung(s, a); OldColor(s, a); s.unit?.let { UnitPart(it, { x -> a.classic("unit-$x") }) } }
    if (tab == Tab.Material && s.loaded.size > 1) Which(s.loaded.map { it.type }, s.rawSlot, s.loaded.map { it.color }, a::rawSlot)
    if (tab == Tab.Printer && s.nozzles > 1) Which(List(s.nozzles) { "Nozzle ${it + 1}" }, s.rawNozzle, null, a::rawNozzle)
    Row(Modifier.fillMaxWidth().padding(start = Gap.m, end = Gap.xs), verticalAlignment = Alignment.CenterVertically) {
        val m = s.loaded.getOrNull(s.rawSlot) ?: s.material
        val name = when (tab) { Tab.Print -> s.presets.firstOrNull { it.first == s.quality }?.second ?: s.qualities.firstOrNull { it.id == s.quality }?.preset ?: "–"; Tab.Material -> m.maker.ifBlank { m.type }; Tab.Printer -> "${s.printer.name} ${number(s.printer.nozzle, 1)} mm" }
        if (tab == Tab.Print && s.scopes.isNotEmpty()) {
            Box(Modifier.weight(if (own != null) 1f else 0.62f)) {
                Pick(own?.name ?: "All parts", { parts = true }, Modifier.fillMaxWidth(), "Settings for", changed = own != null && own.own > 0)
                Menu(parts, { parts = false }, listOf(MenuItem("All parts", on = own == null) { a.scope(null) }, MenuItem.LINE) + s.scopes.map { x -> MenuItem(if (x.inside) "    ${x.name}" else x.name, keys = if (x.own > 0) "${x.own} own" else null, on = x.id == s.scope) { a.scope(x.id) } })
            }
            Spacer(Modifier.width(6.dp))
        }
        if (own == null) Box(Modifier.weight(1f)) {
            Pick(name, { when (tab) { Tab.Print -> open = true; Tab.Material -> a.ask(Ask.PickMaterial(m.id, s.rawSlot)); Tab.Printer -> a.ask(Ask.PickPrinter(s.printer.id)) } }, Modifier.fillMaxWidth(), "Preset", changed = changed)
            Menu(open, { open = false }, s.presets.map { (id, n) -> MenuItem(n, on = id == s.quality) { a.choosePreset(id) } })
        }
        if (own == null) IconBtn(Icons.Save, "Save as your own preset", { a.save("preset") }, enabled = changed, size = 44.dp)
        IconBtn(Icons.Reset, if (own != null) "Print it like everything else" else "Undo all changes", { a.reset(if (own != null) "scope" else null) }, enabled = if (own != null) own.own > 0 else changed, size = 44.dp)
    }
}

@Composable
private fun Which(names: List<String>, now: Int, colors: List<Color>?, pick: (Int) -> Unit) = Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = Gap.m), Arrangement.spacedBy(6.dp), Alignment.CenterVertically) {
    names.forEachIndexed { i, n -> Row(Modifier.press({ pick(i) }, label = "${i + 1}: $n", role = Role.RadioButton, selected = i == now, fill = if (i == now) Bench.colors.mainSoft else Color.Transparent, edge = if (i == now) Bench.colors.signal else Bench.colors.line).heightIn(min = 40.dp).padding(horizontal = 10.dp), verticalAlignment = Alignment.CenterVertically) {
        if (colors != null) { Txt("${i + 1}", style = Bench.type.strong, color = Bench.colors.ink2); Spacer(Modifier.width(6.dp)); bench.parts.Swatch(colors[i], size = 16.dp); Spacer(Modifier.width(6.dp)) }
        Txt(n, style = Bench.type.strong, lines = 1)
    } }
}

/** what of Easy the search found, before the settings: a press leads there */
@Composable
private fun InEasy(s: UiState, a: Actions) { if (s.easyHits.isNotEmpty()) Column(Modifier.fillMaxWidth().line(Bench.colors.line, Side.Bottom)) { Section("In Easy", Modifier.padding(start = Gap.l, top = Gap.m, bottom = 2.dp)); for ((to, n, about) in s.easyHits.take(3)) OpenRow(n, { a.easy("go", to) }, note = about) } }

/** Only the search: over process, filament and printer at once, the best match first; or everything that was changed. */
@Composable
fun ColumnScope.ProSearch(s: UiState, a: Actions) {
    val c = Bench.colors
    val q = s.search.trim()
    val changed = s.raw.filter { it.old != null }
    val focus = remember { androidx.compose.ui.focus.FocusRequester() }
    LaunchedEffect(Unit) { runCatching { focus.requestFocus() } }
    Row(Modifier.fillMaxWidth().line(c.line, Side.Bottom).padding(horizontal = Gap.m), Arrangement.spacedBy(Gap.s), Alignment.CenterVertically) {
        SearchField(s.search, a::search, "Search ${s.raw.count { it.hidden == null }} settings", Modifier.weight(1f).focusRequester(focus), onClear = { a.search("") })
        Btn("${changed.size} changed", { a.onlyChanged(!s.onlyChanged) }, on = s.onlyChanged)
    }
    val rows = remember(q, s.hits, s.onlyChanged, s.raw) { if (q.isNotEmpty()) s.raw.associateBy { it.id }.let { m -> s.hits?.mapNotNull { m[it] } ?: s.raw.filter { it.name.contains(q, true) } }.filter { !s.onlyChanged || it.old != null } else if (s.onlyChanged) changed else emptyList() }
    InEasy(s, a)
    if (rows.isEmpty() && s.easyHits.isNotEmpty()) Unit
    else if (rows.isEmpty()) bench.parts.Empty(Icons.Search, if (q.isEmpty()) (if (s.onlyChanged) "Nothing changed" else "Search all settings") else "Nothing found", if (q.isEmpty()) (if (s.onlyChanged) "Every value is that of the preset." else "Process, filament and printer at once. A slip of the finger is forgiven.") else "No setting fits “$q”.", Modifier.weight(1f))
    else LazyColumn(Modifier.weight(1f).overKeys().fillMaxWidth()) {
        rows.forEachIndexed { i, r ->
            val place = "${r.tab.title}, ${r.page}"
            if (i == 0 || rows[i - 1].let { "${it.tab.title}, ${it.page}" } != place) item(key = "place $i") { Section(place, Modifier.padding(start = Gap.l, top = Gap.m, bottom = 2.dp)) }
            item(key = r.id) { RawRow(r, a, q, 108.dp, false, rows.any { hasDrawing(it.key) }, patternIn(s.raw), onPlace = { a.showRaw(r.id) }) }
        }
        item { Spacer(Modifier.height(Gap.xl)) }
    }
}

@Composable
private fun RawRow(r: RawSetting, a: Actions, found: String, field: androidx.compose.ui.unit.Dp, lit: Boolean, drawn: Boolean, pattern: String, onPlace: (() -> Unit)? = null) {
    val c = Bench.colors
    val changed = r.old != null
    val wide = field + 34.dp
    var open by remember { mutableStateOf(lit) }
    val focus = androidx.compose.ui.platform.LocalFocusManager.current
    Column(Modifier.fillMaxWidth().background(if (lit) c.mainSoft else Color.Transparent).mark(changed, c.signal, Side.Start, 3.dp)) {
        Row(Modifier.fillMaxWidth().heightIn(min = Bench.row).padding(end = Gap.m), verticalAlignment = Alignment.CenterVertically) {
            if (r.none != null) Box(Modifier.press({ a.leaveRaw(r.id, !r.none) }, label = "${r.name}: own value", role = Role.Checkbox, state = if (r.none) "Off" else "On", shape = RectangleShape).heightIn(min = 44.dp).padding(start = Gap.l, end = 2.dp), Alignment.Center) { bench.parts.Check(!r.none) }
            if (drawn) Box(Modifier.padding(start = if (r.none != null) Gap.xs else Gap.m).size(30.dp), Alignment.Center) { SettingDrawing(r.key, r.word.ifEmpty { r.value }, Modifier.size(30.dp), pattern = pattern) }
            Column(Modifier.weight(1f).press({ if (found.isNotEmpty()) focus.clearFocus(); open = !open }, label = r.name, state = if (open) "Explained" else null, shape = RectangleShape).heightIn(min = 44.dp).padding(start = if (r.none != null || drawn) Gap.s else Gap.l, top = 3.dp, bottom = 3.dp), verticalArrangement = Arrangement.Center) {
                Txt(marked(r.name, found), style = Bench.type.table, color = if (r.enabled && r.none != true) c.ink else c.inkOff, lines = 3)
                if (r.hidden != null) Txt("Hidden now", style = Bench.type.small, color = c.warn, lines = 1)
                if (r.unit == "°C") r.value.toFloatOrNull()?.let { bench.model.Units.fahrenheit(it) }?.let { Txt(it, style = Bench.type.small, color = c.ink3, lines = 1) }
                if (changed) Txt("was ${r.old.orEmpty().ifEmpty { "empty" }} ${r.unit}".trim(), style = Bench.type.small, color = c.ink3, lines = 1)
            }
            Spacer(Modifier.width(Gap.s))
            val on = r.enabled && r.none != true
            when (r.kind) {
                RawKind.Number -> NumberField(if (r.none == true) "–" else r.value, r.unit.takeIf { it.length <= 6 } ?: "", r.name, { a.setRaw(r.id, it) }, enabled = on, changed = changed, width = field, height = 34.dp, free = r.free)
                RawKind.Switch -> Box(Modifier.press({ a.setRaw(r.id, if (r.value == "1") "0" else "1") }, enabled = on, label = r.name, role = Role.Switch, state = if (r.value == "1") "On" else "Off").heightIn(min = 44.dp).padding(horizontal = 6.dp), Alignment.CenterEnd) { Switch(r.value == "1", enabled = on) }
                RawKind.Choice -> { var list by remember { mutableStateOf(false) }; Box { Pick(r.value.ifEmpty { "–" }, { list = true }, Modifier.width(wide), r.name, changed, enabled = on, min = 34.dp, lines = 2); Menu(list, { list = false }, r.options.mapIndexed { i, o ->
                    // the patterns of infill are easier to tell apart by what they look like
                    val lead: (@Composable () -> Unit)? = r.words.getOrNull(i)?.takeIf { isPattern(r.key) }?.let { w -> { SettingDrawing(r.key, w, Modifier.padding(vertical = 3.dp).size(38.dp)) } }
                    MenuItem(o, on = o == r.value, lead = lead) { a.setRaw(r.id, o) }
                }) } }
                RawKind.Text -> bench.parts.TextField(r.value, r.name, { a.setRaw(r.id, it) }, Modifier.width(wide), enabled = on, changed = changed)
                RawKind.Color -> Pick(r.value.ifEmpty { "None" }, { a.editRaw(r.id) }, Modifier.width(wide), r.name, changed, enabled = on, min = 34.dp, lead = colorOf(r.value)?.let { x -> { bench.parts.Swatch(x, size = 18.dp) } })
                RawKind.Code -> Pick(r.value.lineSequence().firstOrNull { it.isNotBlank() }?.trim() ?: "Empty", { a.editRaw(r.id) }, Modifier.width(wide), r.name, changed, enabled = on, min = 34.dp)
                RawKind.Own -> Pick(r.value.ifEmpty { "Open" }, { a.editRaw(r.id) }, Modifier.width(wide), r.name, changed, enabled = on, min = 34.dp)
            }
        }
        if (open) Column(Modifier.fillMaxWidth().padding(start = Gap.l, end = Gap.m, bottom = Gap.s)) {
            if (hasDrawing(r.key)) SettingDrawing(r.key, r.word.ifEmpty { r.value }, Modifier.fillMaxWidth().height(112.dp).padding(bottom = Gap.s), big = true, text = "${r.value} ${r.unit}".trim(), pattern = pattern)
            if (r.hidden != null) Row(Modifier.padding(bottom = Gap.s)) { Ico(Icons.Info, Modifier.padding(end = 6.dp, top = 1.dp), 15.dp, c.warn); Txt(r.hidden, style = Bench.type.note) }
            if (r.help.isNotBlank()) Txt(r.help, style = Bench.type.note, color = c.ink2)
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Txt(r.key.substringBefore('#'), Modifier.weight(1f).padding(vertical = Gap.s), Bench.type.code, c.ink3, 1)
                Btn("Wiki", { a.fix("wiki:settings#${r.key.substringBefore('#')}") }, kind = BtnKind.Quiet)
                if (onPlace != null && r.hidden == null) Btn("Show its page", onPlace, kind = BtnKind.Quiet)
                if (changed) Btn("Put back", { a.resetRaw(r.id) }, kind = BtnKind.Quiet, icon = Icons.Reset)
            }
        }
    }
}

/** the settings that have a drawing, by the engine's name */
private val DRAWN: Map<String, bench.model.Def> by lazy(LazyThreadSafetyMode.NONE) { bench.model.MIDDLE.flatMap { g -> g.defs.map { it.keys.first() to it } }.toMap() }

private fun drawnValue(d: bench.model.Def, value: String, word: String): Float = when (d.kind) {
    Setting.Kind.Choice -> d.options.indexOfFirst { it.second == word || it.first == value }.coerceAtLeast(0).toFloat()
    Setting.Kind.Switch -> if (value == "1" || value == "true") 1f else 0f
    else -> (value.removeSuffix("%").toFloatOrNull() ?: 0f).coerceIn(d.from, maxOf(d.from, d.to))
}

private const val PATTERN = "sparse_infill_pattern"
/** its choices are easier to tell apart by what they look like */
fun isPattern(key: String) = drawnAs(key) == PATTERN
/** the amount of infill is drawn in the pattern that is chosen */
private fun patternIn(all: List<RawSetting>) = all.firstOrNull { it.key == PATTERN }?.word.orEmpty()
/** a print setting that a material sets itself has the drawing of that setting */
private fun drawnAs(key: String) = key.removePrefix("filament_print_")
fun hasDrawing(key: String) = drawnAs(key).let { it in DRAWN || it in bench.model.ALSO }

/** The drawing of one of the engine's settings, for a row that is not made here. [value]: the engine's own word. */
@Composable
fun SettingDrawing(key: String, value: String, modifier: Modifier = Modifier, big: Boolean = false, text: String = "", pattern: String = "") {
    val also = bench.model.ALSO[drawnAs(key)]
    if (also != null) {
        val n = value.removeSuffix("%").toFloatOrNull() ?: 0f
        // a width in percent is one of the nozzle's
        val v = also.value ?: if (value.endsWith("%")) n / 100 * 0.4f else if (value == "true") 1f else n
        Drawing(also.draw, if (also.draw == Draw.LineWidth && v == 0f) 0.42f else v, modifier, big = big, choice = also.choice ?: if (also.words.isNotEmpty()) also.words.indexOf(value).coerceAtLeast(0) else v.toInt(), text = text, second = 15f)
        return
    }
    val d = DRAWN[drawnAs(key)] ?: return
    // the engine has more patterns than Intermediate offers
    if (d.draw == Draw.InfillPattern) return Drawing(d.draw, 0f, modifier, big = big, choice = bench.platform.patternOf(value), second = 15f)
    val v = drawnValue(d, value, value)
    Drawing(d.draw, v, modifier, big = big, choice = v.toInt(), text = text, second = if (d.draw == Draw.InfillAmount) bench.platform.patternOf(pattern).toFloat() else other(d))
}

/** a pattern is drawn at an ordinary density */
private fun other(d: bench.model.Def) = if (d.kind == Setting.Kind.Choice) 15f else 0f

/** #RRGGBB, as the engine writes colors */
private fun colorOf(t: String): Color? = if (t.length != 7 || t[0] != '#') null else t.drop(1).toLongOrNull(16)?.let { Color(0xFF000000 or it) }

/** the letters that were searched for, in the main color */
@Composable
private fun marked(name: String, found: String): androidx.compose.ui.text.AnnotatedString {
    val c = Bench.colors
    val at = if (found.isEmpty()) -1 else name.indexOf(found, ignoreCase = true)
    return androidx.compose.ui.text.buildAnnotatedString {
        append(name)
        if (at >= 0) addStyle(androidx.compose.ui.text.SpanStyle(color = c.signalInk, fontWeight = androidx.compose.ui.text.font.FontWeight.W600), at, at + found.length)
    }
}
