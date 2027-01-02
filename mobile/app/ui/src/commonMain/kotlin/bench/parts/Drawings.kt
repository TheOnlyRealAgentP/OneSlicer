package bench.parts

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Spacer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import bench.platform.drawingMarks
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Palette

/** What a setting does, drawn like in a machining handbook. Every line of it comes from lookkit/src/drawings.rs, the same for the app, the page and the wiki. */
enum class Draw {
    Layer, FirstLayer, Walls, WallKind, Seam, TopLayers, BottomLayers, TopPattern, Ironing, InfillAmount, InfillPattern, Supports, SupportKind, SupportAngle,
    SupportPlace, SupportGap, SupportFace, Brim, Skirt, Raft, Foot, Plate, SpeedOuter, SpeedInner, SpeedInfill, SpeedFirst, SpeedTravel, HeatNozzle, HeatBed, Fan, Flow, MaxFlow,
    Pullback, Fuzzy, Vase, Order, Tower, HoleSize, Dome, Strength,
    LineWidth, Bridge, Overhang, WallOrder, Arcs, Anchor, Detour, OneWallTop, ThinWall, ExtraWall, Tall, Lighter, Tips, None,
    /** the extras of Easy, in their order: lookkit/src/easy.rs, EXTRAS */
    Extra,
    /** the page Device: where the nozzle is over the plate (value and second: shares from the front left; choice: 1 X is homed, 2 Y, 3 both), and a fan
     * (value: percent; choice: 0 at the nozzle, 1 at the side, 2 out of the housing) */
    Head, Fans,
}

/** The drawing of a setting at its present [value]. [big] ones carry their measures as numbers. [choice]: which of several kinds. */
@Composable
fun Drawing(what: Draw, value: Float, modifier: Modifier = Modifier, big: Boolean = false, choice: Int = 0, text: String = "", second: Float = 0f, frame: Boolean = true) =
    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
        val c = Bench.colors; val m = rememberTextMeasurer(); val style = Bench.type.small
        // worked out once for a size and a value, not for every frame
        Spacer((if (frame) modifier.background(c.field, Corner.control).border(Bench.outline, c.line, Corner.control) else modifier).clipToBounds().drawWithCache {
            val dot = 1f / density; val w = size.width * dot; val h = size.height * dot
            val marks = if (what == Draw.None || w < 4 || h < 4) emptyList() else Known.of(Asked(what, value, choice, second, text, w, h, big, dot))
            onDrawBehind { scale(density, density, Offset.Zero) { show(marks, c, m, style, dot) } }
        })
    }

private data class Asked(val what: Draw, val value: Float, val choice: Int, val second: Float, val text: String, val w: Float, val h: Float, val big: Boolean, val dot: Float)
/** the last drawings: a list that is scrolled asks for the same ones again and again. Only the screen's own thread comes here. */
private object Known {
    private val last = object : LinkedHashMap<Asked, List<Mark>>(64, 0.75f, true) { override fun removeEldestEntry(e: MutableMap.MutableEntry<Asked, List<Mark>>) = size > 160 }
    private val looks = object : LinkedHashMap<Triple<String, Float, Float>, List<Mark>>(64, 0.75f, true) { override fun removeEldestEntry(e: MutableMap.MutableEntry<Triple<String, Float, Float>, List<Mark>>) = size > 60 }
    fun look(text: String, w: Float, h: Float) = looks.getOrPut(Triple(text, w, h)) { read(bench.theme.Looks.picture(text, w, h)) }
    fun of(q: Asked) = last.getOrPut(q) { read(with(q) { drawingMarks(what.name, value, choice, second, text, w, h, big, dot) }) }
}

/** The program in small in a look ([text]: its id or its lines), in the colors, corners and letters of that look. */
@Composable
fun LookPicture(text: String, dark: Boolean, modifier: Modifier = Modifier) = CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
    val made = bench.theme.Looks.made(text, dark); val m = rememberTextMeasurer()
    val full = if (made == null) "" else bench.theme.Looks.presets.firstOrNull { it.id == text }?.text ?: text
    val style = Bench.type.small.copy(fontFamily = bench.theme.sansFamily(bench.theme.Theme.of(full)["letters"]))
    Spacer(modifier.clipToBounds().drawWithCache {
        val dot = 1f / density; val marks = if (made == null) emptyList() else Known.look(text, size.width * dot, size.height * dot)
        onDrawBehind { if (made != null) scale(density, density, Offset.Zero) { show(marks, made.palette, m, style, dot) } }
    })
}

/** One line of what lookkit tells: lengths in dp, colors as roles of the scheme. */
private class Mark(val kind: Char, val tint: String, val share: Float, val path: Path?, val width: Float = 0f, val dash: PathEffect? = null, val x: Float = 0f, val y: Float = 0f, val at: Float = 0f, val size: Float = 0f, val text: String = "", val marks: List<Mark> = emptyList(), val to: String = "", val toShare: Float = 1f, val ends: List<Float> = emptyList())

private fun read(told: String): List<Mark> {
    val open = ArrayDeque<Pair<Path, MutableList<Mark>>>(); val all = mutableListOf<Mark>()
    fun path(d: String) = PathParser().parsePathString(d).toPath()
    for (line in told.lineSequence()) {
        if (line.isEmpty()) continue
        val t = line.split('\t'); fun n(i: Int) = t[i].toFloat()
        val to = open.lastOrNull()?.second ?: all
        when (t[0]) {
            "F" -> to += Mark('F', t[1], n(2), path(t[3]))
            "L" -> to += Mark('L', t[1], n(2), path(t[6]), n(3), if (n(4) > 0) PathEffect.dashPathEffect(floatArrayOf(n(4), n(5))) else null)
            "T" -> to += Mark('T', t[1], n(2), null, x = n(3), y = n(4), at = n(5), size = n(6), text = t[7])
            "G" -> to += Mark('G', t[1], n(2), path(t[9]), to = t[3], toShare = n(4), ends = listOf(n(5), n(6), n(7), n(8)))
            "(" -> open += path(t[1]) to mutableListOf()
            ")" -> { val (at, inner) = open.removeLast(); (open.lastOrNull()?.second ?: all) += Mark('(', "", 1f, at, marks = inner) }
        }
    }
    return all
}

private fun DrawScope.show(marks: List<Mark>, c: Palette, m: TextMeasurer, style: TextStyle, dot: Float) {
    fun ink(name: String) = if (name == "black") Color.Black else c.role(name)
    for (x in marks) when (x.kind) {
        'G' -> drawPath(x.path!!, Brush.linearGradient(listOf(ink(x.tint).copy(alpha = x.share), ink(x.to).copy(alpha = x.toShare)), Offset(x.ends[0], x.ends[1]), Offset(x.ends[2], x.ends[3])))
        'F' -> drawPath(x.path!!, ink(x.tint).copy(alpha = x.share))
        // the finest line is a whole number of dots
        'L' -> drawPath(x.path!!, ink(x.tint).copy(alpha = x.share), style = Stroke(if (x.width == 1f) kotlin.math.floor(1f / dot + 0.01f).coerceAtLeast(1f) * dot else x.width, join = StrokeJoin.Miter, pathEffect = x.dash))
        '(' -> clipPath(x.path!!) { show(x.marks, c, m, style, dot) }
        else -> {
            val l = m.measure(x.text, style.copy(fontSize = x.size.sp, lineHeight = x.size.sp)); val w = l.size.width * dot; val h = l.size.height * dot
            scale(dot, dot, Offset(x.x - w * x.at, x.y - h / 2)) { drawText(l, ink(x.tint), Offset(x.x - w * x.at, x.y - h / 2)) }
        }
    }
}
