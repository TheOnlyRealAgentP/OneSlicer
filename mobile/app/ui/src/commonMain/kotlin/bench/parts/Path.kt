package bench.parts

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.unit.dp
import bench.icons.Ico
import bench.icons.Icons
import bench.model.Step
import bench.theme.Bench
import bench.theme.Gap

/** Where a station of the path stands. */
enum class Stand { Ahead, Done, Busy, Problem }

@Immutable
class Station(val step: Step, val name: String, val value: AnnotatedString, val stand: Stand)

/**
 * The path every print takes: Model, Settings, Preview, Print. It is one line with four stations that is always in sight,
 * and at the same time the readout of the job: what is on the plate, how it will be made, how long it takes, where it goes.
 */
@Composable
fun PathBar(stations: List<Station>, here: Step, onGo: (Step) -> Unit, modifier: Modifier = Modifier, tight: Boolean = false) {
    Row(modifier.background(Bench.colors.frame)) {
        for (s in stations) StationCell(s, here, onGo, Modifier.weight(1f).fillMaxHeight().lessonTarget("station:${s.step.name}"), tight)
    }
}

/** The path as a rail, for a phone on its side. */
@Composable
fun PathRail(stations: List<Station>, here: Step, onGo: (Step) -> Unit, modifier: Modifier = Modifier) {
    Column(modifier.background(Bench.colors.frame)) {
        for (s in stations) StationCell(s, here, onGo, Modifier.weight(1f).fillMaxWidth().lessonTarget("station:${s.step.name}"), tight = true, upright = true)
    }
}

@Composable
private fun StationCell(s: Station, here: Step, onGo: (Step) -> Unit, modifier: Modifier, tight: Boolean, upright: Boolean = false) {
    val c = Bench.colors
    val on = s.step == here
    val track = if (on) c.signal else if (s.step < here || s.stand == Stand.Done) c.ink3 else c.line
    val say = when (s.stand) { Stand.Done -> "done"; Stand.Busy -> "working"; Stand.Problem -> "needs attention"; Stand.Ahead -> "ahead" }
    Column(
        modifier.press({ onGo(s.step) }, role = Role.Tab, selected = on, state = say, fill = if (on) c.panel else androidx.compose.ui.graphics.Color.Transparent, shape = androidx.compose.ui.graphics.RectangleShape)
            .drawWithContent {
                drawContent()
                val w = if (on) 3.dp.toPx() else 2.dp.toPx()
                val rtl = layoutDirection == androidx.compose.ui.unit.LayoutDirection.Rtl
                if (upright) drawRect(track, Offset(if (rtl) size.width - w else 0f, 0f), Size(w, size.height - 2.dp.toPx()))
                else { val gap = 2.dp.toPx(); drawRect(track, Offset(if (rtl) gap else 0f, 0f), Size(size.width - gap, w)) }
            }
            .padding(start = if (tight) 9.dp else Gap.l, end = if (tight) 4.dp else Gap.s),
        Arrangement.Center,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Txt(s.name, style = if (tight) Bench.type.small else Bench.type.strong, color = if (on || s.stand != Stand.Ahead) c.ink else c.ink2, lines = 1)
            when (s.stand) {
                Stand.Done -> if (!tight || !upright) { Spacer(Modifier.width(5.dp)); Ico(Icons.Check, size = if (tight) 13.dp else 15.dp, color = c.ink3) }
                Stand.Problem -> { Spacer(Modifier.width(5.dp)); Ico(Icons.Warn, size = if (tight) 13.dp else 15.dp, color = c.warn) }
                else -> {}
            }
        }
        Txt(s.value, style = if (tight) Bench.type.small else Bench.type.note, color = if (on) c.ink2 else c.ink3, lines = 1)
    }
}

/** Three depths of the same app. Changing it never changes a value. */
@Composable
fun <T> ModeSwitch(modes: List<Pair<T, String>>, now: T, onMode: (T) -> Unit, modifier: Modifier = Modifier) =
    Segments(modes.map { it.second }, modes.indexOfFirst { it.first == now }, { onMode(modes[it].first) }, modifier, height = 34.dp, even = false)

/** A small key to the state of something: a square that is full, half or empty, always beside a word. */
@Composable
fun StateMark(tone: Tone, modifier: Modifier = Modifier) = Box(modifier.size(8.dp).background(toneColors(tone).first))

@Composable
fun Readout(name: String, value: AnnotatedString, modifier: Modifier = Modifier, style: androidx.compose.ui.text.TextStyle = Bench.type.value) =
    Column(modifier.heightIn(min = 44.dp), Arrangement.Center) {
        Txt(name, style = Bench.type.small, color = Bench.colors.ink3, lines = 1)
        Txt(value, style = style, lines = 1)
    }
