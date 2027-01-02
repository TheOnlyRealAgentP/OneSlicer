package bench.parts

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import bench.icons.Ico
import bench.icons.Icons
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Gap
import bench.theme.Side
import bench.theme.line

/** The mark of what is chosen: a 2 dp line in the signal color along one side. */
fun Modifier.mark(on: Boolean, color: Color, side: Side = Side.Bottom, width: Dp = 2.dp): Modifier = if (!on) this else drawWithContent {
    drawContent()
    val w = width.toPx()
    val left = (side == Side.Start) == (layoutDirection == androidx.compose.ui.unit.LayoutDirection.Ltr)
    when (side) {
        Side.Top -> drawRect(color, Offset.Zero, Size(size.width, w))
        Side.Bottom -> drawRect(color, Offset(0f, size.height - w), Size(size.width, w))
        else -> drawRect(color, Offset(if (left) 0f else size.width - w, 0f), Size(w, size.height))
    }
}

/** A few choices side by side, one of them on. */
@Composable
fun Segments(options: List<String>, selected: Int, onSelect: (Int) -> Unit, modifier: Modifier = Modifier, icons: List<ImageVector>? = null, height: Dp = 40.dp, even: Boolean = true) {
    val c = Bench.colors
    val all = modifier.room(0.dp).height(IntrinsicSize.Min).border(Bench.outline, c.edge, Corner.control).background(c.field, Corner.control).padding(1.dp).selectableGroup()
    val cells: @Composable () -> Unit = {
        options.forEachIndexed { i, o ->
            val on = i == selected
            Row(
                Modifier.press({ onSelect(i) }, role = Role.RadioButton, selected = on, fill = if (on) c.raised else Color.Transparent, shape = Corner.mark)
                    .mark(on, c.signal).fillMaxHeight().heightIn(min = height - 2.dp).padding(horizontal = Gap.m, vertical = 4.dp),
                horizontalArrangement = Arrangement.Center, verticalAlignment = Alignment.CenterVertically,
            ) {
                if (icons != null) { Ico(icons[i], size = 18.dp, color = if (on) c.ink else c.ink2); Spacer(Modifier.width(6.dp)) }
                Txt(o, style = Bench.type.strong, color = if (on) c.ink else c.ink2, lines = 1, align = TextAlign.Center)
            }
        }
    }
    if (!even) Row(all) { cells() } else Layout(cells, all) { l, room ->
        // equal parts as long as every word fits into one; else the long ones take from the short ones
        val w = room.maxWidth; val want = l.map { it.maxIntrinsicWidth(room.maxHeight) }; val sum = want.sum(); val n = l.size.coerceAtLeast(1)
        val wide = when { !room.hasBoundedWidth -> want; want.all { it <= w / n } -> List(n) { w / n + if (it < w % n) 1 else 0 }; sum <= w -> want.mapIndexed { i, x -> x + (w - sum) / n + if (i < (w - sum) % n) 1 else 0 }; else -> want.map { it * w / sum } }
        val h = maxOf(room.minHeight, l.withIndex().maxOfOrNull { (i, m) -> m.minIntrinsicHeight(wide[i]) } ?: 0).coerceAtMost(room.maxHeight)
        val p = l.mapIndexed { i, m -> m.measure(Constraints.fixed(wide[i], h)) }
        layout(if (room.hasBoundedWidth) w else sum, h) { var x = 0; for (q in p) { q.placeRelative(x, 0); x += q.width } }
    }
}

/** A choice shown by a drawing and its number, for Easy mode. */
@Composable
fun ChoiceCell(name: String, number: AnnotatedString, on: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier, drawing: @Composable (Modifier) -> Unit) {
    val c = Bench.colors
    Column(
        modifier.press(onClick, role = Role.RadioButton, selected = on, fill = if (on) c.mainSoft else c.field, edge = if (on) c.signal else c.line, edgeWidth = if (on) 1.5.dp else 1.dp).padding(1.5.dp),
    ) {
        drawing(Modifier.fillMaxWidth().height(64.dp))
        Column(Modifier.padding(horizontal = 10.dp, vertical = Gap.s)) {
            Txt(number, style = if (name.isEmpty()) Bench.type.strong else Bench.type.value, lines = if (name.isEmpty()) 2 else 1)
            if (name.isNotEmpty()) Txt(name, style = Bench.type.note, color = if (on) c.ink else c.ink2, lines = 1)
        }
    }
}

/** On or off: a slide switch, its knob says it, the color only repeats it. */
@Composable
fun Switch(on: Boolean, modifier: Modifier = Modifier, enabled: Boolean = true) {
    val c = Bench.colors
    val x by animateDpAsState(if (on) 18.dp else 2.dp, Bench.motion.quick())
    Box(modifier.size(38.dp, 22.dp).background(if (on && enabled) c.main else c.field, Corner.control).border(Bench.outline, if (!enabled) c.line else if (on) c.signal else c.edge, Corner.control)) {
        Box(Modifier.offset(x, 3.dp).size(17.dp, 16.dp).background(if (!enabled) c.line else if (on) c.onMain else c.edge, Corner.mark))
    }
}

@Composable
fun Check(on: Boolean, modifier: Modifier = Modifier, enabled: Boolean = true) {
    val c = Bench.colors
    Box(modifier.size(20.dp).background(if (on && enabled) c.main else c.field, Corner.mark).border(Bench.outline, if (!enabled) c.line else if (on) c.signal else c.edge, Corner.mark), Alignment.Center) {
        if (on) Ico(Icons.Check, size = 16.dp, color = if (enabled) c.onMain else c.inkOff)
    }
}

/** A row that is switched on and off as a whole. */
@Composable
fun SwitchRow(name: String, on: Boolean, onChange: (Boolean) -> Unit, modifier: Modifier = Modifier, note: String? = null, enabled: Boolean = true, check: Boolean = false) {
    val c = Bench.colors
    Row(
        modifier.fillMaxWidth().press({ onChange(!on) }, role = if (check) Role.Checkbox else Role.Switch, enabled = enabled).heightIn(min = Bench.row)
            .semantics { toggleableState = if (on) ToggleableState.On else ToggleableState.Off; stateDescription = if (on) "On" else "Off" }.padding(horizontal = Gap.l, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (check) { Check(on, enabled = enabled); Spacer(Modifier.width(Gap.m)) }
        Column(Modifier.weight(1f)) {
            Txt(name, style = Bench.type.strong, color = if (enabled) c.ink else c.inkOff)
            if (note != null) Txt(note, style = Bench.type.note, color = c.ink2)
        }
        if (!check) { Spacer(Modifier.width(Gap.m)); Switch(on, enabled = enabled) }
    }
}

/** A row that opens something: what it is, what is chosen, and a sign that there is more behind it. */
@Composable
fun OpenRow(
    name: String, onClick: () -> Unit, modifier: Modifier = Modifier, note: String? = null, icon: (@Composable () -> Unit)? = null, end: AnnotatedString? = null, changed: Boolean = false,
    arrow: ImageVector = Icons.Right, min: Dp = Bench.row, divider: Boolean = false,
) {
    val c = Bench.colors
    Row(
        modifier.fillMaxWidth().then(if (divider) Modifier.line(c.line, Side.Bottom) else Modifier).press(onClick, shape = Corner.mark).mark(changed, c.signal, Side.Start)
            .heightIn(min = min).padding(start = Gap.l, end = Gap.m, top = 6.dp, bottom = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) { icon(); Spacer(Modifier.width(Gap.m)) }
        Column(Modifier.weight(1f)) {
            Txt(name, style = Bench.type.strong)
            if (note != null) Txt(note, style = Bench.type.note, color = c.ink2)
        }
        if (end != null) { Spacer(Modifier.width(Gap.s)); Txt(end, style = Bench.type.strong, color = c.ink2, lines = 1) }
        Spacer(Modifier.width(Gap.xs))
        Ico(arrow, size = 18.dp, color = c.ink3)
    }
}

/** A material by its color, named beside it. A light or dark material keeps an outline, so it never melts into the panel. */
@Composable
fun Swatch(color: Color, modifier: Modifier = Modifier, size: Dp = 24.dp) =
    Box(modifier.size(size).background(color, Corner.mark).border(Bench.outline, Bench.colors.edge, Corner.mark))

/** mm or inches for the size of things: both are written, the one that counts is lit. One tap, no menu. */
@Composable
fun UnitSwitch(onChange: (inches: Boolean) -> Unit, modifier: Modifier = Modifier, height: Dp = 36.dp, /** a lesson says its sizes in mm */ onlyMm: Boolean = false) {
    val c = Bench.colors
    Row(modifier.height(height).border(Bench.outline, c.edge, Corner.control).background(c.field, Corner.control).padding(1.dp).selectableGroup()) {
        for ((inches, name) in listOf(false to "mm", true to "in")) {
            val on = (bench.model.Units.inches && !onlyMm) == inches
            Box(Modifier.width(38.dp).press({ onChange(inches) }, enabled = !onlyMm, label = if (onlyMm) "This lesson is in mm" else if (inches) "Sizes in inches" else "Sizes in mm", role = Role.RadioButton, selected = on, fill = if (on) c.raised else Color.Transparent, shape = Corner.mark).mark(on, c.signal).fillMaxHeight(), Alignment.Center) {
                Txt(name, style = Bench.type.strong, color = if (on) c.ink else if (onlyMm) c.inkOff else c.ink2, lines = 1)
            }
        }
    }
}
