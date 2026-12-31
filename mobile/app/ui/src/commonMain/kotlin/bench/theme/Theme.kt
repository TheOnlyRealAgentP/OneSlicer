package bench.theme

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.FiniteAnimationSpec
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import bench.platform.LocalPlatform
import bench.res.Res
import bench.res.plex_mono
import bench.res.plex_sans
import kotlin.math.floor
import org.jetbrains.compose.resources.Font

/** Which look a person chose. */
@Immutable
data class Look(
    /** a scheme's id, [DEVICE] or [OWN] */
    val scheme: String = "graphite",
    val light: Light = Light.Dark,
    /** the color "My color" is made from */
    val own: Color = Color(0xFFE05297),
    /** panels on the left, for left-handed people */
    val leftHanded: Boolean = false,
    /** less motion than the system asks for; the system's own wish always counts */
    val still: Boolean = false,
    /** rows of 40 dp instead of 48 dp, for a mouse */
    val dense: Boolean = false,
) {
    companion object {
        const val DEVICE = "device"
        const val OWN = "own"
    }
}

enum class Light { System, Dark, Light }

/** Type sizes. One family, IBM Plex Sans: its digits are all equally wide, so columns of numbers line up by themselves. */
@Immutable
class Type(sans: FontFamily, narrow: FontFamily, mono: FontFamily) {
    private val even = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None)
    private fun style(size: Float, line: Float, weight: Int, family: FontFamily, spacing: Float = 0f) =
        TextStyle(fontFamily = family, fontSize = size.sp, lineHeight = line.sp, fontWeight = FontWeight(weight), letterSpacing = spacing.em, lineHeightStyle = even)

    /** the one number to read from across the room */
    val giant = style(76f, 80f, 500, sans, -0.02f)
    val large = style(40f, 44f, 500, sans, -0.012f)
    val read = style(24f, 28f, 500, sans, -0.005f)
    val value = style(17f, 22f, 500, sans)
    val title = style(17f, 24f, 600, sans)
    /** names of rows, buttons */
    val strong = style(14f, 20f, 500, sans)
    val body = style(14f, 20f, 400, sans)
    val note = style(13f, 18f, 400, sans)
    /** the smallest there is: tags, tool names, scales */
    val small = style(12f, 16f, 500, sans)
    /** numbers and names in dense tables */
    val table = style(13.5f, 18f, 400, narrow)
    val code = style(13f, 20f, 400, mono)
}

/** Distances: a grid of 4 dp. */
object Gap {
    val xs = 4.dp
    val s = 8.dp
    val m = 12.dp
    val l = 16.dp
    val xl = 24.dp
    val xxl = 32.dp
}

/** Corners: hardly any. */
object Corner {
    val mark = RoundedCornerShape(1.5.dp)
    val control = RoundedCornerShape(3.dp)
    val card = RoundedCornerShape(4.dp)
    val sheet = RoundedCornerShape(topStart = 6.dp, topEnd = 6.dp)
}

/** Motion: short, and none at all when the system or the person asks for that. */
@Immutable
class Motion(val still: Boolean) {
    private val ease = CubicBezierEasing(0.2f, 0f, 0f, 1f)
    fun <T> quick(): FiniteAnimationSpec<T> = if (still) snap() else tween(110, easing = ease)
    fun <T> panel(): FiniteAnimationSpec<T> = if (still) snap() else tween(200, easing = ease)
}

val LocalPalette = staticCompositionLocalOf { SCHEMES[0].dark }
val LocalDark = staticCompositionLocalOf { true }
val LocalType = staticCompositionLocalOf<Type> { error("no BenchTheme around this") }
val LocalMotion = staticCompositionLocalOf { Motion(false) }
val LocalLook = staticCompositionLocalOf { Look() }

/** What a part of the screen asks for: colors, type, motion. */
object Bench {
    val colors: Palette @Composable @ReadOnlyComposable get() = LocalPalette.current
    val type: Type @Composable @ReadOnlyComposable get() = LocalType.current
    val motion: Motion @Composable @ReadOnlyComposable get() = LocalMotion.current
    val dark: Boolean @Composable @ReadOnlyComposable get() = LocalDark.current
    /** the height of a row with a control in it */
    val row: Dp @Composable @ReadOnlyComposable get() = if (LocalLook.current.dense) 40.dp else 48.dp
}

/** The letters of the app, for screens that are not made with [Bench]. */
@Composable
fun sansFamily(): FontFamily {
    val all = listOf(400, 500, 600).map { Font(Res.font.plex_sans, FontWeight(it), variationSettings = FontVariation.Settings(FontVariation.weight(it), FontVariation.width(100f))) }
    return remember(all) { FontFamily(all) }
}

@Composable
private fun rememberType(): Type {
    @Composable fun sans(weight: Int, width: Float) = Font(Res.font.plex_sans, FontWeight(weight),
        variationSettings = FontVariation.Settings(FontVariation.weight(weight), FontVariation.width(width)))
    val wide = listOf(400, 500, 600).map { sans(it, 100f) }
    val narrow = listOf(400, 500, 600).map { sans(it, 88f) }
    val mono = Font(Res.font.plex_mono)
    return remember(wide, narrow, mono) { Type(FontFamily(wide), FontFamily(narrow), FontFamily(mono)) }
}

/** The palette a choice stands for on this device. */
@Composable
fun paletteFor(look: Look, dark: Boolean): Palette {
    val platform = LocalPlatform.current
    val device = platform.deviceColors(dark)
    return remember(look.scheme, look.own, dark, device) {
        fun of(id: String) = SCHEMES.first { it.id == id }.let { if (dark) it.dark else it.light }
        when (look.scheme) {
            Look.DEVICE -> device?.let { platform.schemes.from(it.main.toArgb(), it.gray?.toArgb(), it.strong, dark) } ?: of("graphite")
            Look.OWN -> platform.schemes.from(look.own.toArgb(), null, false, dark) ?: of("graphite")
            else -> SCHEMES.firstOrNull { it.id == look.scheme }?.let { if (dark) it.dark else it.light } ?: of("graphite")
        }
    }
}

@Composable
fun BenchTheme(look: Look = Look(), content: @Composable () -> Unit) {
    val dark = when (look.light) { Light.System -> isSystemInDarkTheme(); Light.Dark -> true; Light.Light -> false }
    val motion = remember(look.still, LocalPlatform.current.still) { Motion(look.still) }
    val still = look.still || LocalPlatform.current.still
    CompositionLocalProvider(
        LocalPalette provides paletteFor(look, dark), LocalDark provides dark, LocalType provides rememberType(),
        LocalMotion provides if (still) Motion(true) else motion, LocalLook provides look, content = content)
}

/** A line of whole pixels: about 1 dp, never blurred. */
fun Density.hair(): Float = floor(density).coerceAtLeast(1f)

enum class Side { Top, Bottom, Start, End }

/** A hairline along sides of a surface, over its content. */
fun Modifier.line(color: Color, vararg sides: Side): Modifier = drawWithContent {
    drawContent()
    val w = hair()
    for (s in sides) {
        val left = (s == Side.Start) == (layoutDirection == LayoutDirection.Ltr)
        when (s) {
            Side.Top -> drawRect(color, Offset.Zero, Size(size.width, w))
            Side.Bottom -> drawRect(color, Offset(0f, size.height - w), Size(size.width, w))
            else -> drawRect(color, Offset(if (left) 0f else size.width - w, 0f), Size(w, size.height))
        }
    }
}
