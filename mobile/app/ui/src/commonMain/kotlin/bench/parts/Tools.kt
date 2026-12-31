package bench.parts

import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp
import bench.icons.Ico
import bench.icons.Icons
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Gap
import bench.theme.Side
import bench.theme.line

@Immutable
class Tool(val id: String, val name: String, val icon: ImageVector, val enabled: Boolean = true, val keys: String? = null)

/** A tool: its drawing and its name. The name is always there, nobody has to guess. */
@Composable
fun ToolTile(t: Tool, on: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier, side: Side = Side.Start, height: Dp = 58.dp) {
    val c = Bench.colors
    Column(
        modifier.lessonTarget("tool:${t.id}").press(onClick, enabled = t.enabled, selected = on, fill = if (on) c.mainSoft else Color.Transparent, shape = RectangleShape).mark(on, c.signal, side, 3.dp).heightIn(min = height).padding(horizontal = 3.dp, vertical = 6.dp),
        Arrangement.Center, Alignment.CenterHorizontally,
    ) {
        Ico(t.icon, color = if (t.enabled) c.ink else c.inkOff)
        Spacer(Modifier.height(4.dp))
        Txt(t.name, style = Bench.type.small, color = if (!t.enabled) c.inkOff else if (on) c.ink else c.ink2, lines = 1, align = TextAlign.Center)
    }
}

/** The tools beside the 3D view, in groups. What does not fit goes behind "More", in the same order. */
@Composable
fun ToolColumn(groups: List<List<Tool>>, active: String?, onTool: (String) -> Unit, modifier: Modifier = Modifier, side: Side = Side.End, foot: List<Tool> = emptyList()) {
    val c = Bench.colors
    var more by remember { mutableStateOf(false) }
    BoxWithConstraints(modifier.fillMaxHeight().solid().background(c.panel).line(c.line, side)) {
        val tile = 58.dp * (1f + (bench.theme.LocalLanes.current.textScale - 1f) * 0.45f)
        val gap = 9.dp
        val wide = maxWidth
        val room = maxHeight - tile * foot.size - gap * (groups.size + 1)
        val fits = (room / tile).toInt()
        val total = groups.sumOf { it.size }
        val shown = if (total <= fits) total else (fits - 1).coerceAtLeast(1)
        var left = shown
        Column(Modifier.fillMaxHeight()) {
            groups.forEachIndexed { i, g ->
                if (left > 0) {
                    if (i > 0) Divider()
                    for (t in g.take(left)) ToolTile(t, t.id == active, { onTool(t.id) }, Modifier.fillMaxWidth(), Side.Start, tile)
                    left -= g.size.coerceAtMost(left)
                }
            }
            if (shown < total) Box {
                val hidden = groups.flatten().drop(shown)
                // a lesson that means one of the hidden tools points here
                ToolTile(Tool("more", "More", Icons.More), hidden.any { it.id == active } || more, { more = true }, hidden.fold(Modifier.fillMaxWidth()) { m, t -> m.lessonTarget("tool:${t.id}") }, Side.Start, tile)
                Menu(more, { more = false }, hidden.map { t -> MenuItem(t.name, t.icon, t.keys, t.enabled) { onTool(t.id) } }, DpOffset(wide, 0.dp - tile))
            }
            if (foot.isNotEmpty()) {
                Spacer(Modifier.weight(1f))
                Divider()
                for (t in foot) ToolTile(t, t.id == active, { onTool(t.id) }, Modifier.fillMaxWidth(), Side.Start, tile)
            }
        }
    }
}

@Composable
private fun Divider() = Spacer(Modifier.fillMaxWidth().height(9.dp).padding(horizontal = Gap.l, vertical = 4.dp).line(Bench.colors.line, Side.Top))

/** The same tools on a phone: a row above the main action, pushed sideways with the thumb. */
@Composable
fun ToolRow(groups: List<List<Tool>>, active: String?, onTool: (String) -> Unit, modifier: Modifier = Modifier) {
    val c = Bench.colors
    Row(modifier.fillMaxWidth().solid().background(c.panel).line(c.line, Side.Top).horizontalScroll(rememberScrollState())) {
        groups.forEachIndexed { i, g ->
            if (i > 0) Upright(28.dp, Modifier.align(Alignment.CenterVertically))
            for (t in g) ToolTile(t, t.id == active, { onTool(t.id) }, Modifier.width(66.dp), Side.Top, 58.dp)
        }
    }
}

/** What one does with the thing that is selected, in a small bar beside it. */
@Composable
fun SelectionBar(name: String, note: String?, actions: List<Tool>, onAction: (String) -> Unit, modifier: Modifier = Modifier) {
    val c = Bench.colors
    Row(modifier.lessonTarget("bar").floating(c.edge, raised = true).height(46.dp).padding(start = Gap.m, end = 3.dp), verticalAlignment = Alignment.CenterVertically) {
        Column {
            Txt(name, style = Bench.type.small, lines = 1)
            if (note != null) Txt(note, style = Bench.type.small, color = c.ink3, lines = 1)
        }
        Spacer(Modifier.width(Gap.m))
        Upright(28.dp)
        for (a in actions) Tip(a.name) {
            Row(Modifier.lessonTarget("act:${a.id}").press({ onAction(a.id) }, label = a.name, enabled = a.enabled).height(40.dp).padding(horizontal = 9.dp), verticalAlignment = Alignment.CenterVertically) { Ico(a.icon, size = 22.dp, color = if (a.enabled) c.ink else c.inkOff) }
        }
    }
}

/** A tool with its name beside it, for palettes with room (shapes, plugins, templates). */
@Composable
fun PaletteTile(name: String, icon: ImageVector, onClick: () -> Unit, modifier: Modifier = Modifier, on: Boolean = false, note: String? = null) {
    val c = Bench.colors
    Row(modifier.press(onClick, selected = if (on) true else null, fill = if (on) c.mainSoft else c.field, edge = if (on) c.signal else c.line).heightIn(min = 52.dp).padding(horizontal = 10.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Ico(icon)
        Spacer(Modifier.width(10.dp))
        Column {
            Txt(name, style = Bench.type.strong, lines = 1)
            if (note != null) Txt(note, style = Bench.type.small, color = c.ink3, lines = 1)
        }
    }
}
