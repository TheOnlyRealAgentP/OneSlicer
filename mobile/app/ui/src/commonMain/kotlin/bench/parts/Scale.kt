package bench.parts

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.foundation.gestures.verticalDrag
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import bench.model.number
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.hair
import kotlin.math.abs
import kotlin.math.roundToInt

/** The marks of a scale: a short one every [step], a long one with its number every [label] steps. */
@Immutable
class Marks(val from: Float, val to: Float, val step: Float, val label: Int, val text: (Float) -> String)

/** the pointer of all scales: a line with a small arrow, like on a caliper */
private fun DrawScope.needle(x: Float, color: Color) {
    val w = 2.dp.toPx(); val a = 5.dp.toPx()
    drawRect(color, Offset(x - w / 2, 0f), Size(w, size.height))
    drawPath(Path().apply { moveTo(x - a, 0f); lineTo(x + a, 0f); lineTo(x, a * 1.3f); close() }, color)
}

private fun DrawScope.label(m: TextMeasurer, text: String, at: Offset, style: TextStyle, color: Color, alignX: Float = 0.5f, alignY: Float = 0.5f) {
    val l = m.measure(text, style)
    drawText(l, color, Offset(at.x - l.size.width * alignX, at.y - l.size.height * alignY))
}

/**
 * A value on a scale, dragged like the slide of a caliper. The little open mark shows what the printer's maker suggests.
 * Numbers keep their direction in every language, so the scale does too.
 */
@Composable
fun Scale(
    value: Float, marks: Marks, onChange: (Float) -> Unit, name: String, modifier: Modifier = Modifier, suggested: Float? = null, say: String = marks.text(value), height: Dp = 48.dp, snap: Boolean = true,
) = CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
    val c = Bench.colors
    val m = rememberTextMeasurer()
    val style = Bench.type.small
    val pad = 20.dp
    fun fit(v: Float) = (if (snap) marks.from + ((v - marks.from) / marks.step).roundToInt() * marks.step else v).coerceIn(marks.from, marks.to)
    Canvas(
        modifier.fillMaxWidth().height(height).keyFocus().background(c.field, Corner.control).border(Bench.outline, c.edge, Corner.control)
            .semantics {
                contentDescription = name; stateDescription = say
                progressBarRangeInfo = ProgressBarRangeInfo(value, marks.from..marks.to)
                setProgress { onChange(fit(it)); true }
            }
            .onKeyEvent {
                if (it.type != KeyEventType.KeyDown) false else when (it.key) {
                    Key.DirectionRight, Key.DirectionUp -> { onChange(fit(value + marks.step)); true }
                    Key.DirectionLeft, Key.DirectionDown -> { onChange(fit(value - marks.step)); true }
                    else -> false
                }
            }
            .pointerInput(marks) {
                val p = pad.toPx()
                fun set(x: Float) = onChange(fit(marks.from + ((x - p) / (size.width - 2 * p)) * (marks.to - marks.from)))
                awaitEachGesture { val d = awaitFirstDown(); set(d.position.x); horizontalDrag(d.id) { it.consume(); set(it.position.x) } }
            },
    ) {
        val p = pad.toPx(); val h = hair(); val w = size.width - 2 * p
        fun x(v: Float) = p + (v - marks.from) / (marks.to - marks.from) * w
        val n = ((marks.to - marks.from) / marks.step).roundToInt()
        for (i in 0..n) {
            val v = marks.from + i * marks.step
            val long = i % marks.label == 0
            val t = (if (long) 11.dp else 6.dp).toPx()
            drawRect(if (long) c.ink3 else c.edge, Offset(x(v).roundToInt().toFloat(), size.height - t - h), Size(h, t))
            // the needle never strikes a number out
            if (long && kotlin.math.abs(x(v) - x(value)) > m.measure(marks.text(v), style).size.width / 2f + 2.dp.toPx()) {
                // words at the ends stay inside of the frame
                val half = m.measure(marks.text(v), style).size.width / 2f; val side = 8.dp.toPx() + half
                label(m, marks.text(v), Offset(if (side * 2 > size.width) x(v) else x(v).coerceIn(side, size.width - side), size.height - 21.dp.toPx()), style, c.ink3)
            }
        }
        drawRect(c.signal, Offset(p, size.height - 2.dp.toPx() - h), Size((x(value) - p).coerceAtLeast(0f), 2.dp.toPx()))
        if (suggested != null) {
            val sx = x(suggested); val a = 4.dp.toPx(); val b = size.height - h
            drawPath(Path().apply { moveTo(sx - a, b); lineTo(sx + a, b); lineTo(sx, b - a * 1.4f); close() }, c.ink2)
        }
        needle(x(value), c.signal)
    }
}

/**
 * The height of the print as an upright scale beside the 3D view. [to] is the layer shown last; the tag at the needle
 * says it in millimeters and as a layer.
 */
@Composable
fun LayerScale(
    layers: Int, layerHeight: Float, to: Int, onTo: (Int) -> Unit, modifier: Modifier = Modifier, top: Float = to * layerHeight, from: Int = 1, onFrom: ((Int) -> Unit)? = null, stops: List<Int> = emptyList(), width: Dp = 60.dp,
) {
    val c = Bench.colors
    val m = rememberTextMeasurer()
    val style = Bench.type.small
    val edge = 18.dp
    BoxWithConstraints(modifier.width(width)) {
        // what the needle points at, beside it, over the 3D view
        val y = edge + (maxHeight - edge * 2) * (1 - (to - 1f) / (layers - 1).coerceAtLeast(1))
        Column(Modifier.layout { m, c -> val p = m.measure(androidx.compose.ui.unit.Constraints()); layout(0, 0) { p.placeRelative(-p.width - 6.dp.roundToPx(), (y.roundToPx() - p.height / 2).coerceIn(0, maxOf(0, maxHeight.roundToPx() - p.height))) } }.floating(c.signal).padding(horizontal = 9.dp, vertical = 4.dp), horizontalAlignment = Alignment.End) {
            Num("$to", "of $layers", style = Bench.type.strong); Num(number(top, 1), "mm", style = Bench.type.small, color = c.ink2)
        }
        Canvas(
            Modifier.fillMaxSize().keyFocus().background(c.panel, Corner.control).border(Bench.outline, c.line, Corner.control)
                .semantics {
                    contentDescription = "Layer shown last"; stateDescription = "Layer $to of $layers"
                    progressBarRangeInfo = ProgressBarRangeInfo(to.toFloat(), 1f..layers.toFloat())
                    setProgress { onTo(it.roundToInt().coerceIn(from, layers)); true }
                }
                .onKeyEvent {
                    if (it.type != KeyEventType.KeyDown) false else when (it.key) {
                        Key.DirectionUp -> { onTo((to + 1).coerceAtMost(layers)); true }
                        Key.DirectionDown -> { onTo((to - 1).coerceAtLeast(from)); true }
                        Key.PageUp -> { onTo((to + 10).coerceAtMost(layers)); true }
                        Key.PageDown -> { onTo((to - 10).coerceAtLeast(from)); true }
                        else -> false
                    }
                }
                .pointerInput(layers, from, to) {
                    val p = edge.toPx()
                    fun layer(y: Float) = (1 + (1 - (y - p) / (size.height - 2 * p)) * (layers - 1)).roundToInt()
                    awaitEachGesture {
                        val d = awaitFirstDown()
                        val low = onFrom != null && abs(layer(d.position.y) - from) < abs(layer(d.position.y) - to)
                        fun set(y: Float) = if (low) onFrom(layer(y).coerceIn(1, to)) else onTo(layer(y).coerceIn(from, layers))
                        set(d.position.y); verticalDrag(d.id) { it.consume(); set(it.position.y) }
                    }
                },
        ) {
            val p = edge.toPx(); val h = hair(); val len = size.height - 2 * p
            fun y(layer: Int) = p + (1 - (layer - 1f) / (layers - 1).coerceAtLeast(1)) * len
            val total = layers * layerHeight
            // marks every 1, 2, 5, 10 ... mm, never closer than 7 dp
            val step = listOf(0.2f, 0.5f, 1f, 2f, 5f, 10f, 20f, 50f).first { it / total * len >= 7.dp.toPx() || it == 50f }
            val every = if (step in listOf(0.2f, 1f, 2f, 10f)) 5 else 4
            var i = 0
            while (i * step <= total + 0.001f) {
                val yy = p + (1 - i * step / total) * len
                val long = i % every == 0
                val t = (if (long) 12.dp else 6.dp).toPx()
                drawRect(if (long) c.ink3 else c.edge, Offset(size.width - t - h, yy.roundToInt().toFloat()), Size(t, h))
                if (long && abs(yy - y(to)) > 8.dp.toPx() && (onFrom == null || abs(yy - y(from)) > 8.dp.toPx())) { val v = i * step; label(m, if (step * every < 1) "${(v * 10).roundToInt() / 10f}" else "${v.roundToInt()}", Offset(size.width - 18.dp.toPx(), yy), style, c.ink3, 1f) }
                i++
            }
            // the part that is shown
            val a = y(to); val b = y(from)
            drawRect(c.signal, Offset(size.width - 2.dp.toPx() - h, a), Size(2.dp.toPx(), b - a))
            for (s in stops) { val ys = y(s); drawRect(c.info, Offset(h, ys - 1.dp.toPx()), Size(size.width * 0.45f, 2.dp.toPx())) }
            for (v in if (onFrom != null) listOf(from, to) else listOf(to)) {
                val yy = y(v); val k = 5.dp.toPx()
                drawRect(c.signal, Offset(0f, yy - 1.dp.toPx()), Size(size.width, 2.dp.toPx()))
                drawPath(Path().apply { moveTo(0f, yy - k); lineTo(0f, yy + k); lineTo(k * 1.3f, yy); close() }, c.signal)
            }
        }
    }
}
