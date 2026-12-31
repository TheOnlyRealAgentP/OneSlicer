package bench.parts

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import bench.icons.Icons
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Gap
import bench.theme.Side
import bench.theme.line
import kotlinx.coroutines.delay

/** One thing to do. [target] is the name of a control (see [lessonTarget]) or of a place in the 3D view. */
@Immutable
class LessonStep(val target: String?, val title: String, val text: String, /** false: goes on with "Next" */ val waits: Boolean = true)

/** Where the things are that a lesson can point at. Controls report themselves, the 3D view adds its own places. */
class LessonPlaces {
    val at = mutableStateMapOf<String, Rect>()
    /** the thing a guide speaks of: whatever carries this name scrolls itself into sight */
    var wanted by mutableStateOf<String?>(null)
}

val LocalLessonPlaces = staticCompositionLocalOf { LessonPlaces() }

/** Gives a control a name for lessons. */
@Composable
fun Modifier.lessonTarget(name: String): Modifier {
    val p = LocalLessonPlaces.current
    androidx.compose.runtime.DisposableEffect(p, name) { onDispose { p.at.remove(name) } }
    val sight = remember { BringIntoViewRequester() }
    val wanted = p.wanted == name
    LaunchedEffect(wanted) { if (wanted) sight.bringIntoView() }
    return bringIntoViewRequester(sight).onGloballyPositioned { p.at[name] = it.boundsInRoot() }
}

/**
 * The outline around the thing that is meant. It lies over everything, also over the 3D view, takes no touches, and the
 * rest of the screen stays usable: a lesson waits, it never locks. It beats three times when something new is meant ([what]),
 * and again after a while; in between it rests, so a page that waits costs nothing.
 */
@Composable
fun LessonMark(at: Rect, modifier: Modifier = Modifier, what: String = "") {
    val c = Bench.colors
    val still = Bench.motion.still
    val beating = remember { Animatable(if (still) 0.35f else 1f) }
    LaunchedEffect(what, still) {
        if (still) { beating.snapTo(0.35f); return@LaunchedEffect }
        while (true) { repeat(3) { beating.snapTo(0f); beating.animateTo(1f, tween(1400)) }; delay(6000) }
    }
    Canvas(modifier.fillMaxSize()) {
        val p = 5.dp.toPx(); val w = 2.dp.toPx(); val r = Rect(at.left - p, at.top - p, at.right + p, at.bottom + p)
        // the rest steps back a little
        val dim = Color.Black.copy(alpha = 0.34f)
        drawRect(dim, Offset.Zero, Size(size.width, r.top.coerceAtLeast(0f))); drawRect(dim, Offset(0f, r.bottom), Size(size.width, (size.height - r.bottom).coerceAtLeast(0f)))
        drawRect(dim, Offset(0f, r.top), Size(r.left.coerceAtLeast(0f), r.height)); drawRect(dim, Offset(r.right, r.top), Size((size.width - r.right).coerceAtLeast(0f), r.height))
        drawRoundRect(c.signal, r.topLeft, r.size, CornerRadius(4.dp.toPx()), style = Stroke(w))
        val beat = beating.value; val g = 12.dp.toPx() * beat
        drawRoundRect(c.signal.copy(alpha = (1 - beat) * 0.7f), Offset(r.left - g, r.top - g), Size(r.width + 2 * g, r.height + 2 * g), CornerRadius(4.dp.toPx() + g), style = Stroke(1.25.dp.toPx()))
    }
}

/** How far a lesson is: one stroke a step, like the layers of a print. */
@Composable
fun LessonProgress(step: Int, of: Int, modifier: Modifier = Modifier) = Row(modifier.semantics { progressBarRangeInfo = ProgressBarRangeInfo(step / of.toFloat(), 0f..1f) }, Arrangement.spacedBy(3.dp)) {
    val c = Bench.colors
    for (i in 1..of) Box(Modifier.weight(1f).height(3.dp).background(if (i < step) c.ink3 else if (i == step) c.signal else c.line))
}

/** The card of a lesson. It says one thing, waits until it is done, and can be left at any time. */
@Composable
fun LessonCard(lesson: String, step: Int, of: Int, now: LessonStep, waiting: String?, onLeave: () -> Unit, onSkip: () -> Unit, modifier: Modifier = Modifier, onNext: (() -> Unit)? = null, narrow: Boolean = false) {
    val c = Bench.colors
    Column(modifier.floating(c.edge, raised = true).semantics { paneTitle = "Lesson: $lesson"; liveRegion = LiveRegionMode.Polite }) {
        Row(Modifier.fillMaxWidth().line(c.line, Side.Bottom).padding(start = Gap.l), verticalAlignment = Alignment.CenterVertically) {
            Txt(lesson, Modifier.weight(1f), Bench.type.small, c.ink3, 1)
            Num("$step", "of $of", style = Bench.type.small, color = c.ink2)
            IconBtn(Icons.Close, "Leave the lesson. It waits here for you", onLeave, size = 36.dp, color = c.ink2)
        }
        LessonProgress(step, of, Modifier.fillMaxWidth().padding(horizontal = Gap.l).padding(top = Gap.m))
        Column(Modifier.padding(horizontal = Gap.l).padding(top = Gap.m)) {
            Title(now.title)
            Txt(now.text, Modifier.padding(top = Gap.xs), color = c.ink2)
        }
        Row(Modifier.fillMaxWidth().padding(start = Gap.l, end = Gap.s, top = Gap.xs, bottom = Gap.xs), verticalAlignment = Alignment.CenterVertically) {
            if (waiting != null) Txt(waiting, Modifier.weight(1f), Bench.type.note, c.signalInk) else Spacer(Modifier.weight(1f))
            if (onNext != null) Btn("Next", onNext) else Btn("Skip", onSkip, kind = BtnKind.Quiet)
        }
    }
}
