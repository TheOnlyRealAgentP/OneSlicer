package bench.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import bench.icons.Ico
import bench.icons.Icons
import bench.model.Actions
import bench.model.ColorHint
import bench.model.Colors
import bench.model.Mode
import bench.model.UiState
import bench.model.Units
import bench.model.number
import bench.parts.Btn
import bench.parts.BtnKind
import bench.parts.Check
import bench.parts.Hair
import bench.parts.FilamentSquare
import bench.parts.FormField
import bench.parts.IconBtn
import bench.parts.MainAction
import bench.parts.Marks
import bench.parts.PanelHead
import bench.parts.Scale
import bench.parts.SwitchRow
import bench.parts.Txt
import bench.parts.lessonTarget
import bench.parts.mark
import bench.parts.press
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Gap
import bench.theme.Side
import bench.theme.line

/** The filaments: the one with the frame is what the next touch gives. */
@Composable
private fun Chips(x: Colors, a: Actions) = Row(Modifier.fillMaxWidth().line(Bench.colors.line, Side.Bottom).horizontalScroll(rememberScrollState()).padding(horizontal = Gap.l, vertical = Gap.m).lessonTarget("color-chips"), Arrangement.spacedBy(Gap.s), Alignment.CenterVertically) {
    val c = Bench.colors
    for (f in x.chips) { val on = f.slot == x.slot
        Box(Modifier.press({ a.colors("slot", "${f.slot}") }, label = "Filament ${f.slot}, ${f.name}", role = Role.RadioButton, selected = on, edge = if (on) c.signal else Color.Transparent, edgeWidth = 2.dp).padding(4.dp)) { FilamentSquare(f.color, f.slot, 40.dp) } }
    IconBtn(Icons.Plus, "One more filament", { a.filament("add", 0) })
}

private val EASY = listOf(Triple("section", "Section", Icons.Surface), Triple("height", "Height", Icons.Layers), Triple("letters", "Letters", Icons.Text), Triple("part", "Whole part", Icons.Box))

@Composable
private fun Tools(x: Colors, a: Actions) = Row(Modifier.fillMaxWidth().padding(start = Gap.l, end = Gap.l, top = Gap.m).border(Bench.outline, Bench.colors.edge, Corner.control).background(Bench.colors.field, Corner.control)) {
    val c = Bench.colors
    for ((id, name, icon) in EASY) if (id != "letters" || x.letters) { val on = id == x.tool
        Column(Modifier.weight(1f).press({ a.colors("tool", id) }, label = name, role = Role.Tab, selected = on, fill = if (on) c.raised else Color.Transparent, shape = RectangleShape).mark(on, c.signal).heightIn(min = 56.dp).padding(vertical = 7.dp, horizontal = 2.dp), Arrangement.Center, Alignment.CenterHorizontally) {
            Ico(icon, size = 22.dp, color = if (on) c.ink else c.ink2); Txt(name, style = Bench.type.note, color = if (on) c.ink else c.ink2, lines = 1, align = TextAlign.Center)
        } }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Hint(h: ColorHint, a: Actions) {
    val c = Bench.colors
    Row(Modifier.fillMaxWidth().padding(start = Gap.l, end = Gap.l, top = Gap.m).background(c.field, Corner.control).border(Bench.outline, c.line, Corner.control).padding(horizontal = Gap.m, vertical = 10.dp)) {
        Ico(Icons.Info, size = 20.dp, color = c.info); Spacer(Modifier.width(10.dp))
        Column(Modifier.weight(1f)) { Txt(h.title, style = Bench.type.strong); Txt(h.text, style = Bench.type.note, color = c.ink2); FlowRow(Modifier.padding(top = Gap.s)) { Btn(h.button, { a.colors("hint", h.act) }) } }
    }
}

/** a mark on a scale of millimeters, in the unit that is set */
private fun inUnit(mm: Float, digits: Int, fine: Boolean = false) = if (Units.inches) number(mm / 25.4f, if (fine) 2 else 1) else number(mm, digits)

@Composable
private fun Named(name: String, value: String) = Row(Modifier.fillMaxWidth().padding(start = Gap.l, end = Gap.l, top = Gap.m, bottom = 6.dp), verticalAlignment = Alignment.CenterVertically) { Txt(name, Modifier.weight(1f), Bench.type.strong); Txt(value, style = Bench.type.note, color = Bench.colors.ink2, lines = 1) }

/** Colors beside the part (or below it, on a phone). */
@Composable
fun ColumnScope.ColorsPanel(s: UiState, a: Actions) {
    val x = s.colors ?: return; val c = Bench.colors; val easy = s.mode == Mode.Easy
    PanelHead("Colors", Modifier.line(c.line, Side.Bottom)) { IconBtn(Icons.Undo, "One step back", { a.colors("undo") }, enabled = x.canUndo); Btn("Done", { a.colors("done") }, kind = BtnKind.Quiet) }
    Chips(x, a)
    if (x.missing.isNotEmpty()) Txt(x.missing, Modifier.fillMaxWidth().line(c.line, Side.Bottom).padding(horizontal = Gap.l, vertical = 6.dp), Bench.type.note, c.ink2)
    if (x.listed) Listed(x, a) else Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
        Tools(x, a)
        when (x.tool) {
            "section" -> {
                Txt(if (x.busy) "Looking for the edges of the part." else "Touch the part. What lights up takes the color with the frame.", Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.m), Bench.type.note, c.ink2)
                Named("Edge angle", x.angleSaid)
                Scale(x.angle, Marks(5f, 80f, 1f, 15) { when { it < 6f -> "soft edges too"; it > 79f -> "sharp ones only"; else -> "" } }, { a.colors("angle", "$it") }, "Edge angle", Modifier.padding(horizontal = Gap.l), say = "${x.angle.toInt()} degrees")
                Txt(x.edges + if (x.here.isNotEmpty()) "\n" + x.here else "", Modifier.padding(start = Gap.l, end = Gap.l, top = 6.dp), Bench.type.note, c.ink2)
                x.more?.let { Hint(it, a) }
                if (!easy) SwitchRow("Only what looks up", x.upOnly, { a.colors("top") }, Modifier.padding(top = Gap.s), "The filament changes in the few layers below, not down the sides")
            }
            "height" -> {
                Txt("Touch the part where the color begins, or move the scale. From there up all of it takes the color with the frame.", Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.m), Bench.type.note, c.ink2)
                Named("From", Units.said(x.from.toDouble(), 1))
                val step = generateSequence(1f) { it * 10 }.flatMap { listOf(it, it * 2, it * 5) }.first { x.top / it <= 8 }
                Scale(x.from, Marks(0f, kotlin.math.ceil(x.top / step) * step, x.layer, maxOf(1, (step / x.layer).toInt())) { v -> inUnit(v, if (step < 1) 1 else 0, fine = step < 5) }, { a.colors("from", "$it") }, "Height", Modifier.padding(horizontal = Gap.l), say = Units.said(x.from.toDouble(), 1))
                Row(Modifier.padding(start = Gap.l, top = Gap.m)) { Btn("Color from here up", { a.colors("height", "${x.from}") }, icon = Icons.Layers, enabled = x.from > 0f) }
            }
            "letters" -> {
                Txt("Type a word, then touch the part where it goes. It lies flush in the surface, in the color with the frame.", Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.m), Bench.type.note, c.ink2)
                FormField(x.word, "Word", { a.colors("word", it) }, Modifier.fillMaxWidth().padding(start = Gap.l, end = Gap.l, top = Gap.m), hint = "A word or a number")
                Named("Size", Units.said(x.size.toDouble(), 1))
                Scale(x.size, Marks(5f, 50f, 1f, 5) { inUnit(it, 0) }, { a.colors("size", "$it") }, "Size of the letters", Modifier.padding(horizontal = Gap.l), say = Units.said(x.size.toDouble(), 1))
            }
            "part" -> {
                Txt("All of the part is printed with this filament. What you painted stays.", Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.m), Bench.type.note, c.ink2)
                Row(Modifier.padding(start = Gap.l, top = Gap.m)) { Btn("Color the whole part", { a.colors("part") }, icon = Icons.Box) }
            }
            else -> {}
        }
        x.hint?.let { Hint(it, a) }
        FlowButtons(x, !easy, a)
        Spacer(Modifier.width(Gap.m))
    }
    // what it costs, always in sight; only the list needs the room on a phone
    if (!x.listed) Row(Modifier.fillMaxWidth().background(c.frame).line(c.line, Side.Top).padding(horizontal = Gap.l, vertical = 10.dp).lessonTarget("color-cost"), verticalAlignment = Alignment.CenterVertically) {
        Ico(Icons.Coins, size = 22.dp, color = c.ink2); Spacer(Modifier.width(Gap.m)); Column(Modifier.weight(1f)) { Txt(x.cost, style = Bench.type.strong, lines = 1); Txt(x.costNote, style = Bench.type.note, color = c.ink2, lines = 2) }
        if (x.cost.contains("change") && !x.cost.startsWith("No")) Btn("Old color", { a.colors("old") }, kind = BtnKind.Quiet)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun FlowButtons(x: Colors, brush: Boolean, a: Actions) = FlowRow(Modifier.fillMaxWidth().padding(Gap.l), Arrangement.spacedBy(Gap.s), Arrangement.spacedBy(6.dp)) {
    Btn("Show all sections", { a.colors("list") }, icon = Icons.Faces, enabled = x.rows.isNotEmpty())
    Btn("Take the color off", { a.colors("clear") }, icon = Icons.Trash, enabled = x.painted)
    if (brush) Btn("Brush", { a.colors("brush") }, icon = Icons.Brush)
}

/** All sections with their sizes; several can be chosen together. */
@Composable
private fun ColumnScope.Listed(x: Colors, a: Actions) {
    val c = Bench.colors
    Row(Modifier.fillMaxWidth().line(c.line, Side.Bottom).heightIn(min = 48.dp).padding(start = Gap.l, end = Gap.xs), verticalAlignment = Alignment.CenterVertically) { Txt(x.count, Modifier.weight(1f), Bench.type.strong); Btn("All that look alike", { a.colors("alike") }, kind = BtnKind.Quiet, enabled = x.picked > 0) }
    LazyColumn(Modifier.weight(1f).fillMaxWidth()) {
        items(x.rows, key = { it.n }) { r ->
            Row(Modifier.fillMaxWidth().press({ a.colors("pick", "${r.n}") }, label = "${r.name}. ${r.note}${if (r.slot > 0) ". Filament ${r.slot}" else ""}", role = Role.Checkbox, selected = r.picked, fill = if (r.picked) c.mainSoft else Color.Transparent, shape = RectangleShape).line(c.line, Side.Bottom).mark(r.picked, c.signal, Side.Start, 3.dp).heightIn(min = 52.dp).padding(horizontal = Gap.l, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                FilamentSquare(r.color ?: c.field, r.slot, 26.dp); Spacer(Modifier.width(Gap.m)); Column(Modifier.weight(1f)) { Txt(r.name, style = Bench.type.strong, lines = 1); Txt(r.note, style = Bench.type.note, color = c.ink2, lines = 1) }; Check(r.picked)
            }
        }
    }
    Hair()
    Row(Modifier.fillMaxWidth().padding(Gap.m), Arrangement.spacedBy(Gap.s), Alignment.CenterVertically) { Btn("Back", { a.colors("list") }); MainAction(x.go, { a.colors("go") }, Modifier.weight(1f), enabled = x.picked > 0, height = 44.dp) }
}
