package bench.screens

import bench.model.Page
import bench.model.Has
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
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
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import bench.icons.Ico
import bench.icons.Icons
import bench.model.Actions
import bench.model.Ask
import bench.model.Mode
import bench.model.UiState
import bench.model.number
import bench.parts.Segments
import bench.parts.Btn
import bench.parts.BtnKind
import bench.parts.IconBtn
import bench.parts.MainAction
import bench.parts.PanelHead
import bench.parts.SearchField
import bench.parts.Section
import bench.parts.StateMark
import bench.parts.SpoolDisc
import bench.parts.Swatch
import bench.parts.SwitchRow
import bench.parts.TableRow
import bench.parts.Title
import bench.parts.Txt
import bench.parts.Veil
import bench.parts.floating
import bench.parts.mark
import bench.parts.numbers
import bench.parts.press
import bench.platform.LocalPlatform
import bench.scene.Eye
import bench.scene.P3
import bench.scene.SceneLook
import bench.scene.ScenePart
import bench.scene.SceneSpec
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Frame
import bench.theme.Gap
import bench.theme.Side
import bench.theme.line

/** A question over the page: in the middle of large windows, from below on phones. Escape and a tap beside it mean "not now". */
@Composable
fun AskLayer(ask: Ask, s: UiState, a: Actions) = Window(open = true) { lanes, bars ->
    Box(Modifier.fillMaxSize().onPreviewKeyEvent { if (it.type == KeyEventType.KeyDown && it.key == Key.Escape) { a.ask(null); true } else false }) {
        Veil({ a.ask(null) }, Modifier.fillMaxSize())
        val c = Bench.colors
        val sheet = lanes.sheet
        val wide = if (ask is Ask.PrintOrEdit) 600.dp else 480.dp
        val box = if (sheet && lanes.frame == Frame.Phone) Modifier.align(Alignment.BottomCenter).fillMaxWidth().background(c.panel, Corner.sheet).line(c.line, Side.Top).padding(bottom = bars.bottom)
        else Modifier.align(Alignment.Center).padding(top = bars.top + Gap.s, bottom = bars.bottom + Gap.s).widthIn(max = wide).fillMaxWidth().floating(c.edge)
        val most = if (sheet) lanes.height * 0.86f else lanes.height - Gap.l
        Column(box.heightIn(max = most).semantics { paneTitle = "Question"; isTraversalGroup = true }) {
            when (ask) {
                is Ask.PrintOrEdit -> PrintOrEdit(ask, a, lanes.frame == Frame.Phone)
                is Ask.Prepare -> Prepare(ask, a)
                is Ask.PrepareSteps -> PrepareSteps(ask, a)
                is Ask.PickPrinter -> PickPrinter(s, a)
                is Ask.PickMaterial -> PickMaterial(ask, s, a)
                is Ask.Customized -> Customized(ask, s, a)
                Ask.WhatChanges -> WhatChanges(s, a)
                is Ask.WhatFor -> WhatFor(ask.pick, s, a)
                Ask.ReadyBy -> s.readyBy?.let { ReadyByAsk(it, a) }
                is Ask.Replace -> Replace(ask, a)
                is Ask.PickSpool -> PickSpool(ask, a)
            }
        }
    }
}

/** A small picture of a model by itself. */
@Composable
fun ModelPicture(shape: String, modifier: Modifier = Modifier, look: SceneLook = SceneLook.Solid) {
    val c = Bench.colors
    var size by remember { mutableStateOf(IntSize.Zero) }
    Box(modifier.background(c.sceneGround, Corner.control).border(Bench.outline, c.line, Corner.control).padding(1.dp).onSizeChanged { size = it }) {
        if (size.width > 10) LocalPlatform.current.scene.View(SceneSpec(Eye(P3(7f, 0f, 27f), 330f, -30f, 24f), Rect(0f, 0f, size.width.toFloat(), size.height.toFloat()), listOf(ScenePart(shape, 0f, 0f)), 0f to 0f, false, look = look), c, Bench.dark, Modifier.fillMaxSize())
    }
}

/** A model came in: where it is from, what its maker allows, and the two things one can do with it. */
@Composable
private fun ColumnScope.PrintOrEdit(x: Ask.PrintOrEdit, a: Actions, narrow: Boolean) {
    val c = Bench.colors
    @Composable fun facts(m: Modifier) = Column(m) {
        Txt(numbers(x.detail to ""), style = Bench.type.strong)
        Spacer(Modifier.height(Gap.m))
        if (x.origin.site != null) { Section("From"); Txt(x.origin.site, style = Bench.type.strong); if (x.origin.author != null) Txt("by ${x.origin.author}", style = Bench.type.note, color = c.ink2); Spacer(Modifier.height(Gap.m)) }
        if (x.origin.license != null) { Section("License"); Txt(x.origin.license, style = Bench.type.strong); if (x.origin.allows != null) Txt(x.origin.allows, style = Bench.type.note, color = c.ink2) }
    }
    PanelHead(x.name, Modifier.line(c.line, Side.Bottom)) { IconBtn(Icons.Close, "Not now", { a.ask(null) }, color = c.ink2) }
    Column(Modifier.weight(1f, false).verticalScroll(rememberScrollState())) {
        if (x.shape.isEmpty()) Box(Modifier.padding(Gap.l)) { facts(Modifier.fillMaxWidth()) }   // the model itself is to be seen behind the question
        else if (narrow) Column(Modifier.padding(Gap.l)) { ModelPicture(x.shape, Modifier.fillMaxWidth().height(180.dp)); Spacer(Modifier.height(Gap.l)); facts(Modifier) }
        else Row(Modifier.padding(Gap.l)) { ModelPicture(x.shape, Modifier.width(290.dp).height(220.dp)); Spacer(Modifier.width(Gap.l)); facts(Modifier.weight(1f)) }
    }
    val print = @Composable { m: Modifier -> MainAction("Print", { a.answer("print") }, m, Icons.Onplate) }
    val edit = @Composable { m: Modifier -> Box(m.heightIn(min = 56.dp).press({ a.answer("edit") }, edge = c.edge).padding(horizontal = Gap.l), Alignment.CenterStart) { Row(verticalAlignment = Alignment.CenterVertically) { Ico(Icons.Pencil); Spacer(Modifier.width(Gap.m)); Txt("Edit", style = Bench.type.title) } } }
    Row(Modifier.fillMaxWidth().line(c.line, Side.Top).padding(Gap.m), Arrangement.spacedBy(Gap.s)) { edit(Modifier.weight(1f)); print(Modifier.weight(1f)) }
}

/** Pro asks once how a mesh is made ready for editing; the first answer is the one the other modes take without asking. */
@Composable
private fun ColumnScope.Prepare(x: Ask.Prepare, a: Actions) {
    val c = Bench.colors
    PanelHead("Make it ready for editing", Modifier.line(c.line, Side.Bottom)) { IconBtn(Icons.Close, "Not now", { a.ask(null) }, color = c.ink2) }
    Column(Modifier.weight(1f, false).verticalScroll(rememberScrollState())) {
        Txt("${x.name} is a mesh of ${grouped(x.triangles)} triangles. ${x.found}", Modifier.padding(Gap.l), color = c.ink2)
        val ways = listOf("Prepare it automatically" to "Closes gaps, finds flat faces, round holes and edges", "Choose what is done" to "Pick the steps and see each result", "Open it as it is" to "Keep every triangle")
        ways.forEachIndexed { i, (n, t) ->
            val on = i == x.choice
            Row(Modifier.fillMaxWidth().line(c.line, Side.Top).press({ a.ask(x.copy(choice = i)) }, role = Role.RadioButton, selected = on, fill = if (on) c.mainSoft else Color.Transparent, shape = RectangleShape).mark(on, c.signal, Side.Start, 3.dp).heightIn(min = 60.dp).padding(horizontal = Gap.l), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) { Txt(n, style = Bench.type.strong); Txt(t, style = Bench.type.note, color = c.ink2) }; if (on) Ico(Icons.Check, size = 20.dp, color = c.signal)
            }
        }
        Box(Modifier.line(c.line, Side.Top)) { SwitchRow("Do the same next time", x.remember, { a.ask(x.copy(remember = it)) }, check = true) }
    }
    Foot { Btn("Not now", { a.ask(null) }, kind = BtnKind.Quiet); MainAction("Open", { a.answer("prepare:${x.choice}") }, Modifier.widthIn(min = 160.dp), Icons.Pencil) }
}

/** Pro: each step of the preparation by itself. */
@Composable
private fun ColumnScope.PrepareSteps(x: Ask.PrepareSteps, a: Actions) {
    val c = Bench.colors
    PanelHead("Prepare ${x.name}", Modifier.line(c.line, Side.Bottom)) { IconBtn(Icons.Close, "Not now", { a.ask(null) }, color = c.ink2) }
    Column(Modifier.weight(1f, false).verticalScroll(rememberScrollState())) {
        SwitchRow("Repair the surface", x.repair, { a.ask(x.copy(repair = it)) }, note = "Closes gaps, joins shells that overlap")
        SwitchRow("Find flat and round faces", x.faces, { a.ask(x.copy(faces = it)) }, note = "They can then be pulled and resized")
        if (x.faces) {
            Section("How far a face may lie from the triangles, in mm", Modifier.padding(start = Gap.l, top = Gap.m, bottom = Gap.xs))
            Box(Modifier.padding(horizontal = Gap.l)) { Segments(Ask.PrepareSteps.TOLERANCES, x.tolerance, { a.ask(x.copy(tolerance = it)) }, Modifier.fillMaxWidth()) }
        }
        if (x.withUnit) {
            Section("Unit of the file", Modifier.padding(start = Gap.l, top = Gap.m, bottom = Gap.xs))
            Box(Modifier.padding(horizontal = Gap.l)) { Segments(Ask.PrepareSteps.UNITS, x.unit, { a.ask(x.copy(unit = it)) }, Modifier.fillMaxWidth()) }
        }
        Spacer(Modifier.height(Gap.m))
        Box(Modifier.line(c.line, Side.Top)) { SwitchRow("Do the same next time", x.remember, { a.ask(x.copy(remember = it)) }, check = true) }
    }
    Foot { Btn("Not now", { a.ask(null) }, kind = BtnKind.Quiet); MainAction("Open", { a.answer("prepare:steps") }, Modifier.widthIn(min = 160.dp), Icons.Pencil) }
}

@Composable
internal fun Foot(content: @Composable RowScope.() -> Unit) = Row(Modifier.fillMaxWidth().line(Bench.colors.line, Side.Top).padding(Gap.m), Arrangement.spacedBy(Gap.s, Alignment.End), Alignment.CenterVertically, content)

fun grouped(n: Int): String = n.toString().reversed().chunked(3).joinToString(",").reversed()

/** A list to choose from. Long ones get a search field; only what is in sight is built. */
@Composable
private fun <T> ColumnScope.PickList(all: List<T>, text: (T) -> String, hint: String, row: @Composable (T) -> Unit) {
    var q by remember { mutableStateOf("") }
    if (all.size > 9) Row(Modifier.fillMaxWidth().line(Bench.colors.line, Side.Bottom).padding(horizontal = Gap.m)) { SearchField(q, { q = it }, hint, Modifier.weight(1f), onClear = { q = "" }) }
    val hits = remember(all, q) { all.filter { x -> q.isBlank() || q.trim().split(' ').all { text(x).contains(it, true) } } }
    if (hits.isEmpty()) Txt("Nothing found", Modifier.padding(Gap.l), color = Bench.colors.ink2)
    androidx.compose.foundation.lazy.LazyColumn(Modifier.weight(1f, false)) { items(hits.size) { row(hits[it]) } }
}

@Composable
private fun ColumnScope.PickPrinter(s: UiState, a: Actions) {
    val c = Bench.colors
    PanelHead("Printer", Modifier.line(c.line, Side.Bottom)) { Btn("Add", { a.page(bench.model.Page.Welcome) }, kind = BtnKind.Quiet, icon = Icons.Plus); IconBtn(Icons.Close, "Close", { a.ask(null) }, color = c.ink2) }
    PickList(s.printers, { "${it.via} ${it.name} ${it.nozzle}" }, "Find a printer") { p ->
        TableRow({ a.choosePrinter(p.id); a.ask(null) }, on = p.id == s.printer.id, min = 64.dp) {
            PrinterDrawing(p, Modifier.size(42.dp)); Spacer(Modifier.width(Gap.m))
            Column(Modifier.weight(1f)) { Txt(p.name, style = Bench.type.strong, lines = 2); if (s.connected) Row(verticalAlignment = Alignment.CenterVertically) { StateMark(readyTone(p.ready)); Spacer(Modifier.width(6.dp)); Txt(readyText(p), style = Bench.type.note, color = c.ink2, lines = 1) } else Txt(listOf(p.via, "${number(p.nozzle, 1)} mm nozzle").filter { it.isNotBlank() }.joinToString(", "), style = Bench.type.note, color = c.ink2, lines = 1) }
            if (p.size.x > 0) Txt(numbers(sizeText(p.size) to bench.model.Units.name), style = Bench.type.note, color = c.ink3, lines = 1)
        }
    }
}

@Composable
private fun ColumnScope.PickMaterial(x: Ask.PickMaterial, s: UiState, a: Actions) {
    val c = Bench.colors
    PanelHead("Material", Modifier.line(c.line, Side.Bottom), "What fits the ${s.printer.name}") { IconBtn(Icons.Close, "Close", { a.ask(null) }, color = c.ink2) }
    PickList(s.materials, { "${it.type} ${it.maker} ${it.colorName} ${it.traits}" }, "Find a material") { m ->
        TableRow({ a.chooseMaterial(m.id, x.slot); a.ask(null) }, on = m.id == x.current, min = 60.dp) {
            Swatch(m.color, size = 32.dp); Spacer(Modifier.width(Gap.m))
            Column(Modifier.weight(1f)) { Txt(listOf(m.type, m.colorName).filter { it.isNotBlank() }.joinToString(", "), style = Bench.type.strong, lines = 1); Txt(m.traits.ifBlank { m.maker }, style = Bench.type.note, color = c.ink2, lines = 1) }
            if (m.nozzle > 0) Txt(numbers("${m.nozzle}" to "°C", "${m.bed}" to "°C"), style = Bench.type.strong, color = c.ink2, lines = 1)
        }
    }
}

/** Which spool hangs in this slot. The ones that fit come first; another material is offered, but said. */
@Composable
private fun ColumnScope.PickSpool(x: Ask.PickSpool, a: Actions) {
    val c = Bench.colors
    PanelHead(if (x.print != null) "Printed from which spool?" else "Spool for filament ${x.slot}", Modifier.line(c.line, Side.Bottom), x.filament) { IconBtn(Icons.Close, "Close", { a.ask(null) }, color = c.ink2) }
    if (x.list.isEmpty()) Txt("There is no spool in “My spools” yet. Add this one: then you see before each print whether it is enough, and its price counts.", Modifier.padding(Gap.l), color = c.ink2)
    else PickList(x.list, { "${it.row.number} ${it.row.title} ${it.row.about} ${it.row.note}" }, "Find a spool") { o ->
        TableRow({ if (x.print != null) a.shelf("print_spool", "${x.print}:${x.slot}", o.row.id) else a.shelf("hang", o.row.id, "${x.slot}"); a.ask(null) }, on = o.row.id == x.now, min = 60.dp) {
            SpoolDisc(o.row.color, o.row.share / 100f, 36.dp); Spacer(Modifier.width(Gap.m))
            Column(Modifier.weight(1f)) { Row(verticalAlignment = Alignment.CenterVertically) { SpoolNumber(o.row.number); Spacer(Modifier.width(7.dp)); Txt(o.row.title, style = Bench.type.strong, lines = 1) }
                Txt(if (o.fits) listOfNotNull(o.row.about, o.row.place).joinToString("  ·  ") else "${o.row.about}  ·  another material", style = Bench.type.note, color = if (o.fits) c.ink2 else c.warn, lines = 1) }
            Spacer(Modifier.width(Gap.s)); if (!o.enough) { Ico(Icons.Warn, size = 15.dp, color = c.warn, label = "Not enough for this plate"); Spacer(Modifier.width(5.dp)) }; Txt(o.row.left, style = Bench.type.strong, lines = 1)
        }
    }
    if (x.print != null) Foot { Btn("Not one of my spools", { a.shelf("print_spool", "${x.print}:${x.slot}"); a.ask(null) }, kind = BtnKind.Quiet) }
    else Foot { if (x.now != null) Btn("Take it off", { a.shelf("hang", x.now, "0"); a.ask(null) }, kind = BtnKind.Quiet); Btn("My spools", { a.ask(null); a.shelf("show", x.now.orEmpty()) }, kind = BtnKind.Quiet); Btn("Add it", { a.ask(null); a.shelf("new", "${x.slot}", "here") }, icon = Icons.Plus) }
}

/** Easy's way back: what was changed in another mode, line by line, and one press to undo it. */
@Composable
private fun ColumnScope.Customized(x: Ask.Customized, s: UiState, a: Actions) {
    val c = Bench.colors
    PanelHead("Customized", Modifier.line(c.line, Side.Bottom)) { IconBtn(Icons.Close, "Close", { a.ask(null) }, color = c.ink2) }
    Column(Modifier.weight(1f, false).verticalScroll(rememberScrollState())) {
        Txt("These values differ from the preset “${s.qualities.firstOrNull { it.id == s.quality }?.name ?: "Standard"}”. They stay as they are until you put them back.", Modifier.padding(Gap.l), color = c.ink2)
        for (v in x.changes) Row(Modifier.fillMaxWidth().line(c.line, Side.Top).heightIn(min = 52.dp).padding(start = Gap.l, end = Gap.xs), verticalAlignment = Alignment.CenterVertically) {
            Txt(v.name, Modifier.weight(1f), Bench.type.strong)
            Txt(numbers(v.from to v.unit), style = Bench.type.strong, color = c.ink3, lines = 1); Ico(Icons.Go, Modifier.padding(horizontal = 6.dp), 15.dp, c.ink3); Txt(numbers(v.to to v.unit), style = Bench.type.strong, color = c.signalInk, lines = 1)
            IconBtn(Icons.Reset, "Put back ${v.name}", { a.reset(v.key) }, color = c.ink2)
        }
    }
    Foot { Btn("Put all back", { for (v in x.changes) a.reset(v.key); a.ask(null) }, icon = Icons.Reset); Btn("Keep them", { a.ask(null) }) }
}

/** One field for everything: settings, tools, pages, lessons. The keyboard's way through the app. */
@Composable
fun CommandLayer(s: UiState, a: Actions) = Window(open = true) { lanes, bars ->
    val c = Bench.colors
    val q = s.search
    // what is typed right away goes into the field, not to the shortcuts of the plate
    val focus = remember { androidx.compose.ui.focus.FocusRequester() }
    LaunchedEffect(Unit) { if (q.isEmpty()) runCatching { focus.requestFocus() } }
    Box(Modifier.fillMaxSize().onPreviewKeyEvent { if (it.type == KeyEventType.KeyDown && it.key == Key.Escape) { a.back(); true } else false }) {
        Veil(a::back, Modifier.fillMaxSize())
        Column(Modifier.align(Alignment.TopCenter).padding(top = bars.top + if (lanes.frame == Frame.Wide) 72.dp else Gap.s, bottom = bars.bottom + Gap.s).padding(horizontal = Gap.m).widthIn(max = 640.dp).fillMaxWidth().floating(c.edge, raised = false).semantics { paneTitle = "Find anything" }) {
            Row(Modifier.fillMaxWidth().line(c.line, Side.Bottom).padding(horizontal = Gap.m)) { SearchField(q, a::search, "Find a setting, a tool, a page", Modifier.weight(1f).focusRequester(focus), "Esc") }
            val settings = if (q.isBlank()) emptyList() else if (s.hits != null) s.raw.associateBy { it.id }.let { m -> s.hits.mapNotNull { m[it] } } else s.raw.filter { it.name.contains(q, true) || it.key.contains(q, true) }
            val pages = listOfNotNull(if (Has.Calibration in s.has) Triple("Calibration", Icons.Gauge, Page.Calibration) else null, if (Has.Plugins in s.has) Triple("Plugins", Icons.Plugins, Page.Plugins) else null, Triple("Look", Icons.Look, Page.Look)).filter { q.isNotBlank() && it.first.contains(q, true) } +
                s.calibrations.filter { q.isNotBlank() && it.name.contains(q, true) }.map { Triple(it.name, it.icon, null) }
            val tools = toolsFor(s.copy(mode = Mode.Pro)).flatten().filter { q.isNotBlank() && it.name.contains(q, true) }
            val lessons = s.lessons.filter { q.isNotBlank() && (it.name.contains(q, true) || it.about.contains(q, true)) }
            val units = q.length > 1 && listOf("units", "mm", "millimeters", "metric", "inches", "us units", "measurement", "sizes in mm", "sizes in inches").any { it.startsWith(q.trim(), true) }
            val station = Has.Station in s.has && q.trim().length > 1 && (" $STATION".contains(" ${q.trim()}", true) || listOf("browser", "web page", "website", "station", "chromebook", "chrome", "edge", "wi-fi", "wifi", "wlan", "network", "computer", "laptop", "phone", "online").any { it.startsWith(q.trim(), true) })
            Column(Modifier.weight(1f, false).verticalScroll(rememberScrollState()).padding(bottom = Gap.s)) {
                if (units) Row(Modifier.fillMaxWidth().heightIn(min = 56.dp).padding(horizontal = Gap.l), verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) { Txt("Sizes in mm or inches", style = Bench.type.strong); Txt("Layer heights, nozzles and speeds stay in mm", style = Bench.type.note, color = c.ink2) }
                    bench.parts.UnitSwitch({ a.option("inches", it) })
                }
                if (settings.isNotEmpty()) Head("Settings", settings.size)
                for (r in settings.take(if (lanes.frame == Frame.Low) 3 else 6)) Hit(null, r.name, "${r.tab.title}, ${r.page}", { a.showRaw(r.id) }) { Txt(numbers((if (r.kind == bench.model.RawKind.Switch) (if (r.value == "1") "On" else "Off") else r.value) to r.unit), style = Bench.type.strong, color = if (r.old != null) c.signalInk else c.ink2, lines = 1) }
                if (s.easyHits.isNotEmpty()) Head("In Easy", s.easyHits.size)
                for ((to, n, about) in s.easyHits) Hit(Icons.Go, n, about, { a.back(); a.easy("go", to) }) { }
                if (tools.isNotEmpty()) Head("Tools", tools.size)
                for (t in tools) Hit(t.icon, t.name, "Model", { a.tool(t.id); a.back() }) { }
                if (pages.isNotEmpty() || station) Head("Pages", pages.size + if (station) 1 else 0)
                if (station) Hit(Icons.Globe, STATION, "Through this device, on its printers", { a.back(); a.classic("station") }) { if (s.station) Txt("On", style = Bench.type.strong, color = c.signalInk) }
                for ((n, i, p) in pages) Hit(i, n, if (p == null) "Calibration" else "Page", { if (p != null) a.page(p) else { a.back(); a.calibrate(s.calibrations.first { it.name == n }.id) } }) { }
                if (lessons.isNotEmpty()) Head("Lessons", lessons.size)
                for (l in lessons.take(3)) Hit(l.icon, l.name, l.about, { a.lesson(l.id) }) { Txt(numbers("${l.minutes}" to "min"), style = Bench.type.strong, color = c.ink2) }
                if (settings.isEmpty() && s.easyHits.isEmpty() && tools.isEmpty() && lessons.isEmpty() && pages.isEmpty() && !units && !station) Txt(if (q.isBlank()) "Type a few letters, for example “support” or “first layer”." else "Nothing has “$q” in its name.", Modifier.padding(Gap.l), color = c.ink2)
            }
        }
    }
}

@Composable
private fun Head(name: String, n: Int) = Row(Modifier.fillMaxWidth().padding(start = Gap.l, end = Gap.l, top = Gap.m, bottom = 2.dp)) { Section(name, Modifier.weight(1f)); Txt("$n", style = Bench.type.small, color = Bench.colors.ink3) }

@Composable
private fun Hit(icon: androidx.compose.ui.graphics.vector.ImageVector?, name: String, note: String, onClick: () -> Unit, end: @Composable () -> Unit) {
    val c = Bench.colors
    Row(Modifier.fillMaxWidth().press(onClick, shape = RectangleShape).heightIn(min = 48.dp).padding(horizontal = Gap.l), verticalAlignment = Alignment.CenterVertically) {
        if (icon != null) { Ico(icon, size = 20.dp, color = c.ink2); Spacer(Modifier.width(Gap.m)) }
        Column(Modifier.weight(1f)) { Txt(name, style = Bench.type.strong, lines = 1); Txt(note, style = Bench.type.small, color = c.ink3, lines = 1) }
        Spacer(Modifier.width(Gap.m)); end()
    }
}
