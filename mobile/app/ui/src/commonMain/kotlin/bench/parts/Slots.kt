package bench.parts

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitHorizontalTouchSlopOrCancellation
import androidx.compose.foundation.gestures.drag
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Gap
import kotlin.math.sqrt

// A circle is always a spool in the printer, a square always a filament of the project. Each says in words what it shows, too.

/** What is known about a slot. */
enum class Hang { Loaded, Empty, Unknown }

/** A spool from the side: the flange, the hub, and between them as much filament as is left. */
@Composable
fun SpoolDisc(color: Color, share: Float, size: Dp, modifier: Modifier = Modifier) = SlotDisc(listOf(color), share, Hang.Loaded, size, modifier)

/** A slot of a filament unit: its spool, with every color it has; a dashed ring when it is empty; a question mark when nobody knows. */
@Composable
fun SlotDisc(colors: List<Color>, share: Float, hang: Hang, size: Dp, modifier: Modifier = Modifier) {
    val c = Bench.colors
    Box(modifier.size(size), Alignment.Center) {
        Canvas(Modifier.size(size)) { spool(colors, share, hang, Offset(this.size.width / 2, this.size.height / 2), this.size.width / 2 - 1.dp.toPx(), c.field, c.panel, c.edge) }
        if (hang == Hang.Unknown) Txt("?", style = Bench.type.strong, color = c.ink2)
    }
}

private fun DrawScope.spool(colors: List<Color>, share: Float, hang: Hang, o: Offset, r: Float, field: Color, panel: Color, edge: Color) {
    val thin = 1.dp.toPx()
    if (hang != Hang.Loaded) {
        val dash = if (hang == Hang.Empty) PathEffect.dashPathEffect(floatArrayOf(4.dp.toPx(), 3.dp.toPx())) else null
        return drawCircle(edge, r, o, style = Stroke(1.5.dp.toPx(), pathEffect = dash))
    }
    val hub = r * 0.3f
    drawCircle(field, r, o); drawCircle(edge, r, o, style = Stroke(thin))
    // the area of the ring is what is left, as on a real one; the last grams keep enough of it to see the color
    val out = r * 0.9f; val least = r * 0.56f; val full = sqrt(least * least + share.coerceIn(0f, 1f) * (out * out - least * least))
    if (share > 0.004f && colors.isNotEmpty()) {
        if (colors.size == 1) drawCircle(colors[0], full, o)
        else colors.forEachIndexed { i, x -> val part = 360f / colors.size; drawArc(x, -90f + i * part, part, true, Offset(o.x - full, o.y - full), Size(full * 2, full * 2)) }
        drawCircle(edge, full, o, style = Stroke(thin))
    }
    drawCircle(panel, hub, o); drawCircle(edge, hub, o, style = Stroke(thin))
}

/** A filament of the project: its color with its number (0: none). */
@Composable
fun FilamentSquare(color: Color, number: Int, size: Dp = 32.dp, modifier: Modifier = Modifier) = Box(modifier.size(size).background(color, Corner.mark).border(1.dp, Bench.colors.edge, Corner.mark), Alignment.Center) {
    if (number > 0) Txt("$number", style = if (size < 30.dp) Bench.type.small else Bench.type.strong, color = if (color.luminance() > 0.35f) Color.Black else Color.White, lines = 1)
}

/** How a filament unit looks. */
enum class UnitLook { None, Box, Arms, Single, Tools }

/** A line drawing of a filament unit with [slots] places; no maker's picture, the same hand as everything else. */
@Composable
fun UnitDrawing(look: UnitLook, slots: Int, modifier: Modifier = Modifier, color: Color = Bench.colors.ink) {
    val fill = Bench.colors.field
    Canvas(modifier) {
        val w = size.width; val h = size.height; val line = Stroke(1.5.dp.toPx(), cap = StrokeCap.Round); val n = slots.coerceIn(1, 8)
        fun disc(x: Float, y: Float, r: Float) { drawCircle(color, r, Offset(x, y), style = line); drawCircle(color, r * 0.3f, Offset(x, y), style = line) }
        when (look) {
            UnitLook.None -> { val r = minOf(w, h) * 0.3f; disc(w / 2, h * 0.42f, r); drawLine(color, Offset(w / 2, h * 0.42f + r * 0.3f), Offset(w / 2, h * 0.92f), line.width); drawLine(color, Offset(w / 2 - r * 0.7f, h * 0.92f), Offset(w / 2 + r * 0.7f, h * 0.92f), line.width) }
            UnitLook.Box, UnitLook.Single -> {
                val k = if (look == UnitLook.Single) 1 else n; val r = minOf(h * 0.25f, w * 0.8f / k / 2.5f); val bw = minOf(w * 0.94f, r * 2.5f * k + r); val bh = r * 3.1f
                val a = Offset((w - bw) / 2, (h - bh) / 2)
                drawRoundRect(fill, a, Size(bw, bh), androidx.compose.ui.geometry.CornerRadius(r * 0.5f)); drawRoundRect(color, a, Size(bw, bh), androidx.compose.ui.geometry.CornerRadius(r * 0.5f), style = line)
                for (i in 0 until k) disc(w / 2 + (i - (k - 1) / 2f) * r * 2.5f, h / 2, r)
            }
            UnitLook.Arms -> {
                val r = minOf(h * 0.22f, w * 0.9f / n / 2.4f); val y = h * 0.36f; val foot = h * 0.84f; val half = (n - 1) / 2f * r * 2.4f
                for (i in 0 until n) { val x = w / 2 + (i - (n - 1) / 2f) * r * 2.4f; disc(x, y, r); drawLine(color, Offset(x, y + r * 0.3f), Offset(x, foot), line.width) }
                drawLine(color, Offset(w / 2 - half - r * 0.6f, foot), Offset(w / 2 + half + r * 0.6f, foot), line.width)
            }
            UnitLook.Tools -> {
                val b = minOf(w * 0.92f / n / 1.35f, h * 0.36f); val y = h * 0.24f; val half = (n - 1) / 2f * b * 1.35f
                drawLine(color, Offset(w / 2 - half - b * 0.7f, y), Offset(w / 2 + half + b * 0.7f, y), line.width)
                for (i in 0 until n) {
                    val x = w / 2 + (i - (n - 1) / 2f) * b * 1.35f
                    drawRect(color, Offset(x - b / 2, y), Size(b, b * 0.95f), style = line)
                    val p = Path().apply { moveTo(x - b * 0.3f, y + b * 0.95f); lineTo(x - b * 0.09f, y + b * 1.35f); lineTo(x + b * 0.09f, y + b * 1.35f); lineTo(x + b * 0.3f, y + b * 0.95f) }
                    drawPath(p, color, style = line)
                }
            }
        }
    }
}

/** A filament of the plate in the picture below. [wrong]: something is said about it */
@Immutable data class JoinWant(val number: Int, val color: Color, val title: String, val note: String, val wrong: Boolean = false)

/** A slot in the picture below. [label] is what is written at the printer, [name] how it is called in a sentence */
@Immutable data class JoinPlace(val id: String, val label: String, val name: String, val colors: List<Color>, val share: Float, val hang: Hang, val title: String, val note: String)

/**
 * The filaments of the plate on the left, the slots of the printer on the right, and a line for each pair. A filament is joined with another slot by
 * dragging it there, or by touching first the one and then the other. [chosen]: for each filament the id of its slot. [plate]: a picture of what is
 * printed, for the room below the filaments when there are more slots than filaments.
 */
@Composable
fun JoinPicture(wants: List<JoinWant>, places: List<JoinPlace>, chosen: List<String?>, join: (Int, String) -> Unit, modifier: Modifier = Modifier, fixed: Boolean = false, plate: androidx.compose.ui.graphics.ImageBitmap? = null) {
    val c = Bench.colors
    var picked by remember(wants.size, places.size) { mutableStateOf<Int?>(null) }
    var drag by remember { mutableStateOf<Pair<Int, Offset>?>(null) }
    val step = 56.dp; val cell = 50.dp
    BoxWithConstraints(modifier.fillMaxWidth()) {
        val middle = if (maxWidth < 420.dp) 44.dp else 96.dp
        val side = (maxWidth - middle) / 2
        val rows = maxOf(wants.size, places.size)
        val over = drag?.let { (_, at) -> with(androidx.compose.ui.platform.LocalDensity.current) { if (at.x < side.toPx()) null else (at.y / step.toPx()).toInt().takeIf { it in places.indices } } }
        val joinNow by rememberUpdatedState(join)
        Box(Modifier.fillMaxWidth().height(step * rows)) {
            if (plate != null && rows - wants.size >= 2) androidx.compose.foundation.Image(plate, null, Modifier.padding(top = step * wants.size).width(side).height(step * (rows - wants.size) - 6.dp), contentScale = androidx.compose.ui.layout.ContentScale.Fit)
            wants.forEachIndexed { i, w ->
                val to = places.firstOrNull { it.id == chosen.getOrNull(i) }
                val on = picked == i || drag?.first == i
                Row(Modifier.padding(top = step * i).width(side).height(cell).clip(Corner.control).background(if (on) c.mainSoft else c.panel).border(if (on) 2.dp else 1.dp, if (on) c.signal else if (w.wrong) c.warn else c.line, Corner.control)
                    .then(if (fixed) Modifier else Modifier.pointerInput(i, places.size) {
                        awaitEachGesture {
                            // up and down still moves the page; sideways takes the filament along
                            val down = awaitFirstDown(requireUnconsumed = false)
                            val start = awaitHorizontalTouchSlopOrCancellation(down.id) { change, _ -> change.consume() } ?: return@awaitEachGesture
                            fun at(p: Offset) = Offset(p.x, p.y + step.toPx() * i)
                            drag = i to at(start.position)
                            val whole = drag(start.id) { change -> drag = i to at(change.position); change.consume() }
                            val end = drag?.second
                            if (whole && end != null && end.x >= side.toPx()) places.getOrNull((end.y / step.toPx()).toInt())?.let { joinNow(i, it.id) }
                            drag = null; picked = null
                        }
                    }.clickable { picked = if (picked == i) null else i })
                    .semantics(mergeDescendants = true) { role = Role.Button; selected = picked == i; contentDescription = "Filament ${w.number}, ${w.title}, ${w.note}. " + (if (to == null) "No slot chosen" else "Comes from ${to.name}") }
                    .padding(start = Gap.s, end = Gap.xs), verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) { Txt(w.title, style = Bench.type.strong, lines = 1); if (w.note.isNotEmpty()) Txt(w.note, style = Bench.type.note, color = c.ink2, lines = 1) }
                    FilamentSquare(w.color, w.number)
                }
            }
            places.forEachIndexed { j, p ->
                val target = over == j; val open = picked != null && !fixed
                val use = wants.indices.filter { chosen.getOrNull(it) == p.id }
                Row(Modifier.padding(start = side + middle, top = step * j).width(side).height(cell).clip(Corner.control).background(if (target) c.mainSoft else c.panel)
                    .border(if (target || open) 2.dp else 1.dp, if (target) c.signal else if (open) c.ink3 else c.line, Corner.control)
                    .then(if (fixed) Modifier else Modifier.clickable(enabled = open || wants.size == 1) { joinNow(picked ?: 0, p.id); picked = null })
                    .semantics(mergeDescendants = true) { role = Role.Button; contentDescription = listOf(p.name.replaceFirstChar { it.uppercase() }, p.title, p.note).filter { it.isNotEmpty() }.joinToString(", ") + if (use.isEmpty()) "" else ". For filament " + use.joinToString(" and ") { "${wants[it].number}" } }
                    .padding(start = Gap.xs, end = Gap.s), verticalAlignment = Alignment.CenterVertically) {
                    SlotDisc(p.colors, p.share, p.hang, 38.dp); Spacer(Modifier.width(Gap.s))
                    val ink = if (p.hang == Hang.Loaded) c.ink else c.ink3
                    // on a phone the name gets a line of its own, or nothing would be left of it
                    if (side < 200.dp) Column(Modifier.weight(1f)) {
                        Row { Txt(p.label, style = Bench.type.strong, lines = 1); if (p.note.isNotEmpty()) { Spacer(Modifier.width(6.dp)); Txt(p.note, Modifier.weight(1f), Bench.type.note, c.ink2, 1) } }
                        Txt(p.title, style = Bench.type.note, color = ink, lines = 1)
                    } else Column(Modifier.weight(1f)) {
                        Row { Txt(p.label, style = Bench.type.strong, lines = 1); Spacer(Modifier.width(6.dp)); Txt(p.title, Modifier.weight(1f), Bench.type.body, ink, 1) }
                        if (p.note.isNotEmpty()) Txt(p.note, style = Bench.type.note, color = c.ink2, lines = 1)
                    }
                }
            }
            Canvas(Modifier.matchParentSize()) {
                val left = side.toPx(); val right = (side + middle).toPx(); val s = step.toPx(); val half = cell.toPx() / 2
                fun cable(color: Color, from: Offset, to: Offset, loose: Boolean) {
                    val bend = maxOf((to.x - from.x) * 0.5f, 14.dp.toPx())
                    val p = Path().apply { moveTo(from.x, from.y); cubicTo(from.x + bend, from.y, to.x - bend, to.y, to.x, to.y) }
                    // an edge around it, so that white and the color of the page can be seen, too
                    drawPath(p, c.edge, style = Stroke(6.dp.toPx(), cap = StrokeCap.Round)); drawPath(p, color, style = Stroke(4.dp.toPx(), cap = StrokeCap.Round))
                    if (!loose) drawCircle(c.edge, 5.dp.toPx(), to); if (!loose) drawCircle(color, 4.dp.toPx(), to)
                    drawCircle(c.edge, 5.dp.toPx(), from); drawCircle(color, 4.dp.toPx(), from)
                }
                wants.forEachIndexed { i, w ->
                    val from = Offset(left, s * i + half)
                    val moving = drag?.takeIf { it.first == i }
                    if (moving != null) cable(w.color, from, moving.second, true)
                    else { val j = places.indexOfFirst { it.id == chosen.getOrNull(i) }; if (j >= 0) cable(w.color, from, Offset(right, s * j + half), false) }
                }
            }
        }
    }
}
