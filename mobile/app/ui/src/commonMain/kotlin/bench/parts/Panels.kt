package bench.parts

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import bench.icons.Ico
import bench.icons.Icons
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Gap
import bench.theme.Side
import bench.theme.line

/** The head of a panel: its name, what belongs to it on the right. */
@Composable
fun PanelHead(title: String, modifier: Modifier = Modifier, note: String? = null, end: @Composable RowScope.() -> Unit = {}) =
    Row(modifier.fillMaxWidth().heightIn(min = 48.dp).padding(start = Gap.l, end = Gap.s), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Title(title)
            if (note != null) Txt(note, style = Bench.type.note, color = Bench.colors.ink2, lines = 1)
        }
        end()
    }

/** A panel at the side of the window: flush with the edges, told apart by its gray and a hairline. [side] is where the 3D view is. */
@Composable
fun SidePanel(name: String, modifier: Modifier = Modifier, side: Side = Side.Start, head: (@Composable () -> Unit)? = null, foot: (@Composable () -> Unit)? = null, scroll: ScrollState? = rememberScrollState(), content: @Composable ColumnScope.() -> Unit) {
    val c = Bench.colors
    Column(modifier.fillMaxHeight().background(c.panel).line(c.line, side).semantics { paneTitle = name; isTraversalGroup = true }) {
        if (head != null) Box(Modifier.line(c.line, Side.Bottom)) { head() }
        Column(Modifier.weight(1f).then(if (scroll != null) Modifier.verticalScroll(scroll) else Modifier), content = content)
        if (foot != null) Box(Modifier.fillMaxWidth().line(c.line, Side.Top)) { foot() }
    }
}

/** The same panel on a phone: it comes up from the bottom, the model stays in sight above it. */
@Composable
fun BottomSheet(name: String, modifier: Modifier = Modifier, onDrag: (() -> Unit)? = null, head: (@Composable () -> Unit)? = null, scroll: ScrollState? = rememberScrollState(), content: @Composable ColumnScope.() -> Unit) {
    val c = Bench.colors
    Column(modifier.fillMaxWidth().clip(Corner.sheet).background(c.panel).line(c.line, Side.Top).semantics { paneTitle = name; isTraversalGroup = true }) {
        Box(Modifier.fillMaxWidth().height(14.dp).then(if (onDrag != null) Modifier.press(onDrag, label = "Larger or smaller") else Modifier), Alignment.Center) {
            Box(Modifier.size(36.dp, 3.dp).background(c.edge, Corner.mark))
        }
        if (head != null) Box(Modifier.line(c.line, Side.Bottom)) { head() }
        Column(Modifier.weight(1f, fill = false).then(if (scroll != null) Modifier.verticalScroll(scroll) else Modifier), content = content)
    }
}

/** A surface with something under it that also takes touches (the 3D view): what is meant for the surface stays there. */
fun Modifier.solid(): Modifier = pointerInput(Unit) {}

/** Something that floats over the 3D view: small, exact, with a thin outline. */
@Composable
fun Modifier.floating(edge: Color = Bench.colors.line, raised: Boolean = false): Modifier =
    solid().shadow(if (Bench.dark) 6.dp else 4.dp, Corner.card, clip = false).background(if (raised) Bench.colors.raised else Bench.colors.panel, Corner.card).border(Bench.outline, edge, Corner.card)

@Composable
fun Hair(modifier: Modifier = Modifier) = Spacer(modifier.fillMaxWidth().height(1.dp).line(Bench.colors.line, Side.Bottom))

@Composable
fun Upright(height: Dp = 24.dp, modifier: Modifier = Modifier) = Spacer(modifier.width(1.dp).height(height).line(Bench.colors.line, Side.Start))

enum class Tone { Good, Info, Warn, Bad }

@Composable
fun toneColors(t: Tone): Pair<Color, Color> = Bench.colors.let { when (t) { Tone.Good -> it.good to it.goodSoft; Tone.Info -> it.info to it.infoSoft; Tone.Warn -> it.warn to it.warnSoft; Tone.Bad -> it.bad to it.badSoft } }

fun toneIcon(t: Tone): ImageVector = when (t) { Tone.Good -> Icons.Good; Tone.Info -> Icons.Info; Tone.Warn -> Icons.Warn; Tone.Bad -> Icons.Bad }

/** What a fix does when it is pressed. The first of several is the one we would take. */
@Immutable
class Fix(val text: String, val main: Boolean = false, val icon: ImageVector? = null, val act: () -> Unit = {})

/** Something the person should know, in plain words, with the way out beside it. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun Notice(tone: Tone, title: String, modifier: Modifier = Modifier, text: String? = null, fixes: List<Fix> = emptyList(), onClose: (() -> Unit)? = null, onShow: (() -> Unit)? = null) {
    val c = Bench.colors
    val (ink, soft) = toneColors(tone)
    Row(modifier.fillMaxWidth().background(soft, Corner.control).mark(true, ink, Side.Start, 3.dp).semantics { liveRegion = LiveRegionMode.Polite }.padding(start = 14.dp)) {
        Ico(toneIcon(tone), Modifier.padding(top = Gap.m), size = 20.dp, color = ink, label = when (tone) { Tone.Good -> "All is well"; Tone.Info -> "Good to know"; Tone.Warn -> "Warning"; Tone.Bad -> "Problem" })
        Column(Modifier.weight(1f).padding(start = 10.dp, top = Gap.m, bottom = if (fixes.isEmpty()) Gap.m else Gap.xs, end = if (onClose == null) Gap.m else 0.dp)) {
            Txt(title, style = Bench.type.strong)
            if (text != null) Txt(text, Modifier.padding(top = 2.dp), Bench.type.note, c.ink2)
            if (fixes.isNotEmpty() || onShow != null) FlowRow(Modifier.padding(top = Gap.xs), horizontalArrangement = Arrangement.spacedBy(Gap.s)) {
                for (f in fixes) if (f.main) FixButton(f) else Btn(f.text, f.act, icon = f.icon)
                if (onShow != null) Btn("Show", onShow, kind = BtnKind.Quiet, icon = Icons.Crosshair)
            }
        }
        if (onClose != null) IconBtn(Icons.Close, "Dismiss", onClose, size = 36.dp, color = c.ink2)
    }
}

/** The way out we would take, in the main color, as wide as its words. */
@Composable
fun FixButton(f: Fix) {
    val c = Bench.colors
    Row(Modifier.room(0.dp).press(f.act, fill = c.main, hover = c.mainHover, pressed = c.mainPress, edge = c.signal, ring = c.onMain).heightIn(min = 40.dp).padding(horizontal = 14.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        if (f.icon != null) { Ico(f.icon, size = 20.dp, color = c.onMain); Spacer(Modifier.width(Gap.s)) }
        Txt(f.text, style = Bench.type.strong, color = c.onMain, lines = 1)
    }
}

/** A word with a state: "ready", "customized", "offline". The icon or the mark says it as well as the color. */
@Composable
fun Tag(text: String, modifier: Modifier = Modifier, tone: Tone? = null, icon: ImageVector? = null, signal: Boolean = false) {
    val c = Bench.colors
    val ink = if (tone != null) toneColors(tone).first else if (signal) c.signalInk else c.ink2
    Row(modifier.border(Bench.outline, if (tone != null || signal) ink else c.edge, Corner.mark).padding(horizontal = 6.dp, vertical = 1.dp), verticalAlignment = Alignment.CenterVertically) {
        if (icon != null) { Ico(icon, size = 13.dp, color = ink); Spacer(Modifier.width(4.dp)) }
        Txt(text, style = Bench.type.small, color = ink, lines = 1)
    }
}

/** A dialog in the middle of the window (a sheet from below on phones, see Shell). */
@Composable
fun DialogCard(title: String, onClose: (() -> Unit)?, modifier: Modifier = Modifier, foot: (@Composable RowScope.() -> Unit)? = null, content: @Composable ColumnScope.() -> Unit) {
    val c = Bench.colors
    Column(modifier.floating(c.edge).semantics { paneTitle = title; isTraversalGroup = true }) {
        PanelHead(title, Modifier.line(c.line, Side.Bottom)) { if (onClose != null) IconBtn(Icons.Close, "Close", onClose, color = c.ink2) }
        Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()), content = content)
        if (foot != null) Row(Modifier.fillMaxWidth().line(c.line, Side.Top).padding(horizontal = Gap.m, vertical = Gap.xs), horizontalArrangement = Arrangement.spacedBy(Gap.s, Alignment.End), verticalAlignment = Alignment.CenterVertically, content = foot)
    }
}

/** Nothing here yet: what would be here, and how to get it. */
@Composable
fun Empty(icon: ImageVector, title: String, text: String, modifier: Modifier = Modifier, action: (@Composable () -> Unit)? = null) =
    BoxWithConstraints(modifier.fillMaxSize()) { val low = maxHeight < 180.dp && action == null   // a sheet that is half open: the words before the drawing
    Column(Modifier.fillMaxSize().padding(horizontal = Gap.xl, vertical = if (low) Gap.s else Gap.xl), Arrangement.Center, Alignment.CenterHorizontally) {
        if (!low) { Ico(icon, size = 32.dp, color = Bench.colors.ink3); Spacer(Modifier.height(Gap.m)) }
        Title(title)
        Txt(text, Modifier.padding(top = Gap.xs), Bench.type.note, Bench.colors.ink2, align = androidx.compose.ui.text.style.TextAlign.Center)
        if (action != null) { Spacer(Modifier.height(Gap.l)); action() }
    } }
