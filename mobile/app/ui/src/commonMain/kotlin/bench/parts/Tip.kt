package bench.parts

import androidx.compose.foundation.background
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.window.PopupProperties
import bench.theme.Bench
import bench.theme.Corner
import kotlinx.coroutines.delay

/** What an icon means, shown when the mouse rests on it. */
@Composable
fun Tip(text: String, content: @Composable () -> Unit) {
    val i = remember { MutableInteractionSource() }
    val over by i.collectIsHoveredAsState()
    var show by remember { mutableStateOf(false) }
    LaunchedEffect(over) { if (over) { delay(500); show = true } else show = false }
    Box(Modifier.hoverable(i)) {
        content()
        if (show) Popup(Beside, properties = PopupProperties(focusable = false)) {
            Txt(text, Modifier.background(Bench.colors.tip, Corner.control).padding(horizontal = 8.dp, vertical = 5.dp), Bench.type.small, Bench.colors.onTip)
        }
    }
}

/** below the thing, or above it where there is no room; always inside the window */
private object Beside : PopupPositionProvider {
    override fun calculatePosition(anchorBounds: IntRect, windowSize: IntSize, layoutDirection: LayoutDirection, popupContentSize: IntSize): IntOffset {
        val x = (anchorBounds.center.x - popupContentSize.width / 2).coerceIn(4, maxOf(4, windowSize.width - popupContentSize.width - 4))
        val below = anchorBounds.bottom + 2
        return IntOffset(x, if (below + popupContentSize.height <= windowSize.height) below else anchorBounds.top - popupContentSize.height - 2)
    }
}
