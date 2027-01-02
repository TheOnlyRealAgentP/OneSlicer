package bench.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import bench.icons.Ico
import bench.icons.Icons
import bench.model.Actions
import bench.model.ColorBy
import bench.model.Mode
import bench.model.Sliced
import bench.model.UiState
import bench.model.number
import bench.parts.press
import bench.parts.Btn
import bench.parts.BtnKind
import bench.parts.Hair
import bench.parts.IconBtn
import bench.parts.LayerScale
import bench.parts.LegendRow
import bench.parts.LineKind
import bench.parts.Marks
import bench.parts.Menu
import bench.parts.MenuItem
import bench.parts.PanelHead
import bench.parts.Pick
import bench.parts.RampLegend
import bench.parts.Readout
import bench.parts.Scale
import bench.parts.SceneLines
import bench.parts.Section
import bench.parts.ShareBar
import bench.parts.Time
import bench.parts.Tool
import bench.parts.Txt
import bench.parts.Upright
import bench.parts.floating
import bench.parts.lessonTarget
import bench.parts.numbers
import bench.parts.onScene
import bench.scene.Eye
import bench.scene.P3
import bench.scene.SceneLook
import bench.scene.ScenePart
import bench.scene.SceneShade
import bench.scene.SceneSpec
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Frame
import bench.theme.Gap
import bench.theme.LocalLanes
import bench.theme.Side
import bench.theme.line

/** The eye of the preview: closer, a little from above, so that the open layer can be read. */
fun previewEye(s: UiState): Eye {
    val i = s.selected ?: s.items.firstOrNull()
    val at = if (i == null || s.items.size > 1) P3(s.printer.size.x / 2, s.printer.size.y / 2, 16f) else P3(i.x + 6f, i.y, i.size.z * 0.30f)
    return s.eye ?: Eye(at, if (s.items.size > 1) 560f else 380f, -26f, 34f)
}

/** What can be done at a layer, and what the lines are colored by. */
private fun previewTools(s: UiState): List<List<Tool>> = when (s.mode) {
    Mode.Easy -> emptyList()
    Mode.Intermediate -> listOf(listOf(Tool("pause", "Pause at", Icons.Pause), Tool("swap", "Material", Icons.Spool)), listOf(Tool("play", "Play", Icons.Play), Tool("moves", "Moves", Icons.Move), Tool("seams", "Seams", Icons.Seam)))
    Mode.Pro -> listOf(listOf(Tool("pause", "Pause at", Icons.Pause), Tool("swap", "Material", Icons.Spool), Tool("codeat", "Code at", Icons.Braces)), listOf(Tool("play", "Play", Icons.Play), Tool("moves", "Moves", Icons.Move), Tool("seams", "Seams", Icons.Seam), Tool("section", "Section", Icons.Cut)), listOf(Tool("measure", "Measure", Icons.Measure), Tool("code", "Code", Icons.Terminal)))
}

@Composable
fun PreviewStep(s: UiState, a: Actions) {
    val r = s.sliced
    val h = r?.layerHeight ?: 0.2f
    Stage(
        s, a, if (r == null) emptyList() else previewTools(s),
        { free, _ ->
            if (r == null) SceneSpec(plateEye(s), free, sceneParts(s), s.printer.size.x to s.printer.size.y, corner = s.corner, count = s.count)
            else SceneSpec(previewEye(s), free, s.items.filter { it.shown }.map { ScenePart(it.shape, it.x, it.y, 0f, it.turn, supports = it.supports) }, s.printer.size.x to s.printer.size.y, corner = s.corner, count = s.count, look = SceneLook.Lines, cut = r.height(s.layer), layer = h, shade = if (s.colorBy == ColorBy.Speed) SceneShade.Speed else SceneShade.Kind)
        },
        { MainFor(s, a, it) }, sheetPart = 0.36f, insetEnd = if (r != null) 74.dp else 0.dp, active = null,
        over = { spec, room -> if (r != null) PreviewMarks(s, a, r, spec, room) },
        panel = { if (r == null) NotSliced(s) else PreviewPanel(s, a, r) },
    )
}

@Composable
private fun BoxScope.PreviewMarks(s: UiState, a: Actions, r: Sliced, spec: SceneSpec, room: FreeRoom) {
    val c = Bench.colors
    val pad = 10.dp
    LayerScale(r.layers, r.layerHeight, s.layer, a::layer, top = r.height(s.layer), modifier = Modifier.at(room.right + pad, room.top + pad).width(60.dp).height((room.height - pad * 2).coerceAtLeast(120.dp)).lessonTarget("layers"), from = s.fromLayer, onFrom = if (s.mode == Mode.Pro) a::fromLayer else null, stops = r.pauses)
    // where the nozzle is: the end of the last line shown. Pro reads its speed, flow and heat there
    if (s.mode != Mode.Easy) s.needle?.let { n ->
        val at = n.at
        SceneLines(spec.camera) { line(at + P3(0f, 0f, 30f), at + P3(0f, 0f, 0.4f), c.sceneSelect, 2f); ring(at, 2.4f, 'z', c.sceneSelect, 2f) }
        if (s.mode == Mode.Pro) Column(Modifier.onScene(spec.camera.at(at + P3(0f, 0f, 30f)) + Offset(0f, -4f), 0.5f, 1f).floating(c.edge).padding(horizontal = 10.dp, vertical = 5.dp)) {
            Txt(n.name, style = Bench.type.small, lines = 1)
            Txt(numbers(*n.values.toTypedArray()), style = Bench.type.small, color = c.ink2, lines = 1)
        }
    }
    // the last line drawn, as a share of its layer
    if (s.mode != Mode.Easy && s.moves > 1 && room.width > 420.dp && room.height > 300.dp) Row(Modifier.at(room.left + pad, room.bottom - 58.dp).width(room.width - pad).height(48.dp).lessonTarget("moves"), verticalAlignment = Alignment.CenterVertically) {
        IconBtn(Icons.Play, "Play this layer", { a.move(-1f) })
        Column(Modifier.width(78.dp)) { Txt("Line", style = Bench.type.small, color = c.ink3); Txt(grouped((s.move * s.moves).toInt()), style = Bench.type.strong) }
        // marks at round numbers, about six of them with a number
        val step = generateSequence(1f) { it * 10 }.flatMap { listOf(it, it * 2, it * 5) }.first { s.moves / it <= 7 }
        Scale(s.move * s.moves, Marks(0f, kotlin.math.ceil(s.moves / step) * step, step / 5, 5) { v -> grouped(v.toInt()) }, { a.move((it / s.moves).coerceIn(0f, 1f)) }, "Line of the layer", Modifier.weight(1f), say = "Line ${number(s.move * s.moves, 0)} of ${s.moves}", height = 48.dp, snap = false)
    }
}

@Composable
private fun ColumnScope.NotSliced(s: UiState) {
    PanelHead("Preview", Modifier.line(Bench.colors.line, Side.Bottom))
    val low = LocalLanes.current.frame == Frame.Low
    if (s.slicing != null) Column(Modifier.verticalScroll(rememberScrollState()).padding(if (low) Gap.m else Gap.l)) {
        Txt(numbers("${s.slicing}" to "%"), style = Bench.type.large); Txt(s.slicingText, Modifier.padding(top = Gap.xs), color = Bench.colors.ink2)
        Spacer(Modifier.height(Gap.l))
        for ((n, name) in listOf(18 to "Cutting into layers", 32 to "Walls", 60 to "Infill and surfaces", 84 to "Supports", 100 to "Print file")) Row(Modifier.heightIn(min = if (low) 26.dp else 32.dp), verticalAlignment = Alignment.CenterVertically) {
            val done = s.slicing >= n; val now = !done && s.slicing >= n - 28
            bench.icons.Ico(if (done) Icons.Check else Icons.Right, size = 16.dp, color = if (done) Bench.colors.ink3 else if (now) Bench.colors.signal else Bench.colors.inkOff); Spacer(Modifier.width(Gap.s)); Txt(name, style = Bench.type.strong, color = if (done || now) Bench.colors.ink else Bench.colors.ink3)
        }
    } else bench.parts.Empty(Icons.Slice, "Not sliced yet", "Slicing turns the model into layers and says how long it takes.")
}

@Composable
fun ColumnScope.PreviewPanel(s: UiState, a: Actions, r: Sliced) {
    val c = Bench.colors
    val lanes = LocalLanes.current
    val pro = s.mode == Mode.Pro
    val tight = lanes.sheet || lanes.frame == Frame.Low
    if (!tight) PanelHead("Preview", Modifier.line(c.line, Side.Bottom)) { IconBtn(Icons.Download, "Export G-code file", { a.save("print") }); if (s.mode != Mode.Easy) IconBtn(Icons.Share, "Share the G-code file", { a.save("shareprint") }) }
    Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
        // the numbers one wants to know
        Column(Modifier.fillMaxWidth().line(c.line, Side.Bottom).padding(horizontal = Gap.l, vertical = if (tight) Gap.s else Gap.m).lessonTarget("time")) {
            Time(r.minutes, style = if (tight) Bench.type.read else Bench.type.large)
            Row(Modifier.fillMaxWidth().padding(top = if (tight) 0.dp else Gap.s), Arrangement.SpaceBetween, Alignment.CenterVertically) {
                Readout(beside("Material", bench.model.Units.ounces(r.grams)), numbers(number(r.grams, 1) to "g"), Modifier.weight(1f)); Upright(28.dp); Spacer(Modifier.width(Gap.m))
                Readout(beside("Length", bench.model.Units.feet(r.meters)), numbers(number(r.meters, 2) to "m"), Modifier.weight(1f)); Upright(28.dp); Spacer(Modifier.width(Gap.m))
                Row(Modifier.weight(1f).press({ a.page(bench.model.Page.Cost) }, label = "What it costs: ${s.cost?.line.orEmpty()}"), verticalAlignment = Alignment.CenterVertically) { Readout("Cost", numbers((s.cost?.line ?: "–") to ""), Modifier.weight(1f)); Ico(Icons.Right, size = 16.dp, color = c.ink3) }
            }
        }
        if (s.stale) bench.parts.Notice(bench.parts.Tone.Info, "The settings have changed", Modifier.padding(horizontal = Gap.m).padding(top = Gap.m), "You still see the print as it was sliced before.", listOf(bench.parts.Fix("Slice again", true, Icons.Slice) { a.slice() }))
        Notices(s, a)
        var open by remember { mutableStateOf(false) }
        val kinds = if (s.mode == Mode.Easy) families(r.kinds, c.ink3) else r.kinds
        Row(Modifier.fillMaxWidth().padding(start = Gap.l, end = Gap.m, top = Gap.s), verticalAlignment = Alignment.CenterVertically) {
            Section(if (s.mode == Mode.Easy) "What the time goes into" else "Colors", Modifier.weight(1f))
            if (s.mode != Mode.Easy) Box { Pick(s.colorBy.title, { open = true }, Modifier.width(170.dp), "Colors"); Menu(open, { open = false }, ColorBy.entries.map { MenuItem(it.title, on = it == s.colorBy) { a.colorBy(it) } }) }
        }
        if (s.colorBy != ColorBy.Kind) RampLegend(s.ramp?.from ?: "–", s.ramp?.to ?: "–", s.ramp?.unit ?: "", colors = s.ramp?.colors.orEmpty(), modifier = Modifier.padding(horizontal = Gap.l, vertical = Gap.m))
        else ShareBar(kinds.filter { it.shown }, Modifier.padding(horizontal = Gap.l).padding(top = Gap.s, bottom = Gap.s))
        val total = r.kinds.sumOf { it.minutes.toDouble() }.toFloat()
        if (pro && !tight) Row(Modifier.fillMaxWidth().padding(start = Gap.l, end = Gap.m), verticalAlignment = Alignment.CenterVertically) {
            Spacer(Modifier.weight(1f)); for ((n, w) in listOf("Time" to 66, "" to 52, "Material" to 58)) Txt(n, Modifier.width(w.dp), Bench.type.small, c.ink3, 1, TextAlign.End)
        }
        for (k in kinds) LegendRow(k, total, { a.showKind(k.id) }, grams = pro, height = if (pro) 34.dp else 40.dp)
        if (pro && s.code.isNotEmpty() && !tight) CodeWindow(s)
        Spacer(Modifier.height(Gap.m))
    }
}

/** Easy shows five families instead of fourteen kinds. */
fun families(k: List<LineKind>, other: Color): List<LineKind> {
    fun sum(id: String, name: String, color: Color, vararg ids: String) = k.filter { it.id in ids }.let { l -> LineKind(id, name, color, l.sumOf { it.minutes.toDouble() }.toFloat(), l.sumOf { (it.grams ?: 0f).toDouble() }.toFloat(), l.any { it.shown }) }
    fun c(id: String) = k.firstOrNull { it.id == id }?.color ?: other
    val known = listOf("bottom", "innerbridge", "supporttransition", "outer", "inner", "gap", "solid", "top", "ironing", "infill", "support", "supportface")
    return listOf(sum("walls", "Walls", c("inner"), "outer", "inner", "gap", "overhang"), sum("surfaces", "Top and bottom", c("solid"), "solid", "top", "bottom", "ironing", "bridge", "innerbridge"), sum("infill", "Infill", c("infill"), "infill"), sum("supports", "Supports", c("support"), "support", "supportface", "supporttransition"), sum("other", "Everything else", other, *k.map { it.id }.filter { it !in known && it != "overhang" && it != "bridge" }.toTypedArray())).filter { it.minutes > 0 }
}

/** The print file around the line that is shown. */
@Composable
private fun CodeWindow(s: UiState) {
    val c = Bench.colors
    Hair(Modifier.padding(top = Gap.s))
    Section("Print code", Modifier.padding(start = Gap.l, top = Gap.m, bottom = Gap.xs))
    Column(Modifier.padding(horizontal = Gap.m).fillMaxWidth().background(c.field, Corner.control).border(Bench.outline, c.line, Corner.control).padding(vertical = 6.dp)) {
        s.code.forEachIndexed { i, l ->
            val now = i == s.code.size / 2
            Row(Modifier.fillMaxWidth().background(if (now) c.mainSoft else Color.Transparent).padding(horizontal = 8.dp)) {
                Txt("${48213 + i}", Modifier.width(50.dp), Bench.type.code, c.ink3, 1); Txt(l, Modifier.weight(1f), Bench.type.code, if (now) c.ink else c.ink2, 1)
            }
        }
    }
    Btn("Open the whole file", {}, Modifier.padding(horizontal = Gap.xs), kind = BtnKind.Quiet, icon = Icons.Terminal)
}

/** "Material, 0.51 oz": in the inch setting what a spool says in grams also stands there in ounces, small */
internal fun beside(name: String, other: String?): String = if (other == null) name else "$name, $other"
