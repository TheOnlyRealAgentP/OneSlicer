package bench.parts

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Palette
import bench.theme.hair
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.math.sqrt
import kotlin.math.tan

/**
 * What a setting does, drawn like in a machining handbook: beads and layers in section or from above, to scale, with the
 * measure on it. One rule everywhere: what the setting changes is in the main color, all the rest is gray.
 */
enum class Draw {
    Layer, FirstLayer, Walls, WallKind, Seam, TopLayers, BottomLayers, TopPattern, Ironing, InfillAmount, InfillPattern, Supports, SupportKind, SupportAngle,
    SupportPlace, SupportGap, SupportFace, Brim, Skirt, Raft, Foot, Plate, SpeedOuter, SpeedInner, SpeedInfill, SpeedFirst, SpeedTravel, HeatNozzle, HeatBed, Fan, Flow, MaxFlow,
    Pullback, Fuzzy, Vase, Order, Tower, HoleSize, Dome, Strength,
    LineWidth, Bridge, Overhang, WallOrder, Arcs, Anchor, Detour, OneWallTop, ThinWall, ExtraWall, Tall, Lighter, Tips, None,
    /** the extras of Easy, in their order */
    Extra,
}

/** The drawing of a setting at its present [value]. [big] ones carry their measures as numbers. [choice]: which of several kinds. */
@Composable
fun Drawing(what: Draw, value: Float, modifier: Modifier = Modifier, big: Boolean = false, choice: Int = 0, text: String = "", second: Float = 0f, frame: Boolean = true) =
    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
        val c = Bench.colors
        val m = rememberTextMeasurer()
        val style = Bench.type.small
        Canvas((if (frame) modifier.background(c.field, Corner.control).border(1.dp, c.line, Corner.control) else modifier).clipToBounds()) {
            if (size.width > 4 && size.height > 4) Pen(this, c, m, style, big).draw(what, value, choice, text, second)
        }
    }

private class Pen(val d: DrawScope, val c: Palette, val m: TextMeasurer, val style: TextStyle, val big: Boolean) {
    val w = d.size.width
    val h = d.size.height
    val hair = d.hair()
    val fine = with(d) { 1.25.dp.toPx() }
    val bold = with(d) { 1.75.dp.toPx() }
    fun dp(v: Float) = with(d) { v.dp.toPx() }
    /** the gray of printed material, its outline, and both for what the setting changes */
    val gray = c.raised
    val rim = c.ink3
    val hot = c.signal
    val warm = c.signal.copy(alpha = 0.26f)

    fun line(x0: Float, y0: Float, x1: Float, y1: Float, color: Color = rim, width: Float = hair, dash: Boolean = false, cap: StrokeCap = StrokeCap.Butt) =
        d.drawLine(color, Offset(x0, y0), Offset(x1, y1), width, cap, if (dash) PathEffect.dashPathEffect(floatArrayOf(dp(4f), dp(3f))) else null)
    fun path(p: Path, color: Color = rim, width: Float = hair, dash: Boolean = false) = d.drawPath(p, color, style = Stroke(width, cap = StrokeCap.Butt, join = StrokeJoin.Miter, pathEffect = if (dash) PathEffect.dashPathEffect(floatArrayOf(dp(4f), dp(3f))) else null))
    fun fill(p: Path, color: Color) = d.drawPath(p, color)
    fun rect(l: Float, t: Float, r: Float, b: Float, color: Color) = d.drawRect(color, Offset(l, t), Size(r - l, b - t))
    fun frame(l: Float, t: Float, r: Float, b: Float, color: Color = rim, width: Float = hair) = d.drawRect(color, Offset(l, t), Size(r - l, b - t), style = Stroke(width))

    /** one line of plastic in section: flat on top and below, round at the sides */
    fun bead(cx: Float, cy: Float, bw: Float, bh: Float, on: Boolean = false) {
        val g = (minOf(bw, bh) * 0.03f).coerceAtMost(hair)
        val at = Offset(cx - bw / 2 + g, cy - bh / 2 + g); val s = Size(bw - 2 * g, bh - 2 * g); val r = CornerRadius(minOf(bw, bh) / 2 - g)
        d.drawRoundRect(if (on) warm else gray, at, s, r)
        d.drawRoundRect(if (on) hot else rim, at, s, r, style = Stroke(if (on) fine else hair))
    }

    fun words(s: String, x: Float, y: Float, color: Color = c.ink, ax: Float = 0.5f, ay: Float = 0.5f, ground: Boolean = false) {
        val l = m.measure(s, style)
        val at = Offset((x - l.size.width * ax).coerceIn(dp(3f), (w - l.size.width - dp(3f)).coerceAtLeast(dp(3f))), (y - l.size.height * ay).coerceIn(dp(1f), (h - l.size.height - dp(1f)).coerceAtLeast(dp(1f))))
        if (ground) rect(at.x - dp(3f), at.y, at.x + l.size.width + dp(3f), at.y + l.size.height, c.field)
        d.drawText(l, color, at)
    }

    /** an arrow head at x, y pointing along dx, dy */
    fun head(x: Float, y: Float, dx: Float, dy: Float, color: Color, s: Float = dp(5f)) {
        val n = hypot(dx, dy).coerceAtLeast(1e-6f); val ux = dx / n; val uy = dy / n
        fill(Path().apply { moveTo(x, y); lineTo(x - ux * s - uy * s * 0.36f, y - uy * s + ux * s * 0.36f); lineTo(x - ux * s + uy * s * 0.36f, y - uy * s - ux * s * 0.36f); close() }, color)
    }

    /** a measure from one place to another, its number beside it. Short ones get their arrows from outside. */
    fun measure(x0: Float, y0: Float, x1: Float, y1: Float, text: String, side: Float = 1f, color: Color = c.ink2) {
        val s = dp(4.5f); val n = hypot(x1 - x0, y1 - y0).coerceAtLeast(1e-6f); val ux = (x1 - x0) / n; val uy = (y1 - y0) / n
        if (n > s * 3.2f) { line(x0, y0, x1, y1, color); head(x0, y0, -ux, -uy, color, s); head(x1, y1, ux, uy, color, s) }
        else { val o = s * 2.4f; line(x0 - ux * o, y0 - uy * o, x0, y0, color); line(x1, y1, x1 + ux * o, y1 + uy * o, color); head(x0, y0, ux, uy, color, s); head(x1, y1, -ux, -uy, color, s) }
        if (big && text.isNotEmpty()) {
            val mx = (x0 + x1) / 2; val my = (y0 + y1) / 2
            if (abs(ux) > abs(uy)) words(text, mx, my - side * dp(9f), c.ink) else words(text, mx + side * dp(7f), my, c.ink, if (side > 0) 0f else 1f)
        }
    }

    /** the plate: a line with short strokes under it, the sign for something that does not move */
    fun plate(y: Float, x0: Float = 0f, x1: Float = w) {
        line(x0, y, x1, y, c.ink2, fine)
        val s = dp(6f); var x = x0 + s
        while (x < x1 + s) { line(x, y + hair, x - s * 0.8f, y + s * 0.8f, c.edge); x += s }
    }

    /** cut material: thin lines at 45 degrees inside an outline */
    fun hatch(p: Path, step: Float = dp(5f), color: Color = c.edge) = d.clipPath(p) { val b = p.getBounds(); var x = b.left - b.height; while (x < b.right) { line(x, b.bottom, x + b.height, b.top, color); x += step } }

    fun outline(vararg xy: Float) = Path().apply { moveTo(xy[0], xy[1]); for (i in 2 until xy.size step 2) lineTo(xy[i], xy[i + 1]); close() }

    fun nozzle(x: Float, y: Float, s: Float, on: Boolean = false) {
        val p = outline(x - s * 0.9f, y - s * 2.2f, x + s * 0.9f, y - s * 2.2f, x + s * 0.9f, y - s * 1.1f, x + s * 0.32f, y, x - s * 0.32f, y, x - s * 0.9f, y - s * 1.1f)
        fill(p, if (on) warm else gray); path(p, if (on) hot else c.ink2, fine)
    }

    fun draw(what: Draw, v: Float, choice: Int, text: String, second: Float) {
        when (what) {
            Draw.Layer -> layer(v, text)
            Draw.FirstLayer -> firstLayer(v, text)
            Draw.Dome -> dome(v)
            Draw.Strength -> strength(v.toInt(), second, choice == 1)
            Draw.Extra -> extra(choice)
            Draw.Walls -> walls(v.toInt(), text)
            Draw.WallKind -> wallKind(choice)
            Draw.Seam -> seam(choice)
            Draw.TopLayers -> solid(v.toInt(), true, text)
            Draw.BottomLayers -> solid(v.toInt(), false, text)
            Draw.TopPattern -> topPattern(choice)
            Draw.Ironing -> ironing(choice)
            Draw.InfillAmount -> infill(v, choice.coerceAtLeast(0), text)
            Draw.InfillPattern -> infill(15f, choice, "")
            Draw.Supports -> supports(choice, 1, false)
            Draw.SupportKind -> supports(1, choice, false)
            Draw.SupportPlace -> supports(1, 1, choice == 1)
            Draw.SupportAngle -> angle(v, text)
            Draw.SupportGap -> gap(v, text)
            Draw.SupportFace -> face(v.toInt(), text)
            Draw.Brim -> brim(v, choice, text)
            Draw.Skirt -> skirt(v.toInt())
            Draw.Raft -> raft(v.toInt())
            Draw.Foot -> foot(v, text)
            Draw.Plate -> plateKind(choice)
            Draw.SpeedOuter -> speed(0, v, text)
            Draw.SpeedInner -> speed(1, v, text)
            Draw.SpeedInfill -> speed(2, v, text)
            Draw.SpeedFirst -> speed(3, v, text)
            Draw.SpeedTravel -> speed(4, v, text)
            Draw.HeatNozzle -> heat(true, v, text)
            Draw.HeatBed -> heat(false, v, text)
            Draw.Fan -> fan(v, text)
            Draw.Flow -> flow(v, text)
            Draw.MaxFlow -> maxFlow(v, text)
            Draw.Pullback -> pullback(v, text)
            Draw.Fuzzy -> fuzzy(choice)
            Draw.Vase -> vase(choice)
            Draw.Order -> order(choice)
            Draw.Tower -> tower(choice)
            Draw.HoleSize -> holeSize(v, text)
            Draw.LineWidth -> lineWidth(v, text)
            Draw.Bridge -> bridge(choice)
            Draw.Overhang -> overhang(choice)
            Draw.WallOrder -> wallOrder(choice)
            Draw.Arcs -> arcs(choice)
            Draw.Anchor -> anchor(v)
            Draw.Detour -> detour(choice)
            Draw.OneWallTop -> oneWallTop(choice)
            Draw.ThinWall -> thinWall(choice)
            Draw.ExtraWall -> extraWall(choice)
            Draw.Tall -> tall(choice)
            Draw.Lighter -> lighter(choice)
            Draw.Tips -> tips(choice)
            Draw.None -> {}
        }
    }

    // ---- for the long list of Pro ------------------------------------------------------------------------------------------

    /** a nozzle over its line, the width of the line measured; to scale against a nozzle of 0.4 mm */
    fun lineWidth(v: Float, text: String) {
        val base = h - dp(if (big) 26f else 9f); val s = (if (big) h * 0.62f else h * 0.78f)   // pixels a millimeter
        val bw = (v.coerceIn(0.1f, 1.4f) * s).coerceAtMost(w * 0.8f); val bh = 0.2f * s; val x = if (big) w * 0.32f else w / 2
        plate(base)
        nozzle(x, base - bh - dp(1.5f), 0.4f * s / 0.64f)
        bead(x, base - bh / 2, bw, bh, true)
        if (big) { line(x - bw / 2, base + dp(8f), x - bw / 2, base + dp(20f), c.ink2); line(x + bw / 2, base + dp(8f), x + bw / 2, base + dp(20f), c.ink2); measure(x - bw / 2, base + dp(15f), x + bw / 2, base + dp(15f), ""); words(text, x + bw / 2 + dp(16f), base + dp(14f), c.ink, 0f) }
    }

    /** lines from one pillar to the other with nothing under them */
    fun bridge(choice: Int) {
        val base = h - dp(if (big) 12f else 7f); plate(base)
        val p = w * 0.2f; val top = h * 0.40f
        for ((a, b) in listOf(0f to p, w - p to w)) { val o = outline(a, top, b, top, b, base, a, base); fill(o, gray); hatch(o); path(o, rim) }
        val lh = dp(if (big) 9f else 5f)
        d.drawRoundRect(warm, Offset(-lh, top - lh), Size(w + 2 * lh, lh), CornerRadius(lh / 2)); d.drawRoundRect(hot, Offset(-lh, top - lh), Size(w + 2 * lh, lh), CornerRadius(lh / 2), style = Stroke(fine))
        if (choice == 1) line(0f, top - lh * 1.8f, w, top - lh * 1.8f, rim)
        line(p, top + dp(3f), w - p, top + dp(3f), c.edge, hair, dash = true)
    }

    /** layers that reach out over the ones below; [choice]: how far, in quarters of a line */
    fun overhang(choice: Int) {
        val base = h - dp(if (big) 12f else 7f); plate(base)
        val n = if (big) 6 else 4; val lh = (base - dp(6f)) / n; val lw = lh * 2.1f
        val out = lw * (0.12f + 0.22f * choice.coerceIn(0, 3)); val x0 = w * (if (big) 0.22f else 0.12f)
        for (i in 0 until n) { val y = base - (i + 0.5f) * lh; val x = x0 + i * out; for (k in 1..2) bead(x - (k - 0.5f) * lw + lw, y, lw, lh); bead(x + 1.5f * lw, y, lw, lh, i > 0) }
    }

    /** three walls seen from above with the order they are printed in; 0 from inside, 1 from outside, 2 inside, outside, inside */
    fun wallOrder(choice: Int) {
        val lw = h * 0.2f; val y0 = (h - lw * 3) / 2; val order = when (choice) { 1 -> listOf(1, 2, 3); 2 -> listOf(2, 1, 3); else -> listOf(3, 2, 1) }
        for (i in 0..2) { bead(w / 2, y0 + (i + 0.5f) * lw, w * 1.4f, lw, i == 0); words("${order[i]}", if (big) w * 0.2f else w / 2, y0 + (i + 0.5f) * lw, if (i == 0) c.ink else c.ink2) }
        if (big) words("outside", w - dp(10f), y0 - dp(7f), c.ink3, 1f)
    }

    /** the same curve from many short lines or from one arc */
    fun arcs(choice: Int) {
        val r = h * 0.72f; val cx = w / 2; val cy = h * 0.98f; val n = if (choice == 1) 60 else 6
        val at = List(n + 1) { val t = PI.toFloat() * (0.08f + 0.84f * it / n); Offset(cx - r * cos(t), cy - r * sin(t)) }
        path(Path().apply { at.forEachIndexed { i, o -> if (i == 0) moveTo(o.x, o.y) else lineTo(o.x, o.y) } }, hot, bold)
        for (o in if (choice == 1) listOf(at.first(), at.last()) else at) d.drawCircle(c.ink, dp(if (big) 2.5f else 1.7f), o)
    }

    /** the end of an infill line that runs on along the wall */
    fun anchor(v: Float) {
        val wall = h * 0.24f; val lw = h * 0.13f
        bead(w / 2, wall / 2 + dp(3f), w * 1.4f, wall)
        val y = wall + lw / 2 + dp(4f); val x = w * 0.42f; val len = w * (if (v <= 0f) 0f else 0.34f)
        path(Path().apply { moveTo(x - h * 0.7f, h + dp(4f)); lineTo(x, y); lineTo(x + len, y) }, warm, lw); path(Path().apply { moveTo(x - h * 0.7f, h + dp(4f)); lineTo(x, y); lineTo(x + len, y) }, hot, fine)
    }

    /** the way of the nozzle from one place of a part to another: straight over the gap, or around it inside the part */
    fun detour(choice: Int) {
        val a = h * 0.16f; val l = (w - h * 1.1f) / 2; val r = l + h * 1.1f; val g = h * 0.24f; val m = (l + r) / 2
        val p = outline(l, a, m - g, a, m - g, h * 0.62f, m + g, h * 0.62f, m + g, a, r, a, r, h - a / 2, l, h - a / 2)
        fill(p, gray); path(p, rim)
        val y = h * 0.34f; val x0 = l + h * 0.13f; val x1 = r - h * 0.13f; val low = h * 0.76f
        if (choice == 1) path(Path().apply { moveTo(x0, y); lineTo(x0, low); lineTo(x1, low); lineTo(x1, y) }, hot, fine, dash = true) else line(x0, y, x1, y, hot, fine, dash = true)
        d.drawCircle(hot, dp(2f), Offset(x0, y)); d.drawCircle(hot, dp(2f), Offset(x1, y))
    }

    /** the last layer from above: with one wall its lines reach nearly to the edge */
    fun oneWallTop(choice: Int) {
        val a = h * 0.8f; val x0 = (w - a) / 2; val y0 = (h - a) / 2; val lw = a * 0.09f; val n = if (choice == 1) 1 else 3
        for (i in 0 until n) frame(x0 + (i + 0.5f) * lw, y0 + (i + 0.5f) * lw, x0 + a - (i + 0.5f) * lw, y0 + a - (i + 0.5f) * lw, if (i == 0) c.ink2 else rim, lw * 0.62f)
        val o = n * lw; d.clipRect(x0 + o, y0 + o, x0 + a - o, y0 + a - o) { var x = x0 - a; while (x < x0 + a) { line(x, y0 + a, x + a, y0, hot, fine); x += lw * 1.5f } }
    }

    /** a part thinner than two lines: left out in the middle, or printed as one */
    fun thinWall(choice: Int) {
        val t = h * 0.30f; val y = h / 2
        val o = outline(w * 0.08f, y - t / 2, w * 0.92f, y - t / 2, w * 0.92f, y + t / 2, w * 0.08f, y + t / 2)
        fill(o, gray); path(o, rim, hair, dash = choice != 1)
        if (choice == 1) { bead(w / 2, y, w * 0.8f, t * 0.8f, true) } else hatch(o)
    }

    /** every second layer has a wall more, which holds the infill between */
    fun extraWall(choice: Int) {
        val n = if (big) 7 else 5; val lh = h / n; val lw = lh * 1.9f
        for (i in 0 until n) { val y = h - (i + 0.5f) * lh; val more = choice == 1 && i % 2 == 1; for (k in 0..(if (more) 2 else 1)) bead(dp(5f) + (k + 0.5f) * lw, y, lw, lh, more && k == 2); val x = dp(5f) + (if (more) 3 else 2) * lw; line(x, y, w, y, c.edge) }
    }

    // ---- section through layers ---------------------------------------------------------------------------------------

    /** one stack of beads, the height of one of them measured */
    fun layer(v: Float, text: String) {
        val s = if (big) h / 1.15f else h / 1.0f       // pixels a millimeter
        val lh = v * s; val lw = 0.45f * s
        val base = h - dp(if (big) 14f else 9f)
        plate(base)
        val cols = if (big && w > h * 2.55f) 3 else 2
        val left = if (big) dp(12f) else dp(6f)
        var y = base - lh / 2; var i = 0
        val pick = ((base - h * 0.45f) / lh).toInt().coerceAtLeast(1)
        d.clipRect(0f, 0f, w, base) {
            while (y > -lh) { for (k in 0 until cols) bead(left + (k + 0.5f) * lw, y, lw, lh, i == pick); y -= lh; i++ }
        }
        val yb = base - pick * lh; val x = left + cols * lw
        line(x + dp(2f), yb, x + dp(16f), yb, c.ink2); line(x + dp(2f), yb - lh, x + dp(16f), yb - lh, c.ink2)
        measure(x + dp(11f), yb, x + dp(11f), yb - lh, text)
        if (big) steps(v, w - dp(12f) - (base - dp(10f)) * 0.86f, dp(10f), w - dp(12f), base)
    }

    /** a round surface built from steps of this height, to scale */
    fun steps(v: Float, x0: Float, y0: Float, x1: Float, y1: Float, fillIt: Boolean = true) {
        val hh = y1 - y0
        val mm = 3.0f; val s = hh / mm; val r = hh
        val p = Path().apply {
            moveTo(x0, y1)
            var z = 0f
            val pts = mutableListOf<Offset>()
            while (z < mm - 0.001f) {
                val mid = (z + v / 2).coerceAtMost(mm)
                val half = sqrt((r * r - (mid * s) * (mid * s)).coerceAtLeast(0f)) * (x1 - x0) / r
                pts += Offset(x0 + half, y1 - z * s); pts += Offset(x0 + half, y1 - ((z + v).coerceAtMost(mm)) * s)
                z += v
            }
            for (q in pts) lineTo(q.x, q.y)
            lineTo(x0, pts.last().y); close()
        }
        if (fillIt) fill(p, gray)
        // the lines between the layers, then the outline that shows
        d.clipPath(p) { var y = y1; while (y > y0) { line(x0, y, x1, y, c.edge); y -= v * s } }
        path(p, rim); val o = Path(); var first = true; var z = 0f
        while (z < mm - 0.001f) {
            val mid = (z + v / 2).coerceAtMost(mm); val half = sqrt((r * r - (mid * s) * (mid * s)).coerceAtLeast(0f)) * (x1 - x0) / r
            val a = Offset(x0 + half, y1 - z * s); val b = Offset(x0 + half, y1 - ((z + v).coerceAtMost(mm)) * s)
            if (first) { o.moveTo(a.x, a.y); first = false } else o.lineTo(a.x, a.y)
            o.lineTo(b.x, b.y); z += v
        }
        path(o, hot, fine)
    }

    /** Easy mode's picture of quality: the same dome in finer and coarser layers */
    fun dome(v: Float) {
        val base = h - dp(8f); plate(base)
        val r = minOf(base - dp(8f), (w / 2 - dp(6f)) / 0.9f); val mm = 3.2f * r / (base - dp(8f)); val s = r / mm; val cx = w / 2; val wide = (w / 2 - dp(6f)) / r
        val left = Path(); val right = Path(); var z = 0f; var i = 0
        while (z < mm - 0.001f) {
            val mid = z + v / 2; if (mid >= mm) break
            val half = sqrt(r * r - (mid * s) * (mid * s)) * wide; val a = base - z * s; val b = base - (z + v) * s
            d.drawRect(gray, Offset(cx - half, b), Size(2 * half, a - b)); line(cx - half, a, cx + half, a, c.edge)
            if (i == 0) { left.moveTo(cx - half, a); right.moveTo(cx + half, a) } else { left.lineTo(cx - half, a); right.lineTo(cx + half, a) }
            left.lineTo(cx - half, b); right.lineTo(cx + half, b); z += v; i++
        }
        val top = base - z * s
        left.lineTo(cx, top); right.lineTo(cx, top)
        path(left, c.ink, fine); path(right, c.ink, fine)
    }

    fun firstLayer(v: Float, text: String) {
        val s = h / 1.25f; val base = h - dp(if (big) 16f else 9f); plate(base)
        val lh = 0.2f * s; val fh = v * s; val lw = 0.45f * s; val fw = 0.5f * s
        val cols = if (big) 6 else 2; val left = if (big) w * 0.34f - cols * fw / 2 else dp(5f)
        for (k in 0 until cols) bead(left + (k + 0.5f) * fw, base - fh / 2, fw, fh, true)
        var y = base - fh - lh / 2
        d.clipRect(0f, 0f, w, base) { while (y > -lh) { for (k in 0 until cols) bead(left + (k + 0.5f) * fw, y, lw, lh); y -= lh } }
        val x = left + cols * fw
        line(x + dp(2f), base - fh, x + dp(16f), base - fh, c.ink2)
        measure(x + dp(11f), base, x + dp(11f), base - fh, text)
    }

    // ---- from above --------------------------------------------------------------------------------------------------

    /** the corner of a layer: walls, and the infill they hold */
    fun walls(n: Int, text: String) {
        val s = if (big) h / 4.6f else h / 3.6f; val lw = 0.45f * s
        val x0 = if (big) w * 0.24f else dp(7f); val y0 = dp(if (big) 26f else 7f)
        val inner = Path().apply { moveTo(x0 + n * lw, h); lineTo(x0 + n * lw, y0 + n * lw); lineTo(w, y0 + n * lw); lineTo(w, h); close() }
        d.clipPath(inner) { val g = 2.6f * s * 0.62f; var x = -h; while (x < w + h) { line(x, h, x + h, 0f, c.edge, lw * 0.55f); line(x, 0f, x + h, h, c.edge, lw * 0.55f); x += g } }
        for (i in 0 until n) {
            val o = (i + 0.5f) * lw
            val p = Path().apply { moveTo(x0 + o, h + lw); lineTo(x0 + o, y0 + o); lineTo(w + lw, y0 + o) }
            path(p, hot, lw - hair * 2); path(p, c.field, (lw - hair * 2) - fine * 2); path(p, warm, (lw - hair * 2) - fine * 2)
        }
        if (big) { val y = h - dp(16f); line(x0, y0 - dp(2f), x0, y0 - dp(16f), c.ink2); line(x0 + n * lw, y0 - dp(2f), x0 + n * lw, y0 - dp(16f), c.ink2); measure(x0, y0 - dp(11f), x0 + n * lw, y0 - dp(11f), "", 1f)
            words(text, x0 + n * lw + dp(14f), y0 - dp(12f), c.ink, 0f); if (y < 0) return }
    }

    /** a line that goes up and down by [a] every [l] */
    fun wave(x0: Float, x1: Float, y: Float, a: Float, l: Float, shift: Float) = Path().apply { var x = x0; var first = true; while (x < x1 + l / 8) { val at = minOf(x, x1); val up = y + a * sin((at - x0) / l * 2 * PI.toFloat() + shift); if (first) moveTo(at, up) else lineTo(at, up); first = false; x += l / 8 } }

    /** Easy's picture of strength: a cut through the part with its walls and its infill. [waves]: one that is as strong from every side, for Impact */
    fun strength(n: Int, amount: Float, waves: Boolean) {
        val dx = minOf(w * 0.12f, dp(10f)); val dy = minOf(h * 0.14f, dp(9f)); val lw = minOf(h * 0.046f, dp(2.6f)); val x0 = dx; val x1 = w - dx; val y0 = dy; val y1 = h - dy; val gap = 100f * lw / amount.coerceIn(4f, 100f)
        d.clipRect(x0 + n * lw, y0 + n * lw, maxOf(x1 - n * lw, x0 + n * lw), maxOf(y1 - n * lw, y0 + n * lw)) {
            if (waves) { var y = y0; var i = 0; while (y < y1 + gap) { path(wave(x0, x1, y, gap * 0.42f, gap * 3.4f, if (i % 2 == 0) 0f else PI.toFloat()), rim, fine); y += gap * 0.9f; i++ } }
            else { var x = x0 - h; while (x < x1 + h) { line(x, y1, x + (y1 - y0), y0, rim, fine); line(x, y0, x + (y1 - y0), y1, rim, fine); x += gap } }
        }
        for (i in 0 until n) { val o = (i + 0.5f) * lw; if (x1 - o > x0 + o && y1 - o > y0 + o) frame(x0 + o, y0 + o, x1 - o, y1 - o, c.ink, lw - minOf(lw * 0.4f, hair)) }
    }

    /** What the extras are for, each in a field of 52 x 40: a smooth side, a peg in its hole, water in a vessel, little noise, a slim column. */
    fun extra(choice: Int) {
        val k = minOf(w / 52f, h / 40f); val ox = (w - 52f * k) / 2; val oy = (h - 40f * k) / 2
        fun x(v: Float) = ox + v * k
        fun y(v: Float) = oy + v * k
        fun trail(vararg l: Float) = Path().apply { for (i in l.indices step 2) if (i == 0) moveTo(x(l[0]), y(l[1])) else lineTo(x(l[i]), y(l[i + 1])) }
        fun shape(vararg l: Float) = trail(*l).apply { close() }
        when (choice) {
            1 -> {
                val block = shape(7f, 16f, 20f, 16f, 20f, 30f, 32f, 30f, 32f, 16f, 45f, 16f, 45f, 36f, 7f, 36f); fill(block, gray); hatch(block); path(block, c.ink2, fine)
                val peg = shape(21.6f, 4f, 30.4f, 4f, 30.4f, 28.4f, 21.6f, 28.4f); fill(peg, warm); path(peg, hot, fine)
            }
            2 -> {
                fill(shape(12f, 15f, 40f, 15f, 40f, 32f, 12f, 32f), warm); path(wave(x(12f), x(40f), y(15f), 1.3f * k, 9.4f * k, 0f), hot, bold)
                val cup = shape(8.5f, 6f, 12f, 6f, 12f, 31.5f, 40f, 31.5f, 40f, 6f, 43.5f, 6f, 43.5f, 35f, 8.5f, 35f); fill(cup, gray); path(cup, c.ink2, fine)
            }
            3 -> {
                nozzle(x(15f), y(28f), 6.4f * k)
                listOf(9f, 15.5f, 22f).forEachIndexed { i, r -> val p = Path().apply { for (j in 0..12) { val a = (j - 6) / 6f * 0.8f; val px = x(19f) + r * k * cos(a); val py = y(21f) + r * k * sin(a); if (j == 0) moveTo(px, py) else lineTo(px, py) } }; if (i == 0) path(p, hot, bold) else path(p, c.edge, fine, true) }
            }
            4 -> {
                path(trail(24f, 35f, 32f, 5f, 39f, 7f, 31f, 35f), c.edge, fine, true)
                fill(shape(22f, 4f, 30f, 4f, 30f, 35f, 22f, 35f), gray); fill(shape(22f, 4f, 30f, 4f, 30f, 17f, 22f, 17f), warm)
                path(trail(22f, 17f, 22f, 35f, 30f, 35f, 30f, 17f), c.ink2, fine); path(trail(22f, 17f, 22f, 4f, 30f, 4f, 30f, 17f), hot, fine); line(x(7f), y(35.5f), x(45f), y(35.5f), c.ink2, bold)
            }
            else -> {
                val rough = FloatArray(22) { i -> val n = i / 2; if (i % 2 == 0) (if (n % 2 == 0) 12.5f else 8.5f) else 35f - 3f * n }
                fill(shape(40f, 5f, 40f, 35f, *rough), gray); for (i in 1..4) line(x(13f), y(5f + 6f * i), x(40f), y(5f + 6f * i), c.edge)
                path(trail(*rough), rim, fine); line(x(40f), y(3f), x(40f), y(37f), hot, bold * 1.3f)
            }
        }
    }

    fun wallKind(choice: Int) {
        // a wedge that gets thinner than two lines
        val y = h / 2; val a = h * 0.36f; val x0 = dp(8f); val x1 = w - dp(8f)
        val p = outline(x0, y - a, x1, y - dp(3f), x1, y + dp(3f), x0, y + a); fill(p, gray); path(p, c.ink2, fine)
        val lw = a * 0.42f
        if (choice == 0) { // even lines, a gap where they do not fit
            for (s in listOf(-1f, 1f)) for (i in 0..1) { val o = (i + 0.5f) * lw; val l = (a - o - lw * 0.4f) / (a - dp(3f)); if (l > 0) line(x0 + dp(2f), y + s * (a - o), x0 + (x1 - x0) * l, y + s * (a - o) * (1 - l) + s * lw * 0.2f * l, hot, lw * 0.62f) }
        } else for (s in listOf(-1f, 1f)) for (i in 0..1) { // lines that change their width
            val f0 = (i + 0.08f) / 2f; val f1 = (i + 0.92f) / 2f; val e = dp(3f)
            fill(outline(x0 + dp(2f), y + s * a * f0, x1 - dp(2f), y + s * e * f0, x1 - dp(2f), y + s * e * f1, x0 + dp(2f), y + s * a * f1), hot.copy(alpha = 0.75f))
        }
    }

    fun seam(choice: Int) {
        val cy = h / 2; val r = h * 0.33f
        val xs = if (big) listOf(w * 0.32f, w * 0.68f) else listOf(w / 2)
        for ((k, cx) in xs.withIndex()) {
            d.drawCircle(gray, r, Offset(cx, cy)); d.drawCircle(rim, r, Offset(cx, cy), style = Stroke(bold)); d.drawCircle(c.edge, r * 0.72f, Offset(cx, cy), style = Stroke(hair))
            val angles = when (choice) { 0 -> listOf(-50f + k * 160); 1, 2, 4 -> listOf(-90f); else -> List(9) { (it * 137.5f + k * 40) % 360 } }
            for (a in angles) { val q = a * PI.toFloat() / 180; val x = cx + r * cos(q); val y = cy + r * sin(q); d.drawRect(hot, Offset(x - dp(3f), y - dp(3f)), Size(dp(6f), dp(6f))) }
        }
    }

    fun solid(n: Int, top: Boolean, text: String) {
        val s = if (big) h / 2.6f else h / 2.0f; val lh = 0.2f * s; val lw = 0.45f * s
        val cols = if (big) 7 else ((w - dp(if (big) 40f else 12f)) / lw).toInt(); val left = if (big) w * 0.34f - cols * lw / 2 else (w - cols * lw) / 2
        val total = 9; val base = h / 2 + total * lh / 2
        if (!top) plate(base + hair)
        for (i in 0 until total) {
            val y = base - (i + 0.5f) * lh
            val isSolid = if (top) i >= total - n else i < n
            for (k in 0 until cols) if (isSolid) bead(left + (k + 0.5f) * lw, y, lw, lh, true) else if (k == 0 || k == cols - 1 || k % 3 == 1) bead(left + (k + 0.5f) * lw, y, lw, lh)
        }
        if (big) {
            val x = left + cols * lw; val a = if (top) base - total * lh else base - n * lh; val b = if (top) base - (total - n) * lh else base
            line(x + dp(2f), a, x + dp(16f), a, c.ink2); line(x + dp(2f), b, x + dp(16f), b, c.ink2); measure(x + dp(11f), b, x + dp(11f), a, text)
        }
    }

    fun topPattern(choice: Int) {
        val x0 = dp(8f); val y0 = dp(8f); val x1 = if (big) minOf(w - x0, x0 + h * 1.8f) else w - x0; val y1 = h - y0
        frame(x0, y0, x1, y1, c.ink2, bold); val step = dp(5f)
        d.clipRect(x0, y0, x1, y1) {
            when (choice) {
                1 -> { var o = step; while (o < h) { frame(x0 + o, y0 + o, x1 - o, y1 - o, hot, fine); o += step } }   // rings
                2 -> { val cx = (x0 + x1) / 2; val cy = (y0 + y1) / 2; val p = Path(); var a = 0f; p.moveTo(cx, cy); while (a < 60) { val r = a * step / 6.283f; p.lineTo(cx + r * cos(a), cy + r * sin(a)); a += 0.15f }; path(p, hot, fine) }
                else -> { var x = x0 - h; var i = 0; while (x < x1 + h) { line(x, y1, x + (y1 - y0), y0, if (choice == 0 || i % 2 == 0) hot else hot.copy(alpha = 0.6f), fine); x += step * 1.4f; i++ } }
            }
        }
    }

    fun ironing(choice: Int) {
        val lh = h * 0.13f; val lw = lh * 2.1f; val base = h - dp(7f); val n = (w / lw).toInt() + 1
        for (i in 0..2) for (k in 0 until n) bead((k + 0.5f) * lw - lw * 0.2f, base - (i + 0.5f) * lh, lw, lh)
        val y = base - 3 * lh; val nx = w * 0.62f
        if (choice > 0) { rect(0f, y - fine * 1.2f, nx, y + fine, hot); nozzle(nx, y - fine, h * 0.17f); head(dp(8f), y - dp(9f), -1f, 0f, c.ink2); line(dp(8f), y - dp(9f), nx * 0.6f, y - dp(9f), c.ink2) }
        else nozzle(nx, y - lh, h * 0.17f)
    }

    /** the infill from above. 0 grid, 1 gyroid, 2 lines, 3 triangles, 4 honeycomb, 5 cubic, 6 lightning. Distances follow the amount. */
    fun infill(amount: Float, kind: Int, text: String) {
        val x0 = dp(if (big) 10f else 6f); val y0 = dp(if (big) 10f else 6f); val y1 = h - y0; val x1 = if (big) minOf(w * 0.72f, x0 + h * 2f) else w - x0
        val s = dp(if (big) 3.4f else 2.6f); val lw = (0.45f * s).coerceAtLeast(fine)
        d.clipRect(x0, y0, x1, y1) { pattern(kind, amount, s, lw, x0, y0, x1, y1) }
        frame(x0 + lw / 2, y0 + lw / 2, x1 - lw / 2, y1 - lw / 2, c.ink2, lw * 1.6f)
        if (big && text.isNotEmpty()) { d.drawText(m.measure(text, style.copy(fontSize = style.fontSize * 2)), c.ink, Offset(x1 + dp(16f), y0)); words("$amountWord", x1 + dp(16f), y0 + dp(40f), c.ink3, 0f) }
    }
    private val amountWord = "of the inside"

    private fun pattern(kind: Int, amount: Float, s: Float, lw: Float, x0: Float, y0: Float, x1: Float, y1: Float) {
        if (amount <= 0f) return
        val f = amount / 100f; val hh = y1 - y0
        fun rows(angle: Float, gap: Float) { val a = angle * PI.toFloat() / 180; val dx = cos(a); val dy = sin(a); val r = hypot(x1 - x0, hh); val cx = (x0 + x1) / 2; val cy = (y0 + y1) / 2; var o = -r; while (o < r) { val px = cx - dy * o; val py = cy + dx * o; line(px - dx * r, py - dy * r, px + dx * r, py + dy * r, hot, lw); o += gap } }
        when (kind) {
            0 -> { val g = 2 * 0.45f / f * s; rows(45f, g); rows(-45f, g) }
            2 -> rows(45f, 0.45f / f * s)
            3, 5 -> { val g = 3 * 0.45f / f * s; rows(0f, g); rows(60f, g); rows(-60f, g) }
            4 -> { val a = 0.45f / f * s * 0.95f; val dx = a * sqrt(3f); var r = 0; var y = y0; while (y < y1 + a) { var x = x0 - if (r % 2 == 0) 0f else dx / 2; while (x < x1 + dx) { val p = Path().apply { moveTo(x, y - a / 2); lineTo(x + dx / 2, y - a); lineTo(x + dx, y - a / 2); moveTo(x, y - a / 2); lineTo(x, y + a / 2) }; path(p, hot, lw); x += dx }; y += a * 1.5f; r++ } }
            6 -> { val p = Path(); for (i in 0..5) { val bx = x0 + (x1 - x0) * (i + 0.5f) / 6; p.moveTo(bx, y0); p.lineTo(bx + dp(if (i % 2 == 0) 5f else -5f), y0 + hh * 0.3f); p.lineTo(bx + dp(if (i % 2 == 0) -3f else 4f), y0 + hh * 0.52f) }; p.moveTo(x0, y1 - hh * 0.2f); p.lineTo(x0 + (x1 - x0) * 0.3f, y1 - hh * 0.32f); path(p, hot, lw) }
            else -> { val g = 0.45f / f * s * 1.15f; var k = 0; var x = x0 - g; while (x < x1 + g) { val p = Path(); var y = y0; p.moveTo(x + g * 0.42f * sin(k * PI.toFloat()), y); while (y <= y1 + 2) { p.lineTo(x + g * 0.42f * sin(y / g * PI.toFloat() / 1.15f + k * PI.toFloat()), y); y += 2f }; path(p, hot, lw); x += g; k++ } }
        }
    }

    // ---- supports ----------------------------------------------------------------------------------------------------

    /** a part with an arm. on: 0 without, 1 with supports; kind: 0 straight, 1 tree */
    fun supports(on: Int, kind: Int, plateOnly: Boolean) {
        val base = h - dp(9f); plate(base); val u = minOf(h / 60f, w / 76f); val x0 = w / 2 - 34 * u
        fun x(v: Float) = x0 + v * u
        fun y(v: Float) = base - v * u
        val p = outline(x(4f), y(0f), x(24f), y(0f), x(24f), y(14f), x(17f), y(14f), x(17f), y(33f), x(64f), y(33f), x(64f), y(44f), x(4f), y(44f))
        if (on > 0) {
            if (kind == 0) {
                var k = 27f
                while (k < 64f) { line(x(k), y(0f), x(k), y(32f), hot, fine); k += 4.6f }
                if (!plateOnly) { line(x(20.5f), y(14f), x(20.5f), y(32f), hot, fine) }
                line(x(if (plateOnly) 25f else 18f), y(32f), x(64f), y(32f), hot, bold)
            } else {
                val t = Path().apply {
                    moveTo(x(46f), y(0f)); lineTo(x(46f), y(14f)); moveTo(x(46f), y(13f)); lineTo(x(35f), y(31.5f)); moveTo(x(46f), y(13f)); lineTo(x(57f), y(31.5f)); moveTo(x(46f), y(13f)); lineTo(x(46f), y(31.5f)); moveTo(x(40.5f), y(22f)); lineTo(x(28f), y(31.5f)); moveTo(x(51.5f), y(22f)); lineTo(x(63f), y(31.5f))
                }
                path(t, hot, bold * 1.3f); if (!plateOnly) line(x(20.5f), y(14f), x(20.5f), y(32f), hot, bold)
            }
        }
        fill(p, gray); path(p, c.ink2, fine)
        if (on == 0) for (k in listOf(30f, 42f, 54f)) { line(x(k), y(30f), x(k), y(20f), c.warn, fine); head(x(k), y(17f), 0f, 1f, c.warn) }
    }

    /** Two branches under a flat part: with a wide, closed top, or with a thin point. */
    fun tips(thin: Int) {
        val base = h - dp(9f); plate(base); val under = h * 0.3f; val r = h * 0.075f; val half = minOf(w * 0.36f, h * 0.9f)
        for (cx in listOf(w / 2 - half * 0.5f, w / 2 + half * 0.5f)) fill(
            if (thin > 0) outline(cx - r, base, cx - r, h * 0.56f, cx - r * 0.25f, under, cx + r * 0.25f, under, cx + r, h * 0.56f, cx + r, base)
            else outline(cx - r, base, cx - r, h * 0.5f, cx - r * 2.6f, h * 0.42f, cx - r * 2.6f, under + dp(1.5f), cx + r * 2.6f, under + dp(1.5f), cx + r * 2.6f, h * 0.42f, cx + r, h * 0.5f, cx + r, base), hot)
        val p = outline(w / 2 - half, h * 0.12f, w / 2 + half, h * 0.12f, w / 2 + half, under, w / 2 - half, under); fill(p, gray); path(p, c.ink2, fine)
    }

    fun angle(v: Float, text: String) {
        val base = h - dp(9f); plate(base); val x0 = if (big) w * 0.3f else dp(11f); val y0 = base - dp(if (big) 14f else 6f); val len = (y0 - dp(8f)) * 1.0f
        val a = v * PI.toFloat() / 180; val ex = x0 + len / tan(a).coerceAtLeast(0.2f); val ey = y0 - len
        // the part grows outward along this line; flatter than it needs support
        val ex2 = ex.coerceAtMost(w - dp(12f)); val ey2 = y0 - (ex2 - x0) * tan(a)
        fill(outline(x0 - dp(if (big) 40f else 6f), y0, x0, y0, ex2, ey2, x0 - dp(if (big) 40f else 6f), ey2), gray)
        line(x0, y0, ex2, ey2, hot, bold); line(x0, y0, x0 + len * 1.15f, y0, c.ink2, hair, true)
        val r = len * 0.52f
        d.drawArc(c.ink2, -v, v, false, Offset(x0 - r, y0 - r), Size(2 * r, 2 * r), style = Stroke(hair))
        if (big) words(text, x0 + (r + dp(18f)) * cos(a / 2), y0 - (r + dp(14f)) * sin(a / 2), c.ink)
    }

    fun gap(v: Float, text: String) {
        val s = h / 1.5f; val lh = 0.2f * s; val lw = 0.45f * s; val mid = h * 0.52f; val g = v * s
        val cols = if (big) 6 else ((w - dp(26f)) / lw).toInt().coerceAtLeast(2); val left = if (big) w * 0.34f - cols * lw / 2 else dp(5f)
        for (i in 0..5) for (k in 0 until cols) bead(left + (k + 0.5f) * lw, mid - g / 2 - (i + 0.5f) * lh, lw, lh)
        for (i in 0..5) for (k in 0 until cols) if (i == 0 || k % 2 == 0) bead(left + (k + 0.5f) * lw, mid + g / 2 + (i + 0.5f) * lh, lw, lh, true)
        val x = left + cols * lw
        line(x + dp(2f), mid - g / 2, x + dp(16f), mid - g / 2, c.ink2); line(x + dp(2f), mid + g / 2, x + dp(16f), mid + g / 2, c.ink2); measure(x + dp(11f), mid + g / 2, x + dp(11f), mid - g / 2, text)
    }

    fun face(n: Int, text: String) {
        val lh = h * 0.1f; val lw = lh * 2.2f; val cols = if (big) 7 else ((w - dp(8f)) / lw).toInt(); val left = if (big) w * 0.34f - cols * lw / 2 else (w - cols * lw) / 2; val y0 = h * 0.38f
        for (i in 0..2) for (k in 0 until cols) bead(left + (k + 0.5f) * lw, y0 - (i + 0.5f) * lh, lw, lh)
        for (i in 0 until n) for (k in 0 until cols) bead(left + (k + 0.5f) * lw, y0 + lh * 0.5f + (i + 0.5f) * lh, lw, lh, true)
        for (i in n until 8) for (k in 0 until cols step 3) bead(left + (k + 0.5f) * lw, y0 + lh * 0.5f + (i + 0.5f) * lh, lw, lh)
        if (big) { val x = left + cols * lw; measure(x + dp(11f), y0 + lh * 0.5f + n * lh, x + dp(11f), y0 + lh * 0.5f, text) }
    }

    // ---- on the plate ------------------------------------------------------------------------------------------------

    fun brim(v: Float, choice: Int, text: String) {
        val base = h - dp(if (big) 30f else 11f); plate(base); val u = if (big) h / 26f else h / 18f; val pw = 9f * u; val x0 = if (big) w * 0.36f - pw / 2 else w / 2 - pw / 2
        val b = v * u; val lh = dp(3f)
        rect(x0, dp(6f), x0 + pw, base, gray); frame(x0, dp(6f), x0 + pw, base, c.ink2, fine)
        if (choice > 0) {
            for (s in listOf(-1f, 1f)) { val e = if (s < 0) x0 else x0 + pw; val o = e + s * b; rect(minOf(e, o), base - lh, maxOf(e, o), base, hot) }
            if (big) { line(x0 + pw + b, base + dp(4f), x0 + pw + b, base + dp(20f), c.ink2); line(x0 + pw, base + dp(4f), x0 + pw, base + dp(20f), c.ink2); measure(x0 + pw, base + dp(16f), x0 + pw + b, base + dp(16f), ""); words(text, x0 + pw + b + dp(10f), base + dp(16f), c.ink, 0f) }
        }
    }

    fun skirt(n: Int) {
        val cy = h / 2; val cx = w / 2; val a = h * 0.17f; rect(cx - a, cy - a, cx + a, cy + a, gray); frame(cx - a, cy - a, cx + a, cy + a, c.ink2, fine)
        for (i in 0 until n) { val o = a + dp(7f) + i * dp(3.4f); d.drawRoundRect(hot, Offset(cx - o, cy - o), Size(2 * o, 2 * o), CornerRadius(dp(3f)), style = Stroke(fine)) }
    }

    fun raft(n: Int) {
        val base = h - dp(9f); plate(base); val lh = dp(4.5f); val x0 = w * 0.2f; val x1 = w * 0.8f
        for (i in 0 until n) { val y = base - (i + 0.5f) * lh; rect(x0 - dp(6f), y - lh / 2 + hair, x1 + dp(6f), y + lh / 2 - hair, warm); frame(x0 - dp(6f), y - lh / 2 + hair, x1 + dp(6f), y + lh / 2 - hair, hot, hair) }
        val t = base - n * lh - if (n > 0) dp(2f) else 0f; rect(x0, dp(8f), x1, t, gray); frame(x0, dp(8f), x1, t, c.ink2, fine)
    }

    fun foot(v: Float, text: String) {
        val s = h / 1.7f; val base = h - dp(if (big) 18f else 9f); plate(base); val lh = 0.2f * s; val x0 = if (big) w * 0.3f else w * 0.34f; val off = v * s
        // the first layers spread; what is drawn dashed is where they end after the correction
        var y = base; var i = 0
        while (y > -lh) { val grow = if (i == 0) 0.14f * s else 0f; rect(x0 - grow, y - lh + hair, w, y, gray); line(x0 - grow, y - lh, x0 - grow, y, rim, fine); line(x0 - grow, y - lh, w, y - lh, c.edge); y -= lh; i++ }
        rect(x0 + off - fine, base - lh, x0 + off + fine, base, hot); line(x0, 0f, x0, base, c.ink2, hair, true)
        if (big) { line(x0 + off, base - lh, x0 + off, base - lh * 2.4f, c.ink2); measure(x0, base - lh * 1.9f, x0 + off, base - lh * 1.9f, ""); words(text, x0 + off + dp(16f), base - lh * 1.9f, c.ink, 0f, ground = true) }
    }

    fun plateKind(choice: Int) {
        val y0 = h * 0.3f; val y1 = h * 0.76f; val k = h * 0.28f; val x0 = dp(8f); val x1 = if (big) minOf(w - dp(8f), h * 2f) else w - dp(8f)
        val p = outline(x0 + k, y0, x1 - k, y0, x1, y1, x0, y1); fill(p, gray)
        d.clipPath(p) {
            when (choice) {
                0 -> { var j = 0; var y = y0; while (y < y1) { var x = x0 + (j % 2) * dp(3f); while (x < x1) { d.drawCircle(hot, dp(0.9f), Offset(x, y)); x += dp(6f) }; y += dp(4f); j++ } }   // rough
                1 -> { var x = x0 - h; while (x < x1) { line(x, y1, x + h * 0.4f, y0, hot.copy(alpha = 0.5f), dp(5f)); x += dp(26f) } }   // smooth
                else -> {}
            }
        }
        path(p, c.ink2, fine); rect(x0, y1, x1, y1 + dp(3f), c.edge)
    }

    // ---- speed, heat, flow -------------------------------------------------------------------------------------------

    /** which line is meant, and an arrow as long as it is fast */
    fun speed(which: Int, v: Float, text: String) {
        val x0 = dp(8f); val y0 = dp(8f); val y1 = h - dp(8f); val x1 = if (big) minOf(w * 0.62f, h * 2f) else w - dp(8f); val lw = dp(if (big) 5f else 3.6f)
        if (which == 3) { // the first layer: from the side
            val base = h - dp(9f); plate(base); rect(x0 + dp(3f), dp(8f), x1 - dp(3f), base, gray); frame(x0 + dp(3f), dp(8f), x1 - dp(3f), base, c.edge); rect(x0 + dp(3f), base - dp(4f), x1 - dp(3f), base, hot)
        } else if (which == 4) {
            for (r in listOf(Rect(x0, y0 + h * 0.2f, x0 + h * 0.3f, y1), Rect(x1 - h * 0.3f, y0 + h * 0.2f, x1, y1))) { rect(r.left, r.top, r.right, r.bottom, gray); frame(r.left, r.top, r.right, r.bottom, rim) }
            line(x0 + h * 0.3f, y0 + h * 0.12f, x1 - h * 0.3f - dp(4f), y0 + h * 0.12f, hot, fine, true); head(x1 - h * 0.3f, y0 + h * 0.12f, 1f, 0f, hot)
        } else {
            for (i in 0..2) { val o = (i + 0.5f) * lw; val on = if (which == 0) i == 0 else if (which == 1) i > 0 else false; frame(x0 + o, y0 + o, x1 - o, y1 - o, if (on) hot else c.edge, lw * 0.62f) }
            val o = 3.2f * lw; d.clipRect(x0 + o, y0 + o, x1 - o, y1 - o) { var x = x0 - h; while (x < x1) { line(x, y1, x + h, y1 - h, if (which == 2) hot else c.edge, lw * 0.62f); x += lw * 3.4f } }
        }
        if (big) {
            val ax = x1 + dp(22f); val full = w - dp(18f) - ax; val l = (v / 500f).coerceIn(0.06f, 1f) * full; val y = h * 0.62f
            line(ax, y, ax + full, y, c.line, dp(4f)); line(ax, y, ax + l, y, hot, dp(4f)); head(ax + l + dp(3f), y, 1f, 0f, hot, dp(10f))
            words(text, ax, y - dp(18f), c.ink, 0f)
        }
    }

    fun heat(nozzle: Boolean, v: Float, text: String) {
        val cx = if (big) w * 0.26f else w / 2; val base = h - dp(10f)
        if (nozzle) {
            nozzle(cx, base - dp(8f), h * 0.3f, true); line(cx, base - dp(8f), cx, base, hot, bold); plate(base)
        } else {
            plate(base - dp(6f), if (big) w * 0.06f else dp(6f), if (big) w * 0.46f else w - dp(6f))
            for (i in -1..1) { val x = cx + i * h * 0.26f; val p = Path().apply { moveTo(x, base - dp(14f)); cubicTo(x - dp(6f), base - h * 0.34f, x + dp(6f), base - h * 0.46f, x, base - h * 0.66f) }; path(p, hot, bold) }
        }
        if (big) { // where the value lies in what the material allows
            val ax = w * 0.52f; val bx = w - dp(18f); val y = h * 0.66f; val lo = if (nozzle) 180f else 0f; val hi = if (nozzle) 300f else 120f
            line(ax, y, bx, y, c.edge, fine); for (i in 0..6) { val x = ax + (bx - ax) * i / 6; line(x, y, x, y - dp(if (i % 3 == 0) 9f else 5f), c.ink3); if (i % 3 == 0) words("${(lo + (hi - lo) * i / 6).roundToInt()}", x, y + dp(11f), c.ink3) }
            val x = ax + (bx - ax) * ((v - lo) / (hi - lo)).coerceIn(0f, 1f); line(x, y - dp(16f), x, y + dp(2f), hot, bold); words(text, x, y - dp(26f), c.ink)
        }
    }

    fun fan(v: Float, text: String) {
        val cx = if (big) w * 0.3f else w / 2; val base = h - dp(9f); val lh = dp(4f); plate(base)
        for (i in 0..2) { rect(cx - h * 0.36f, base - (i + 1) * lh + hair, cx + h * 0.36f, base - i * lh - hair, gray); frame(cx - h * 0.36f, base - (i + 1) * lh + hair, cx + h * 0.36f, base - i * lh - hair, c.edge) }
        nozzle(cx, base - 3 * lh - dp(2f), h * 0.2f)
        val n = (v / 20f).roundToInt().coerceIn(0, 5)
        for (s in listOf(-1f, 1f)) for (i in 0 until n) { val y = base - 3 * lh - dp(2f) - i * h * 0.075f; val x = cx + s * (h * 0.24f); val e = cx + s * (h * 0.24f + h * 0.22f); line(e, y - h * 0.05f, x + s * dp(3f), y, hot, fine); head(x, y + dp(1f), -s, 0.22f, hot, dp(4f)) }
        if (big) d.drawText(m.measure(text, style.copy(fontSize = style.fontSize * 2)), c.ink, Offset(w * 0.6f, h * 0.36f))
    }

    fun flow(v: Float, text: String) {
        val lh = h * 0.24f; val cy = h * 0.55f; val n = if (big) 5 else 3; val pitch = lh * 2.15f; val left = if (big) w * 0.34f - n * pitch / 2 else w / 2 - n * pitch / 2
        for (k in 0 until n) { val x = left + (k + 0.5f) * pitch; d.drawRoundRect(c.edge, Offset(x - pitch / 2, cy - lh / 2), Size(pitch, lh), CornerRadius(lh / 2), style = Stroke(hair)); bead(x, cy, pitch * (0.80f + (v - 0.9f) * 1.6f), lh, true) }
        plate(cy + lh / 2 + hair)
        if (big) d.drawText(m.measure(text, style.copy(fontSize = style.fontSize * 2)), c.ink, Offset(w * 0.68f, h * 0.36f))
    }

    fun maxFlow(v: Float, text: String) {
        val cx = if (big) w * 0.26f else w * 0.4f; val base = h - dp(9f); nozzle(cx, base - h * 0.28f, h * 0.24f)
        val a = (dp(5f) * kotlin.math.cbrt(v.toDouble()).toFloat()).coerceAtMost(h * 0.4f); val x = cx + h * 0.42f; val y = base - a
        val k = a * 0.36f
        fill(outline(x, y, x + a, y, x + a, y + a, x, y + a), warm); path(outline(x, y, x + a, y, x + a, y + a, x, y + a), hot, fine)
        path(Path().apply { moveTo(x, y); lineTo(x + k, y - k); lineTo(x + a + k, y - k); lineTo(x + a + k, y + a - k); lineTo(x + a, y + a); moveTo(x + a, y); lineTo(x + a + k, y - k) }, hot, fine)
        line(cx, base - h * 0.28f, cx, base, hot, bold)
        if (big) d.drawText(m.measure(text, style.copy(fontSize = style.fontSize * 1.7f)), c.ink, Offset(w * 0.6f, h * 0.36f))
    }

    fun pullback(v: Float, text: String) {
        val cx = if (big) w * 0.3f else w * 0.42f; val base = h - dp(7f); val s = h * 0.34f; val tip = base - dp(3f); nozzle(cx, tip, s)
        val fw = s * 0.42f; val up = (v / 2f).coerceIn(0.05f, 1f) * s * 1.3f
        rect(cx - fw / 2, 0f, cx + fw / 2, tip - s * 0.35f - up, hot.copy(alpha = 0.8f)); line(cx - fw, tip - s * 0.35f, cx + fw, tip - s * 0.35f, c.ink2, hair, true)
        val x = cx + s * 1.15f; line(cx + fw, tip - s * 0.35f, x + dp(5f), tip - s * 0.35f, c.ink2); line(cx + fw, tip - s * 0.35f - up, x + dp(5f), tip - s * 0.35f - up, c.ink2); measure(x, tip - s * 0.35f, x, tip - s * 0.35f - up, text)
    }

    // ---- special ways ------------------------------------------------------------------------------------------------

    fun fuzzy(choice: Int) {
        val cy = h / 2; val cx = w / 2; val a = h * 0.32f; val b = if (big) h * 0.75f else a; rect(cx - b, cy - a, cx + b, cy + a, gray)
        if (choice == 0) frame(cx - b, cy - a, cx + b, cy + a, c.ink2, bold) else {
            val p = Path(); var first = true; var i = 0
            fun go(x: Float, y: Float, nx: Float, ny: Float) { val k = dp(if (i % 2 == 0) 2.6f else -1.2f) * (0.6f + ((i * 7) % 5) * 0.18f); if (first) { p.moveTo(x + nx * k, y + ny * k); first = false } else p.lineTo(x + nx * k, y + ny * k); i++ }
            val st = dp(4f); var t = -b; while (t < b) { go(cx + t, cy - a, 0f, -1f); t += st }; t = -a; while (t < a) { go(cx + b, cy + t, 1f, 0f); t += st }; t = b; while (t > -b) { go(cx + t, cy + a, 0f, 1f); t -= st }; t = a; while (t > -a) { go(cx - b, cy + t, -1f, 0f); t -= st }
            p.close(); path(p, hot, fine)
        }
    }

    fun vase(choice: Int) {
        val base = h - dp(9f); plate(base); val cx = w / 2; val top = dp(8f); val hh = base - top
        fun half(t: Float) = h * (0.19f + 0.13f * sin((t * 1.25f + 0.05f) * PI.toFloat()).coerceAtLeast(-0.3f))
        val p = Path(); val n = 24; for (i in 0..n) { val t = i / n.toFloat(); val x = cx - half(t); val y = base - t * hh; if (i == 0) p.moveTo(x, y) else p.lineTo(x, y) }; for (i in n downTo 0) { val t = i / n.toFloat(); p.lineTo(cx + half(t), base - t * hh) }; p.close()
        fill(p, gray); path(p, c.ink2, fine)
        d.clipPath(p) { val step = dp(5.5f); var y = base + step; while (y > top - step) { if (choice > 0) line(0f, y, w, y - step, hot, fine) else line(0f, y, w, y, c.edge); y -= step } }
    }

    fun order(choice: Int) {
        val base = h - dp(9f); plate(base); val bw = w * 0.26f; val n = 6; val lh = (base - dp(10f)) / n; val xs = listOf(w * 0.14f, w * 0.6f)
        for ((k, x) in xs.withIndex()) for (i in 0 until n) { val done = if (choice == 0) i < 3 || (i == 3 && k == 0) else k == 0 || i < 2; val now = if (choice == 0) i == 3 && k == 0 else k == 1 && i == 1
            rect(x, base - (i + 1) * lh + hair, x + bw, base - i * lh - hair, if (now) hot else if (done) gray else c.field); frame(x, base - (i + 1) * lh + hair, x + bw, base - i * lh - hair, if (now) hot else if (done) rim else c.line) }
    }

    /** a part cut open from the side: walls, a closed top, and the infill. 1: dense near walls and top, 2: only under the top */
    fun lighter(choice: Int) {
        val l = dp(6f); val t = dp(6f); val r = w - dp(6f); val b = h - dp(6f); val wall = dp(4f); val zone = h * 0.24f; val g = h * 0.085f
        val x0 = l + wall; val y0 = t + wall; val x1 = r - wall
        fun lines(from: Float) { var x = x0 - h + from * g; while (x <= x1) { line(x, b, x + h, b - h, hot, fine); x += 2 * g } }
        fun within(vararg rects: Rect, draw: () -> Unit) = d.clipPath(Path().apply { rects.forEach { addRect(it) } }) { draw() }
        within(Rect(x0, y0, x1, b)) { lines(0f) }
        when (choice) {
            1 -> within(Rect(x0, y0, x1, y0 + zone), Rect(x0, y0 + zone, x0 + zone, b), Rect(x1 - zone, y0 + zone, x1, b)) { lines(1f) }
            2 -> within(Rect(x0, y0, x1, y0 + zone)) { lines(1f) }
            else -> within(Rect(x0, y0, x1, b)) { lines(1f) }
        }
        rect(l, t, r, t + wall, gray); rect(l, t, l + wall, b, gray); rect(r - wall, t, r, b, gray); frame(l, t, r, b, c.ink2, fine)
    }

    /** a wide part and a thin one of the same height: the warmer a layer, the slower it is printed. 1: from a height on, 2: where a part is thin */
    fun tall(choice: Int) {
        val base = h - dp(9f); plate(base); val top = dp(7f); val n = 12; val lh = (base - top) / n; val mid = w / 2
        for ((l, r, thin) in listOf(Triple(mid - h * 0.72f, mid + h * 0.08f, false), Triple(mid + h * 0.42f, mid + h * 0.6f, true))) {
            rect(l, top, r, base, gray)
            for (i in 0 until n) { val slow = if (choice == 1) (i - 4) / 7f else if (choice == 2 && thin) (i - 3) / 8f else 0f; if (slow > 0) rect(l, base - (i + 1) * lh, r, base - i * lh, hot.copy(alpha = 0.15f + 0.85f * slow.coerceAtMost(1f))) }
            frame(l, top, r, base, c.ink2, fine)
        }
        if (choice == 1) line(mid - h * 0.9f, base - 5 * lh, mid + h * 0.8f, base - 5 * lh, c.ink2, hair, true)
    }

    fun tower(choice: Int) {
        val base = h - dp(9f); plate(base); rect(w * 0.14f, dp(10f), w * 0.52f, base, gray); frame(w * 0.14f, dp(10f), w * 0.52f, base, c.ink2, fine)
        val n = 6; val lh = (base - dp(10f)) / n
        if (choice > 0) for (i in 0 until n) { rect(w * 0.68f, base - (i + 1) * lh + hair, w * 0.86f, base - i * lh - hair, if (i % 2 == 0) hot else warm) ; frame(w * 0.68f, base - (i + 1) * lh + hair, w * 0.86f, base - i * lh - hair, hot, hair) }
    }

    fun holeSize(v: Float, text: String) {
        val cy = h / 2; val cx = if (big) w * 0.3f else w / 2; val a = h * 0.38f; rect(cx - a, cy - a, cx + a, cy + a, gray); frame(cx - a, cy - a, cx + a, cy + a, c.ink2, fine)
        val r = h * 0.2f; d.drawCircle(c.field, r, Offset(cx, cy)); d.drawCircle(c.ink2, r, Offset(cx, cy), style = Stroke(hair, pathEffect = PathEffect.dashPathEffect(floatArrayOf(dp(3f), dp(2.5f))))); d.drawCircle(hot, r + v * h * 0.5f, Offset(cx, cy), style = Stroke(fine))
        if (big) words(text, cx + a + dp(16f), cy, c.ink, 0f)
    }
}
