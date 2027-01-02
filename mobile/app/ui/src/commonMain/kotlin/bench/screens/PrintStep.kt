package bench.screens

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import bench.icons.Ico
import bench.icons.Icons
import bench.model.Actions
import bench.model.Has
import bench.model.Ask
import bench.model.Material
import bench.model.Mode
import bench.model.Printer
import bench.model.Ready
import bench.model.Running
import bench.model.Spool
import bench.model.UiState
import bench.model.number
import bench.parts.Btn
import bench.parts.BtnKind
import bench.parts.Hair
import bench.parts.IconBtn
import bench.parts.Menu
import bench.parts.MenuItem
import bench.parts.OpenRow
import bench.parts.PanelHead
import bench.parts.Pick
import bench.parts.Readout
import bench.parts.Section
import bench.parts.StateMark
import bench.parts.Swatch
import bench.parts.SwitchRow
import bench.parts.Time
import bench.parts.Tone
import bench.parts.Txt
import bench.parts.Upright
import bench.parts.floating
import bench.parts.lessonTarget
import bench.parts.numbers
import bench.parts.timeText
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
import bench.theme.LocalLanes
import bench.theme.Side
import bench.theme.hair
import bench.theme.line

fun readyTone(r: Ready) = when (r) { Ready.Ready -> Tone.Good; Ready.Printing -> Tone.Info; Ready.Finished -> Tone.Good; Ready.Offline -> Tone.Bad; Ready.Attention -> Tone.Warn }
fun readyText(p: Printer) = when (p.ready) { Ready.Ready -> "Ready"; Ready.Printing -> "Printing, ${timeText(p.minutesLeft)} left"; Ready.Finished -> "Finished, plate to be cleared"; Ready.Offline -> "Switched off"; Ready.Attention -> "Needs attention" }

@Composable
fun PrintStep(s: UiState, a: Actions) {
    val run = s.running
    val r = s.sliced
    val h = r?.layerHeight ?: 0.2f
    Stage(
        s, a, emptyList(),
        { free, lanes ->
            val eye = if (run != null) previewEye(s) else if (lanes.sheet) partEye(s) else plateEye(s)
            val full = run == null
            SceneSpec(eye, free, s.items.map { ScenePart(it.shape, it.x, it.y, 0f, it.turn, if (full) s.material.color else null, supports = it.supports) }, s.printer.size.x to s.printer.size.y, corner = s.corner, count = s.count, look = if (full) SceneLook.Solid else SceneLook.Lines, cut = if (run == null) 1e9f else run.layer * h, layer = h)
        },
        { MainFor(s, a, it) }, sheetPart = if (run != null) 0.44f else 0.52f,
        over = { _, room -> if (run != null) Progress(s, run, room) else if (Has.Fleet in s.has && s.mode != Mode.Easy && room.width > 520.dp && room.height > 420.dp) Fleet(s, a, room) },
        panel = { if (run != null) RunningPanel(s, a, run) else ReadyPanel(s, a) },
    )
}

// ---- before the print ----------------------------------------------------------------------------------------------------

/** All printers in one table: what each is doing, what is loaded, when it is free. */
@Composable
private fun BoxScope.Fleet(s: UiState, a: Actions, room: FreeRoom) {
    val c = Bench.colors
    Column(Modifier.at(room.left + Gap.m, room.top + Gap.m).width(room.width - Gap.m * 2).floating()) {
        Row(Modifier.fillMaxWidth().line(c.line, Side.Bottom).padding(start = Gap.l, end = Gap.xs), verticalAlignment = Alignment.CenterVertically) {
            Section("Printers", Modifier.weight(1f)); Btn("Add a printer", { a.page(bench.model.Page.Welcome) }, kind = BtnKind.Quiet, icon = Icons.Plus)
        }
        for (p in s.printers) bench.parts.TableRow({ a.choosePrinter(p.id) }, on = p.id == s.printer.id, min = 52.dp) {
            Ico(if (p.build == bench.model.Load.Closed) Icons.Printer else Icons.Printeropen, color = if (p.ready == Ready.Offline) c.inkOff else c.ink)
            Spacer(Modifier.width(Gap.m))
            Txt(p.name, Modifier.weight(1.3f), Bench.type.strong, if (p.ready == Ready.Offline) c.ink3 else c.ink, 1)
            Row(Modifier.weight(1.9f), verticalAlignment = Alignment.CenterVertically) { StateMark(readyTone(p.ready)); Spacer(Modifier.width(Gap.s)); Txt(readyText(p), style = Bench.type.body, color = c.ink2, lines = 1) }
            Row(Modifier.width(92.dp), Arrangement.spacedBy(3.dp)) { for (x in p.spools.take(4)) Swatch(x.color, size = 16.dp) }
            Txt(if (p.ready == Ready.Offline) numbers("–" to "") else numbers("${p.nozzleNow}" to "°C", "${p.bedNow}" to "°C"), Modifier.width(110.dp), Bench.type.strong, c.ink2, 1, androidx.compose.ui.text.style.TextAlign.End)
        }
    }
}

@Composable
private fun ColumnScope.ReadyPanel(s: UiState, a: Actions) {
    val c = Bench.colors
    PanelHead("Print", Modifier.line(c.line, Side.Bottom)) { if (s.connected || s.sendsTo != null || s.ownPrinter != null) Btn("Save to a file", { a.save("print") }, kind = BtnKind.Quiet, icon = Icons.Save) }
    Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
        Notices(s, a)
        val p = s.printer
        OpenRow(p.name, { a.ask(Ask.PickPrinter(p.id)) }, Modifier.lessonTarget("printer"), if (s.connected) readyText(p) else s.sendsTo?.let { "Connected over the network" } ?: s.ownPrinter?.let { "Prints on $it" } ?: "Not connected", { PrinterDrawing(p, Modifier.size(44.dp)) }, min = 64.dp, divider = true)
        if (!s.connected) { PlainPrint(s, a); return@Column }
        Section("Material", Modifier.padding(start = Gap.l, top = Gap.l, bottom = Gap.xs))
        val used = s.sliced?.materials?.ifEmpty { null } ?: listOf(s.material to (s.sliced?.grams ?: 0f))
        used.forEachIndexed { i, (m, g) -> SlotRow(s, a, i, m, g, p) }
        Section("Before it starts", Modifier.padding(start = Gap.l, top = Gap.l))
        SwitchRow("Level the plate", s.options["level"] ?: true, { a.option("level", it) }, note = "Takes about 3 min")
        if (s.mode != Mode.Easy) {
            SwitchRow("Check the flow", s.options["flow"] ?: false, { a.option("flow", it) }, note = "Prints a test line and measures it")
            SwitchRow("Film a time lapse", s.options["film"] ?: false, { a.option("film", it) })
        }
        if (s.mode == Mode.Pro) SwitchRow("Only send the file", s.options["send"] ?: false, { a.option("send", it) }, note = "Start it at the printer")
        // what belongs to this print comes first
        Spacer(Modifier.height(Gap.s)); Hair()
        OpenRow("Save to card or stick", { a.save("card") }, icon = { Ico(Icons.Save, color = Bench.colors.ink2) }, min = 60.dp, divider = true)
        OpenRow("What went wrong with a print?", { a.classic("doctor") }, note = "Likely causes and what to change", icon = { Ico(Icons.Gear, color = Bench.colors.ink2) }, min = 60.dp, divider = true)
        Spacer(Modifier.height(Gap.m))
    }
}

@Composable
private fun DeviceRow(s: UiState, a: Actions) = OpenRow("Device", { a.classic("device") }, note = "${s.ownPrinter}: state and filaments", icon = { Ico(Icons.Printer, color = Bench.colors.ink2) }, min = 60.dp, divider = true)

@Composable
private fun AddPrinter(a: Actions) = OpenRow("Add your printer", { a.classic("device") }, note = "Then it prints from here", icon = { Ico(Icons.Printer, color = Bench.colors.ink2) }, min = 60.dp, divider = true)

/** A printer that does not talk to the app: what the job is, and the ways to get it there. */
@Composable
private fun PlainPrint(s: UiState, a: Actions) {
    val r = s.sliced
    // a print that runs is there whatever is on the plate here
    if (r == null) { Txt("Slice first. Then the print can be saved or sent.", Modifier.padding(Gap.l), color = Bench.colors.ink2); Hair(); if (s.ownPrinter != null) DeviceRow(s, a) else if (s.sendsTo == null) AddPrinter(a); return }
    Column(Modifier.padding(horizontal = Gap.l, vertical = Gap.m)) {
        Time(r.minutes, style = Bench.type.large)
        Row(Modifier.fillMaxWidth().padding(top = Gap.s), Arrangement.SpaceBetween) { Readout(beside("Material", bench.model.Units.ounces(r.grams)), numbers(number(r.grams, 1) to "g")); Readout(beside("Length", bench.model.Units.feet(r.meters)), numbers(number(r.meters, 2) to "m")); Readout("Layers", numbers("${r.layers}" to "")) }
    }
    Hair()
    OpenRow("Connection", { a.classic("connection") }, note = if (s.sendsTo != null) s.sendsTo else "Send prints over the network", icon = { Ico(Icons.Wifi, color = Bench.colors.ink2) }, min = 60.dp, divider = true)
    if (s.ownPrinter == null && s.sendsTo == null) AddPrinter(a)
    if (s.ownPrinter != null) DeviceRow(s, a)
    if (s.sendsTo != null) OpenRow("The printer's own page", { a.classic("device") }, note = "State, camera, files", icon = { Ico(Icons.Globe, color = Bench.colors.ink2) }, min = 60.dp, divider = true)
    OpenRow("Save to card or stick", { a.save("card") }, icon = { Ico(Icons.Save, color = Bench.colors.ink2) }, min = 60.dp, divider = true)
    OpenRow("Share the G-code file", { a.save("shareprint") }, icon = { Ico(Icons.Share, color = Bench.colors.ink2) }, min = 60.dp, divider = true)
    OpenRow("What went wrong with a print?", { a.classic("doctor") }, note = "Likely causes and what to change", icon = { Ico(Icons.Gear, color = Bench.colors.ink2) }, min = 60.dp, divider = true)
}

/** A material of the job, and the slot of the printer it comes from. The two colors stand side by side. */
@Composable
private fun SlotRow(s: UiState, a: Actions, i: Int, m: Material, grams: Float, p: Printer) {
    val c = Bench.colors
    val slot = p.spools.firstOrNull { it.slot == (s.slots[i] ?: p.spools.firstOrNull()?.slot) }
    var open by remember { mutableStateOf(false) }
    Row(Modifier.fillMaxWidth().heightIn(min = 56.dp).padding(horizontal = Gap.l), verticalAlignment = Alignment.CenterVertically) {
        Swatch(m.color, size = 28.dp); Spacer(Modifier.width(10.dp))
        Column(Modifier.weight(0.85f)) { Txt("${m.type}, ${m.colorName}", style = Bench.type.strong, lines = 1); Txt(numbers(number(grams, 1) to "g"), style = Bench.type.note, color = c.ink2, lines = 1) }
        Ico(Icons.Go, size = 16.dp, color = c.ink3); Spacer(Modifier.width(10.dp))
        Box(Modifier.weight(1f)) {
            Pick(slot?.let { slotName(it) } ?: "Choose", { open = true }, Modifier.fillMaxWidth(), "Slot for ${m.type}", lead = slot?.takeIf { LocalLanes.current.frame != Frame.Low }?.let { { Swatch(it.color, size = 20.dp) } }, note = slot?.let { sp -> sp.type + (sp.gramsLeft?.let { ", $it g left" } ?: "") }, min = 48.dp)
            Menu(open, { open = false }, p.spools.map { x -> MenuItem("${slotName(x)}: ${x.type}, ${x.colorName}", on = x == slot) { a.slot(i, x.slot) } })
        }
    }
}

private fun slotName(s: Spool) = if (s.slot == 0) "Spool holder" else "Slot ${s.slot}"

// ---- while it prints -----------------------------------------------------------------------------------------------------

/** Readable from the other end of the shop: how far, how long, which layer. */
@Composable
private fun BoxScope.Progress(s: UiState, run: Running, room: FreeRoom) {
    val c = Bench.colors
    val small = room.width < 480.dp || room.height < 380.dp
    val pad = if (small) Gap.m else Gap.xl
    Column(Modifier.at(room.left + pad, room.top + pad).width(room.width - pad * 2)) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.Top) {
            Column(Modifier.weight(1f)) {
                Txt(numbers("${run.percent}" to "%"), style = if (small) Bench.type.large else Bench.type.giant, lines = 1)
                if (!small) Txt(if (run.paused) "Paused" else "Printing on ${s.printer.name}", color = c.ink2, lines = 1)
            }
            Column(horizontalAlignment = Alignment.End) {
                Time(run.minutesLeft, style = if (small) Bench.type.read else Bench.type.large)
                Txt("left, done at ${run.ends}", color = c.ink2, lines = 1)
            }
        }
        // one bar for the whole print; marks at each quarter
        Canvas(Modifier.fillMaxWidth().padding(top = if (small) Gap.s else Gap.l).height(12.dp).semantics { contentDescription = "Progress of the print"; progressBarRangeInfo = ProgressBarRangeInfo(run.percent / 100f, 0f..1f) }) {
            val h = 4.dp.toPx(); val y = size.height - h
            drawRect(c.line, Offset(0f, y), Size(size.width, h)); drawRect(c.signal, Offset(0f, y), Size(size.width * run.percent / 100f, h))
            for (q in 0..4) drawRect(c.ink3, Offset((size.width - hair()) * q / 4, 0f), Size(hair(), y - 2.dp.toPx()))
        }
    }
    if (!small) Row(Modifier.at(room.left + pad, room.bottom - 84.dp).floating().padding(horizontal = Gap.l, vertical = Gap.s), Arrangement.spacedBy(Gap.l), Alignment.CenterVertically) {
        Readout("Layer", numbers("${run.layer}" to "of ${run.layers}"), style = Bench.type.read); Upright(36.dp)
        Readout("Height", numbers(bench.model.Units.show(run.layer * (s.sliced?.layerHeight ?: 0.2f)) to bench.model.Units.name), style = Bench.type.read); Upright(36.dp)
        Readout("Used", numbers(number(run.grams, 1) to "of ${number(run.gramsAll, 1)} g"), style = Bench.type.read)
    }
}

@Composable
private fun ColumnScope.RunningPanel(s: UiState, a: Actions, run: Running) {
    val c = Bench.colors
    val lanes = LocalLanes.current
    PanelHead(s.printer.name, Modifier.line(c.line, Side.Bottom)) { Btn("Stop", { a.stop() }, kind = BtnKind.Danger, icon = Icons.Stop); Spacer(Modifier.width(Gap.xs)) }
    Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
        Notices(s, a)
        if (lanes.frame == Frame.Wide) CameraPicture(s, run, Modifier.padding(Gap.m).fillMaxWidth().aspectRatio(16f / 9f))
        Gauge("Nozzle", run.nozzle.first, run.nozzle.second, "°C", run.heat, 180f, 240f)
        Gauge("Plate", run.bed.first, run.bed.second, "°C", run.bedHeat, 20f, 70f)
        if (run.chamber != null) Gauge("Chamber", run.chamber, null, "°C", emptyList(), 0f, 60f)
        if (s.mode != Mode.Easy) { Gauge("Fan", run.fan, null, "%", emptyList(), 0f, 100f); Gauge("Speed", run.speed, null, "%", emptyList(), 0f, 200f) }
        if (lanes.frame != Frame.Wide) CameraPicture(s, run, Modifier.padding(Gap.m).fillMaxWidth().aspectRatio(16f / 9f))
        if (s.mode == Mode.Pro) Row(Modifier.fillMaxWidth().padding(horizontal = Gap.m), Arrangement.spacedBy(Gap.s)) { Btn("Move the head", { a.tool("jog") }, icon = Icons.Move); Btn("Send a command", { a.tool("command") }, icon = Icons.Terminal) }
        Spacer(Modifier.height(Gap.m))
    }
}

/** A value now, what it should be, and how it went in the last minutes. */
@Composable
private fun Gauge(name: String, now: Int, goal: Int?, unit: String, past: List<Float>, lo: Float, hi: Float) {
    val c = Bench.colors
    Row(Modifier.fillMaxWidth().line(c.line, Side.Bottom).heightIn(min = 52.dp).padding(horizontal = Gap.l), verticalAlignment = Alignment.CenterVertically) {
        Txt(name, Modifier.width(74.dp), Bench.type.strong, c.ink2, 1)
        if (past.size > 1) Canvas(Modifier.weight(1f).height(28.dp).padding(end = Gap.l).semantics { contentDescription = "$name in the last 10 minutes" }) {
            fun y(v: Float) = size.height * (1 - ((v - lo) / (hi - lo)).coerceIn(0f, 1f))
            if (goal != null) drawRect(c.line, Offset(0f, y(goal.toFloat())), Size(size.width, hair()))
            val p = Path(); past.forEachIndexed { i, v -> val x = size.width * i / (past.size - 1); if (i == 0) p.moveTo(x, y(v)) else p.lineTo(x, y(v)) }
            drawPath(p, c.ink2, style = Stroke(1.5.dp.toPx(), join = StrokeJoin.Round))
        } else Spacer(Modifier.weight(1f))
        Txt(if (goal != null) numbers("$now" to "of $goal $unit") else numbers("$now" to unit), style = Bench.type.read, lines = 1)
    }
}

/** The picture of the printer's camera. In the pretend engine it is the scene from low down, a little dark. */
@Composable
private fun CameraPicture(s: UiState, run: Running, modifier: Modifier) {
    val c = Bench.colors
    var size by remember { mutableStateOf(IntSize.Zero) }
    Box(modifier.background(c.field, Corner.control).border(Bench.outline, c.line, Corner.control).padding(1.dp).onSizeChanged { size = it }) {
        val i = s.items.firstOrNull()
        if (size.width > 10 && i != null) LocalPlatform.current.scene.View(
            SceneSpec(Eye(P3(i.x + 6f, i.y, 15f), 215f, 30f, 17f, 32f), Rect(0f, 0f, size.width.toFloat(), size.height.toFloat()), listOf(ScenePart(i.shape, i.x, i.y, 0f, i.turn, s.material.color, supports = i.supports)), s.printer.size.x to s.printer.size.y, false, s.corner, s.count, look = SceneLook.Solid, cut = run.layer * 0.2f), c, Bench.dark, Modifier.fillMaxSize())
        Row(Modifier.align(Alignment.TopStart).padding(Gap.s).background(c.panel, Corner.control).padding(horizontal = 7.dp, vertical = 3.dp), verticalAlignment = Alignment.CenterVertically) { Ico(Icons.Camera, size = 14.dp, color = c.ink2); Spacer(Modifier.width(5.dp)); Txt("Live", style = Bench.type.small, color = c.ink2) }
        Box(Modifier.align(Alignment.BottomEnd)) { IconBtn(Icons.Fit, "Larger", {}) }
    }
}
