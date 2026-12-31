package bench.parts

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import bench.icons.Ico
import bench.icons.Icons
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Gap
import bench.theme.Side
import bench.theme.line

/** One kind of line in the print: its color, how long it takes, how much it needs. */
@Immutable
class LineKind(val id: String, val name: String, val color: Color, val minutes: Float, val grams: Float?, val shown: Boolean = true)

/** What the time goes into, as one bar: parts in the order they lie in a print, a hair of air between them. */
@Composable
fun ShareBar(kinds: List<LineKind>, modifier: Modifier = Modifier, height: Dp = 8.dp) {
    val total = kinds.sumOf { it.minutes.toDouble() }.toFloat().coerceAtLeast(0.001f)
    Row(modifier.fillMaxWidth().height(height).semantics { contentDescription = "Time by line: " + kinds.filter { it.minutes > 0 }.joinToString { "${it.name} ${(it.minutes / total * 100).toInt()} %" } }, Arrangement.spacedBy(2.dp)) {
        for (k in kinds) if (k.minutes / total >= 0.004f) Box(Modifier.weight(k.minutes / total).fillMaxHeight().background(k.color, Corner.mark))
    }
}

/** The legend: a line kind with its numbers in columns. Pressing it hides or shows those lines. */
@Composable
fun LegendRow(k: LineKind, total: Float, onToggle: () -> Unit, modifier: Modifier = Modifier, grams: Boolean = false, height: Dp = 36.dp) {
    val c = Bench.colors
    Row(
        modifier.fillMaxWidth().press(onToggle, shape = RectangleShape).heightIn(min = height).semantics { stateDescription = if (k.shown) "Shown" else "Hidden" }.padding(start = Gap.l, end = Gap.m),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(12.dp).background(if (k.shown) k.color else Color.Transparent, Corner.mark).drawBehind { if (!k.shown) drawRect(k.color, style = androidx.compose.ui.graphics.drawscope.Stroke(1.25.dp.toPx())) })
        Spacer(Modifier.width(10.dp))
        Txt(k.name, Modifier.weight(1f), Bench.type.body, if (k.shown) c.ink else c.ink3, 1)
        val m = k.minutes
        val (n, u) = if (m <= 0f) "–" to "" else if (m < 1f) "${(m * 60).toInt()}" to "s" else if (m < 60) "${m.toInt()}" to "min" else "${(m / 60).toInt()}:${(m % 60).toInt().toString().padStart(2, '0')}" to "h"
        Num(n, u, Modifier.width(66.dp), Bench.type.strong, if (k.shown) c.ink else c.ink3, align = TextAlign.End)
        Num(if (m <= 0f) "–" else if (m / total < 0.01f) "<1" else "${(m / total * 100).toInt()}", if (m <= 0f) "" else "%", Modifier.width(52.dp), Bench.type.strong, c.ink2, align = TextAlign.End)
        if (grams) Num(k.grams?.let { g -> if (g < 10) "${(g * 10).toInt() / 10}.${(g * 10).toInt() % 10}" else "${g.toInt()}" } ?: "–", if (k.grams != null) "g" else "", Modifier.width(58.dp), Bench.type.strong, c.ink2, align = TextAlign.End)
    }
}

/** A scale of values: from low to high in one sweep of color that also gets lighter all the way. */
@Composable
fun RampLegend(from: String, to: String, unit: String, modifier: Modifier = Modifier, colors: List<Color> = emptyList()) {
    val c = Bench.colors
    Column(modifier) {
        Row(Modifier.fillMaxWidth().height(10.dp)) { for (x in colors.ifEmpty { listOf(c.ramp0, c.ramp1, c.ramp2, c.ramp3, c.ramp4, c.ramp5) }) Box(Modifier.weight(1f).fillMaxHeight().background(x)) }
        Row(Modifier.fillMaxWidth().padding(top = 4.dp)) { Num(from, unit, Modifier.weight(1f), Bench.type.small); Num(to, unit, style = Bench.type.small) }
    }
}

/** One thing that was done to a design. Everything after the marker is rolled back and shown faint. */
@Immutable
class HistoryItem(val id: String, val name: String, val icon: ImageVector, val value: AnnotatedString? = null, val depth: Int = 0, val problem: String? = null, val off: Boolean = false)

/** The history of a design: change any step, drag the marker to look at an earlier state. */
@Composable
fun HistoryList(items: List<HistoryItem>, selected: String?, onSelect: (String) -> Unit, modifier: Modifier = Modifier, marker: Int = items.size, row: Dp = 40.dp) {
    val c = Bench.colors
    Column(modifier) {
        items.forEachIndexed { i, h ->
            if (i == marker) RollMarker()
            val on = h.id == selected; val gone = i >= marker || h.off
            Row(
                Modifier.fillMaxWidth().press({ onSelect(h.id) }, selected = on, fill = if (on) c.mainSoft else Color.Transparent, shape = RectangleShape).mark(on, c.signal, Side.Start, 3.dp).heightIn(min = row)
                    .drawBehind { if (h.depth > 0) drawRect(c.line, Offset(if (layoutDirection == androidx.compose.ui.unit.LayoutDirection.Ltr) 27.dp.toPx() else size.width - 27.dp.toPx(), 0f), Size(1.dp.toPx(), size.height)) }
                    .padding(start = Gap.l + 22.dp * h.depth, end = Gap.m),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Ico(h.icon, size = 20.dp, color = if (gone) c.inkOff else if (on) c.ink else c.ink2)
                Spacer(Modifier.width(10.dp))
                Txt(h.name, Modifier.weight(1f), Bench.type.strong, if (gone) c.ink3 else c.ink, 1)
                if (h.problem != null) { Ico(Icons.Warn, size = 16.dp, color = c.warn, label = h.problem); Spacer(Modifier.width(Gap.s)) }
                if (h.value != null) Txt(h.value, style = Bench.type.strong, color = if (gone) c.ink3 else c.ink2, lines = 1)
            }
        }
        if (marker == items.size) RollMarker()
    }
}

@Composable
private fun RollMarker() = Row(Modifier.fillMaxWidth().height(12.dp).semantics { contentDescription = "The design is shown up to here" }, verticalAlignment = Alignment.CenterVertically) {
    val c = Bench.colors
    Box(Modifier.weight(1f).height(2.dp).background(c.signal)); Box(Modifier.size(28.dp, 8.dp).background(c.signal, Corner.mark)); Box(Modifier.width(Gap.l).height(2.dp).background(c.signal))
}

/** A table row for lists of printers, plugins, projects: columns that line up over all rows. */
@Composable
fun TableRow(onClick: (() -> Unit)?, modifier: Modifier = Modifier, on: Boolean = false, min: Dp = 56.dp, content: @Composable androidx.compose.foundation.layout.RowScope.() -> Unit) {
    val c = Bench.colors
    val base = modifier.fillMaxWidth().line(c.line, Side.Bottom)
    Row(
        (if (onClick != null) base.press(onClick, selected = if (on) true else null, fill = if (on) c.mainSoft else Color.Transparent, shape = RectangleShape) else base).mark(on, c.signal, Side.Start, 3.dp).heightIn(min = min).padding(horizontal = Gap.l),
        verticalAlignment = Alignment.CenterVertically, content = content,
    )
}
