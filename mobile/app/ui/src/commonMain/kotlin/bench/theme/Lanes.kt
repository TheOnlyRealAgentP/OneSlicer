package bench.theme

import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.max
import androidx.compose.ui.unit.min

/** The four ways the screen is laid out. They follow from the window, never from the kind of device. */
enum class Frame {
    /** a phone held upright, a narrow split screen: path and main action at the bottom, panels as sheets */
    Phone,
    /** a phone on its side, any low window: the path as a rail on the left, the panel on the right */
    Low,
    /** a small tablet upright: like a phone, with room for two columns in the sheet */
    Tall,
    /** tablets, Chromebooks, desktops: the pages (colors, plugins, calibration) and the designer; the slicing screens there are the present ones in our look */
    Wide,
}

/** The strict grid of a window: every page keeps to these lanes. */
@Immutable
data class Lanes(
    val frame: Frame,
    val width: Dp,
    val height: Dp,
    /** the strip at the top */
    val top: Dp,
    /** the tool column (Wide) or the rail (Low); 0 on phones */
    val left: Dp,
    /** the panel beside the 3D view, and the main action under it; 0 where panels are sheets */
    val right: Dp,
    /** the path along the bottom */
    val path: Dp,
    /** how much larger than normal the person reads */
    val textScale: Float = 1f,
) {
    val sheet: Boolean get() = right == 0.dp
    val roomy: Boolean get() = frame == Frame.Wide && width >= 1200.dp

    companion object {
        fun of(width: Dp, height: Dp, textScale: Float = 1f): Lanes {
            // large text needs room like a smaller window has
            val k = 1f + (textScale - 1f).coerceAtLeast(0f) * 0.7f
            val w = width / k
            val h = height / k
            val s = textScale.coerceIn(1f, 2f)
            return when {
                h < 460.dp && w >= 520.dp -> Lanes(Frame.Low, width, height, 48.dp, 76.dp * k, min(320.dp * k, width * 0.42f), 0.dp, s)
                w < 600.dp -> Lanes(Frame.Phone, width, height, 48.dp, 0.dp, 0.dp, 56.dp * k, s)
                w < 840.dp -> Lanes(Frame.Tall, width, height, 48.dp, 0.dp, 0.dp, 64.dp * k, s)
                else -> Lanes(Frame.Wide, width, height, 48.dp, 76.dp * k, max(352.dp * k, min(400.dp * k, width * 0.26f)), 72.dp * k, s)
            }
        }
    }
}

val LocalLanes = staticCompositionLocalOf { Lanes.of(1280.dp, 800.dp) }
