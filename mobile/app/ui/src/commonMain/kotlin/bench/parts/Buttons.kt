package bench.parts

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.layout
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import bench.icons.Ico
import bench.icons.Icons
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Gap
import bench.theme.Side
import bench.theme.line

/** Keeps room for a finger around something drawn smaller; touches in that room count for what is inside. */
fun Modifier.room(width: Dp = 48.dp, height: Dp = 48.dp): Modifier = layout { m, c ->
    val p = m.measure(c.copy(minWidth = 0, minHeight = 0))
    val w = maxOf(p.width, width.roundToPx()).coerceIn(c.minWidth, c.maxWidth)
    val h = maxOf(p.height, height.roundToPx()).coerceIn(c.minHeight, c.maxHeight)
    layout(w, h) { p.place((w - p.width) / 2, (h - p.height) / 2) }
}

/** The one main action of the moment: the only large area in the main color. [end] is what it is about: a time, a printer. */
@Composable
fun MainAction(
    text: String, onClick: () -> Unit, modifier: Modifier = Modifier, icon: ImageVector? = null, end: AnnotatedString? = null, enabled: Boolean = true, height: Dp = 56.dp,
) {
    val c = Bench.colors
    Row(
        modifier.heightIn(min = height).press(onClick, enabled = enabled, fill = if (enabled) c.main else c.raised, hover = c.mainHover, pressed = c.mainPress,
            edge = if (enabled) c.signal else c.line, ring = c.onMain).padding(horizontal = if (height < 50.dp) Gap.m else Gap.l, vertical = if (height < 50.dp) 2.dp else Gap.s),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        val on = if (enabled) c.onMain else c.inkOff
        if (icon != null) { Ico(icon, size = if (height < 50.dp) 20.dp else 24.dp, color = on); Spacer(Modifier.width(if (height < 50.dp) Gap.s else Gap.m)) }
        Txt(text, Modifier.weight(1f), if (height < 50.dp) Bench.type.strong else Bench.type.title, on, if (height < 50.dp) 1 else 2)
        if (end != null) { Spacer(Modifier.width(Gap.m)); Txt(end, style = Bench.type.strong, color = on, lines = 1) }
    }
}

/** The main action while the app works on it: how far it is, and the way to stop it. */
@Composable
fun MainBusy(text: String, percent: Int, onStop: () -> Unit, modifier: Modifier = Modifier, stop: String = "Stop", height: Dp = 56.dp) {
    val c = Bench.colors
    Box(modifier.heightIn(min = height).clip(Corner.control).background(c.raised).line(c.line, Side.Top)) {
        Box(Modifier.matchParentSize()) {
            Box(Modifier.fillMaxHeight().fillMaxWidth(percent / 100f).background(c.mainSoft).line(c.signal, Side.Bottom, Side.End))
        }
        Row(Modifier.fillMaxWidth().heightIn(min = height).padding(start = if (height < 50.dp) Gap.m else Gap.l), verticalAlignment = Alignment.CenterVertically) {
            Txt(text, Modifier.weight(1f).semantics { progressBarRangeInfo = ProgressBarRangeInfo(percent / 100f, 0f..1f) }, if (height < 50.dp) Bench.type.strong else Bench.type.title, lines = 1)
            Num("$percent", "%", style = if (height < 50.dp) Bench.type.strong else Bench.type.read)
            Spacer(Modifier.width(Gap.s))
            Btn(stop, onStop, kind = BtnKind.Quiet, icon = Icons.Close)
        }
    }
}

enum class BtnKind { Line, Quiet, Danger }

/** Any other button: a thin outline or none, never a filled area. */
@Composable
fun Btn(
    text: String, onClick: () -> Unit, modifier: Modifier = Modifier, icon: ImageVector? = null, kind: BtnKind = BtnKind.Line, enabled: Boolean = true,
    end: ImageVector? = null, on: Boolean = false,
) {
    val c = Bench.colors
    val ink = when { !enabled -> c.inkOff; kind == BtnKind.Danger -> c.bad; else -> c.ink }
    val edge = when { kind == BtnKind.Quiet -> Color.Transparent; !enabled -> c.line; on -> c.signal; kind == BtnKind.Danger -> c.bad; else -> c.edge }
    Row(
        modifier.room(0.dp).press(onClick, enabled = enabled, edge = edge, fill = if (on) c.mainSoft else Color.Transparent, selected = if (on) true else null)
            .heightIn(min = 40.dp).padding(start = if (icon != null) 10.dp else 14.dp, end = if (end != null) 8.dp else 14.dp, top = 6.dp, bottom = 6.dp),
        horizontalArrangement = Arrangement.Center, verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) { Ico(icon, size = 20.dp, color = ink); Spacer(Modifier.width(Gap.s)) }
        Txt(text, style = Bench.type.strong, color = ink, lines = 1)
        if (end != null) { Spacer(Modifier.width(Gap.xs)); Ico(end, size = 18.dp, color = Bench.colors.ink3) }
    }
}

/** A button that is only an icon. [label] is what it does; it is read aloud and shown when the mouse rests on it. */
@Composable
fun IconBtn(
    icon: ImageVector, label: String, onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true, on: Boolean = false, size: Dp = 40.dp,
    color: Color = Bench.colors.ink,
) = Tip(label) {
    val c = Bench.colors
    Box(
        modifier.room().press(onClick, label = label, enabled = enabled, fill = if (on) c.mainSoft else Color.Transparent, edge = if (on) c.signal else Color.Transparent,
            selected = if (on) true else null).size(size),
        Alignment.Center,
    ) { Ico(icon, size = 22.dp, color = if (enabled) color else c.inkOff) }
}

/** A link inside a text or at the end of a row. */
@Composable
fun Link(text: String, onClick: () -> Unit, modifier: Modifier = Modifier, icon: ImageVector? = null, color: Color = Bench.colors.signalInk) {
    Row(modifier.room(0.dp).press(onClick).padding(horizontal = Gap.xs, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Txt(text, style = Bench.type.strong, color = color, lines = 1)
        if (icon != null) { Spacer(Modifier.width(Gap.xs)); Ico(icon, size = 16.dp, color = color) }
    }
}

@Composable
fun RowScope.Push() = Spacer(Modifier.weight(1f))
