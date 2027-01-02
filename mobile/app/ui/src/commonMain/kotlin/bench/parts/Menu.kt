package bench.parts

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.window.PopupProperties
import bench.icons.Ico
import bench.icons.Icons
import bench.theme.Bench
import bench.theme.Gap

/** An entry of a menu; without a name it is a line between groups. */
@Immutable
class MenuItem(val name: String, val icon: ImageVector? = null, val keys: String? = null, val enabled: Boolean = true, val on: Boolean = false, val danger: Boolean = false, /** a small picture before the name */ val lead: (@Composable () -> Unit)? = null, val act: () -> Unit = {}) {
    companion object { val LINE = MenuItem("") }
}

@Composable
fun Menu(open: Boolean, onClose: () -> Unit, items: List<MenuItem>, offset: DpOffset = DpOffset(0.dp, 0.dp)) {
    if (!open) return
    val density = LocalDensity.current
    val at = remember(density, offset) { MenuPlace(density, offset) }
    Popup(at, onClose, PopupProperties(focusable = true)) { MenuList(items, onClose) }
}

@Composable
fun MenuList(items: List<MenuItem>, onClose: () -> Unit, modifier: Modifier = Modifier) {
    val c = Bench.colors
    val icons = items.any { it.icon != null }
    // a long list opens where the chosen one is
    val scroll = rememberScrollState(); val row = with(LocalDensity.current) { Bench.row.roundToPx() }
    LaunchedEffect(Unit) { val on = items.indexOfFirst { it.on }; if (on > 4) scroll.scrollTo((on - 3) * row) }
    Column(modifier.floating(c.edge, raised = true).width(IntrinsicSize.Max).widthIn(min = 200.dp, max = 360.dp).verticalScroll(scroll).padding(vertical = Gap.xs)) {
        for (i in items) {
            if (i.name.isEmpty()) { Hair(Modifier.padding(vertical = 3.dp)); continue }
            Row(Modifier.fillMaxWidth().press({ onClose(); i.act() }, enabled = i.enabled, selected = if (i.on) true else null).heightIn(min = Bench.row).padding(horizontal = Gap.m), Arrangement.Start, Alignment.CenterVertically) {
                val ink = if (!i.enabled) c.inkOff else if (i.danger) c.bad else c.ink
                if (i.icon != null) Ico(i.icon, size = 20.dp, color = ink) else if (icons) Spacer(Modifier.width(20.dp))
                if (icons) Spacer(Modifier.width(Gap.m))
                if (i.lead != null) { i.lead.invoke(); Spacer(Modifier.width(Gap.m)) }
                Txt(i.name, Modifier.weight(1f), Bench.type.strong, ink)
                if (i.keys != null) { Spacer(Modifier.width(Gap.l)); Txt(i.keys, style = Bench.type.small, color = c.ink3, lines = 1) }
                if (i.on) { Spacer(Modifier.width(Gap.m)); Ico(Icons.Check, size = 18.dp, color = c.signal) }
            }
        }
    }
}

/** below its button, moved so that it stays inside the window */
private class MenuPlace(val density: Density, val offset: DpOffset) : PopupPositionProvider {
    override fun calculatePosition(anchorBounds: IntRect, windowSize: IntSize, layoutDirection: LayoutDirection, popupContentSize: IntSize): IntOffset = with(density) {
        val edge = 4.dp.roundToPx()
        val dx = offset.x.roundToPx(); val dy = offset.y.roundToPx()
        val x = if (layoutDirection == LayoutDirection.Ltr) anchorBounds.left + dx else anchorBounds.right - dx - popupContentSize.width
        val below = anchorBounds.bottom + dy
        val y = if (below + popupContentSize.height + edge <= windowSize.height || dy != 0) below else anchorBounds.top - popupContentSize.height
        IntOffset(x.coerceIn(edge, maxOf(edge, windowSize.width - popupContentSize.width - edge)), y.coerceIn(edge, maxOf(edge, windowSize.height - popupContentSize.height - edge)))
    }
}

/** The dark over the window while something else has to be answered first. */
@Composable
fun Veil(onClose: (() -> Unit)?, modifier: Modifier = Modifier) {
    val color = androidx.compose.ui.graphics.Color.Black.copy(alpha = if (Bench.dark) 0.55f else 0.35f)
    Spacer(modifier.then(if (onClose != null) Modifier.press(onClose, label = "Close", role = Role.Button, fill = color, hover = color, pressed = color, shape = androidx.compose.ui.graphics.RectangleShape) else Modifier.press({}, fill = color, hover = color, pressed = color, shape = androidx.compose.ui.graphics.RectangleShape, enabled = false)))
}
