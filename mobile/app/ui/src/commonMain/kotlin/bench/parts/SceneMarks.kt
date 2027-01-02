package bench.parts

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.layout.layout
import androidx.compose.ui.unit.dp
import bench.scene.Camera
import bench.scene.P3
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Palette
import bench.theme.hair
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.roundToInt
import kotlin.math.sin

private fun Int.inside(from: Float, to: Float, size: Int) = coerceIn(from.roundToInt(), maxOf(from.roundToInt(), to.roundToInt() - size))

/** Puts something over the 3D view so that the given corner of it (0..1) sits on a place of the picture, inside its bounds. */
fun Modifier.onScene(at: Offset, ax: Float = 0.5f, ay: Float = 0.5f, room: androidx.compose.ui.geometry.Rect? = null, /** goes up until it is off these */ off: List<androidx.compose.ui.geometry.Rect> = emptyList()): Modifier = layout { m, c ->
    val p = m.measure(c.copy(minWidth = 0, minHeight = 0))
    layout(c.maxWidth, c.maxHeight) {
        val x = (at.x - p.width * ax).roundToInt().inside(room?.left ?: 0f, room?.right ?: c.maxWidth.toFloat(), p.width)
        val y = (at.y - p.height * ay).roundToInt().inside(room?.top ?: 0f, room?.bottom ?: c.maxHeight.toFloat(), p.height)
        val to = if (off.isEmpty()) Offset(x.toFloat(), y.toFloat()) else clear(androidx.compose.ui.geometry.Rect(x.toFloat(), y.toFloat(), (x + p.width).toFloat(), (y + p.height).toFloat()), off, room ?: androidx.compose.ui.geometry.Rect(0f, 0f, c.maxWidth.toFloat(), c.maxHeight.toFloat()))
        p.place(to.x.roundToInt(), to.y.roundToInt())
    }
}

/** Where something has to go to lie on none of [off]: up, else to the side, and where there is no room for either it stays. */
internal fun clear(r: androidx.compose.ui.geometry.Rect, off: List<androidx.compose.ui.geometry.Rect>, room: androidx.compose.ui.geometry.Rect): Offset {
    fun hit(at: Offset) = off.filter { it.overlaps(androidx.compose.ui.geometry.Rect(at, r.size)) }
    var up = r.topLeft
    // (each round ends above something it lay on, so it never comes back to it)
    while (up.y >= room.top) {
        val h = hit(up)
        if (h.isEmpty()) return up
        up = Offset(up.x, h.minOf { it.top } - r.height - 2f)
    }
    return off.flatMap { listOf(it.right + 2f, it.left - r.width - 2f) }.filter { it >= room.left && it + r.width <= room.right }.sortedBy { kotlin.math.abs(it - r.left) }
        .map { Offset(it, r.top) }.firstOrNull { hit(it).isEmpty() } ?: r.topLeft
}

/** Lines drawn over the 3D view with the camera of the 3D view. */
@Composable
fun SceneLines(camera: Camera, modifier: Modifier = Modifier, draw: SceneInk.() -> Unit) {
    val c = Bench.colors
    Canvas(modifier.fillMaxSize()) { SceneInk(this, camera, c).draw() }
}

/** The pens for lines over the 3D view. Places are millimeters, widths are dp. */
class SceneInk(val d: DrawScope, val cam: Camera, val c: Palette) {
    private fun px(v: Float) = with(d) { v.dp.toPx() }
    private val halo = c.sceneGround.copy(alpha = 0.55f)

    fun line(a: P3, b: P3, color: Color = c.sceneSize, width: Float = 1.25f, dash: Boolean = false, halo: Boolean = true) {
        val p = cam.at(a); val q = cam.at(b); val e = if (dash) PathEffect.dashPathEffect(floatArrayOf(px(5f), px(4f))) else null
        if (halo) d.drawLine(this.halo, p, q, px(width + 1.5f), StrokeCap.Butt)
        d.drawLine(color, p, q, px(width), StrokeCap.Butt, e)
    }

    private fun head(at: Offset, dir: Offset, color: Color, s: Float) {
        val n = hypot(dir.x, dir.y).coerceAtLeast(1e-4f); val u = dir / n
        d.drawPath(Path().apply { moveTo(at.x, at.y); lineTo(at.x - u.x * s - u.y * s * .36f, at.y - u.y * s + u.x * s * .36f); lineTo(at.x - u.x * s + u.y * s * .36f, at.y - u.y * s - u.x * s * .36f); close() }, color)
    }

    /** a size between two places with arrows at both ends; [out] is where its helping lines start */
    fun size(a: P3, b: P3, fromA: P3 = a, fromB: P3 = b, color: Color = c.sceneSize) {
        if (fromA != a) line(fromA, a, c.sceneSize.copy(alpha = 0.7f), 1f, halo = false)
        if (fromB != b) line(fromB, b, c.sceneSize.copy(alpha = 0.7f), 1f, halo = false)
        line(a, b, color, 1.25f)
        val p = cam.at(a); val q = cam.at(b); head(p, p - q, color, px(8f)); head(q, q - p, color, px(8f))
    }

    /** a handle to pull along a direction: a stem and a solid head */
    fun handle(at: P3, dir: P3, length: Float, color: Color = c.sceneHandle, on: Boolean = false) {
        val ink = if (on) c.sceneSelect else color
        val p = cam.at(at); val q = cam.at(at + dir * length)
        d.drawLine(halo, p, q, px(5f), StrokeCap.Butt); d.drawLine(ink, p, q, px(2.5f), StrokeCap.Butt)
        head(q + (q - p) / hypot(q.x - p.x, q.y - p.y).coerceAtLeast(1f) * px(7f), q - p, halo, px(18f)); head(q + (q - p) / hypot(q.x - p.x, q.y - p.y).coerceAtLeast(1f) * px(6f), q - p, ink, px(15f))
    }

    /** a small square that can be dragged: a corner, a point of a sketch */
    fun dot(at: P3, on: Boolean = false, size: Float = 9f) {
        val p = cam.at(at); val s = px(size)
        d.drawRect(halo, Offset(p.x - s / 2 - px(1.5f), p.y - s / 2 - px(1.5f)), Size(s + px(3f), s + px(3f)))
        d.drawRect(if (on) c.sceneSelect else c.sceneHandle, Offset(p.x - s / 2, p.y - s / 2), Size(s, s))
        if (!on) { val i = px(1.75f); d.drawRect(c.sceneGround, Offset(p.x - s / 2 + i, p.y - s / 2 + i), Size(s - 2 * i, s - 2 * i)) }
    }

    fun ring(center: P3, r: Float, axis: Char = 'z', color: Color = c.sceneSelect, width: Float = 2f, from: Float = 0f, to: Float = 360f, dash: Boolean = false, halo: Boolean = true) {
        val p = Path(); val n = 96
        for (i in 0..n) { val a = (from + (to - from) * i / n) * PI.toFloat() / 180f; val q = cam.at(on(center, r, a, axis)); if (i == 0) p.moveTo(q.x, q.y) else p.lineTo(q.x, q.y) }
        if (halo) d.drawPath(p, this.halo, style = Stroke(px(width + 1.5f)))
        d.drawPath(p, color, style = Stroke(px(width), pathEffect = if (dash) PathEffect.dashPathEffect(floatArrayOf(px(5f), px(4f))) else null))
    }

    /** the angles of a turning ring: a stroke every 15 degrees, a longer one every 45 */
    fun degrees(center: P3, r: Float, axis: Char = 'z', color: Color = c.sceneSize) {
        for (i in 0 until 24) { val a = i * 15 * PI.toFloat() / 180f; val l = if (i % 3 == 0) 1.10f else 1.05f; line(on(center, r, a, axis), on(center, r * l, a, axis), color, if (i % 3 == 0) 1.5f else 1f, halo = false) }
    }

    fun on(center: P3, r: Float, a: Float, axis: Char) = when (axis) { 'x' -> center + P3(0f, r * cos(a), r * sin(a)); 'y' -> center + P3(r * cos(a), 0f, r * sin(a)); else -> center + P3(r * cos(a), r * sin(a), 0f) }

    fun shape(points: List<P3>, fill: Color? = null, edge: Color? = null, width: Float = 1.75f, close: Boolean = true) {
        val p = Path(); points.forEachIndexed { i, q -> val o = cam.at(q); if (i == 0) p.moveTo(o.x, o.y) else p.lineTo(o.x, o.y) }; if (close) p.close()
        if (fill != null) d.drawPath(p, fill); if (edge != null) d.drawPath(p, edge, style = Stroke(px(width)))
    }

    /** everything between closed lines; a line inside another one is a hole */
    fun area(loops: List<List<P3>>, fill: Color) {
        val p = Path().apply { fillType = androidx.compose.ui.graphics.PathFillType.EvenOdd }
        for (l in loops) { l.forEachIndexed { i, q -> val o = cam.at(q); if (i == 0) p.moveTo(o.x, o.y) else p.lineTo(o.x, o.y) }; p.close() }
        d.drawPath(p, fill)
    }
    fun curve(points: List<P3>, color: Color, width: Float, dash: Boolean = false) {
        val p = Path(); points.forEachIndexed { i, q -> val o = cam.at(q); if (i == 0) p.moveTo(o.x, o.y) else p.lineTo(o.x, o.y) }
        d.drawPath(p, halo, style = Stroke(px(width + 1.5f)))
        d.drawPath(p, color, style = Stroke(px(width), pathEffect = if (dash) PathEffect.dashPathEffect(floatArrayOf(px(7f), px(5f))) else null))
    }

    /** the box a part would need, for one that is too large */
    fun box(lo: P3, hi: P3, color: Color, width: Float = 1.25f, dash: Boolean = false) {
        fun p(x: Int, y: Int, z: Int) = P3(if (x == 0) lo.x else hi.x, if (y == 0) lo.y else hi.y, if (z == 0) lo.z else hi.z)
        for (z in 0..1) { line(p(0, 0, z), p(1, 0, z), color, width, dash, false); line(p(1, 0, z), p(1, 1, z), color, width, dash, false); line(p(1, 1, z), p(0, 1, z), color, width, dash, false); line(p(0, 1, z), p(0, 0, z), color, width, dash, false) }
        for (x in 0..1) for (y in 0..1) line(p(x, y, 0), p(x, y, 1), color, width, dash, false)
    }

    fun hairline() = d.hair()
}

/** A size of the part, standing on the part. Tapping it opens the keys for a new number. */
@Composable
fun SizeTag(value: String, unit: String, name: String, onClick: () -> Unit, modifier: Modifier = Modifier, on: Boolean = false, lead: String? = null) {
    val c = Bench.colors
    Box(modifier.room(48.dp, 40.dp).press(onClick, label = "$name: $value $unit", fill = c.panel, edge = if (on) c.signal else c.edge, edgeWidth = if (on) 1.5.dp else 1.dp).height(28.dp).padding(horizontal = 8.dp), Alignment.Center) {
        Txt(numbers(value to unit).let { n -> if (lead == null) n else androidx.compose.ui.text.buildAnnotatedString { append(lead); append("\u00A0"); append(n) } }, style = Bench.type.strong, color = if (on) c.signalInk else c.ink, lines = 1)
    }
}

/** A round place to grab with a finger, larger than it looks. */
@Composable
fun Grip(name: String, modifier: Modifier = Modifier, on: Boolean = false, onClick: () -> Unit = {}) {
    val c = Bench.colors
    Box(modifier.room().press(onClick, label = name, fill = if (on) c.sceneSelect else c.panel, edge = if (on) c.panel else c.sceneHandle, edgeWidth = 2.dp, shape = Corner.mark).size(16.dp))
}

@Composable
fun BoxScope.SceneNote(text: String, at: Offset, tone: Tone? = null) {
    val c = Bench.colors
    Txt(text, Modifier.onScene(at, 0.5f, 1.3f).background(c.panel, Corner.control).border(Bench.outline, if (tone != null) toneColors(tone).first else c.edge, Corner.control).padding(horizontal = 8.dp, vertical = 4.dp), Bench.type.small, if (tone != null) toneColors(tone).first else c.ink)
}
