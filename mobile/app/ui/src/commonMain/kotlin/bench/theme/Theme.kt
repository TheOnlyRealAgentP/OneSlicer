package bench.theme

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.FiniteAnimationSpec
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.ime
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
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
import bench.platform.hourNow
import bench.res.Res
import bench.res.plex_mono
import bench.res.plex_sans
import kotlin.math.floor
import kotlinx.coroutines.delay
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
    /** the look for the dark hours, where day and night have one of their own; empty: the same */
    val night: String = "",
    /** for [Light.Clock]: from and to which hour it is light */
    val dawn: Int = 7,
    val dusk: Int = 19,
    /** the looks a person made, as [Theme.text] */
    val mine: List<String> = emptyList(),
) {
    /** which look counts when it is dark, or light */
    fun id(dark: Boolean) = if (dark && turns && night.isNotEmpty()) night else scheme
    /** light and dark change by themselves */
    val turns get() = light == Light.System || light == Light.Clock
    /** the id of a preset, or the lines of one's own */
    fun text(id: String) = mine.firstOrNull { Theme.of(it).id == id } ?: id

    companion object {
        const val DEVICE = "device"
        const val OWN = "own"
    }
}

enum class Light { System, Dark, Light, Clock }

/** Type sizes. One family, IBM Plex Sans: its digits are all equally wide, so columns of numbers line up by themselves. */
@Immutable
class Type(sans: FontFamily, narrow: FontFamily, mono: FontFamily, private val scale: Float = 1f) {
    private val even = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None)
    private fun style(size: Float, line: Float, weight: Int, family: FontFamily, spacing: Float = 0f) =
        TextStyle(fontFamily = family, fontSize = (size * scale).sp, lineHeight = (line * scale).sp, fontWeight = FontWeight(weight), letterSpacing = spacing.em, lineHeightStyle = even)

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

/** Corners: hardly any in Graphite, as the look wants them in others. */
object Corner {
    val mark: RoundedCornerShape @Composable @ReadOnlyComposable get() = LocalForm.current.mark
    val control: RoundedCornerShape @Composable @ReadOnlyComposable get() = LocalForm.current.control
    val card: RoundedCornerShape @Composable @ReadOnlyComposable get() = LocalForm.current.card
    val sheet: RoundedCornerShape @Composable @ReadOnlyComposable get() = LocalForm.current.sheet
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
    val row: Dp @Composable @ReadOnlyComposable get() = when (LocalForm.current.rows - if (LocalLook.current.dense) 1 else 0) { in Int.MIN_VALUE..0 -> 40.dp; 1 -> 48.dp; else -> 56.dp }
    /** an outline */
    val outline: Dp @Composable @ReadOnlyComposable get() = LocalForm.current.line.dp
}

/** The letters of the app, for screens that are not made with [Bench]. */
@Composable
fun sansFamily(letters: String = "sans"): FontFamily {
    if (letters == "mono") { val mono = Font(Res.font.plex_mono); return remember(mono) { FontFamily(mono) } }
    val all = listOf(400, 500, 600).map { Font(Res.font.plex_sans, FontWeight(it), variationSettings = FontVariation.Settings(FontVariation.weight(it), FontVariation.width(if (letters == "narrow") 88f else 100f))) }
    return remember(all) { FontFamily(all) }
}

@Composable
private fun rememberType(form: Form): Type {
    @Composable fun sans(weight: Int, width: Float) = Font(Res.font.plex_sans, FontWeight(weight),
        variationSettings = FontVariation.Settings(FontVariation.weight(weight), FontVariation.width(width)))
    val wide = listOf(400, 500, 600).map { sans(it, 100f) }
    val narrow = listOf(400, 500, 600).map { sans(it, 88f) }
    val mono = Font(Res.font.plex_mono)
    return remember(wide, narrow, mono, form.letters, form.text) {
        // letters that are all as wide as the widest take more room, so they are a little smaller
        when (form.letters) { "mono" -> FontFamily(mono).let { Type(it, it, it, form.text * 0.9f) }; "narrow" -> Type(FontFamily(narrow), FontFamily(narrow), FontFamily(mono), form.text); else -> Type(FontFamily(wide), FontFamily(narrow), FontFamily(mono), form.text) }
    }
}

/** What a choice stands for on this device: the colors and all the rest. */
@Composable
fun madeFor(look: Look, dark: Boolean): Made {
    val platform = LocalPlatform.current
    val device = platform.deviceColors(dark)
    val id = look.id(dark)
    return remember(id, look.own, look.mine, dark, device) {
        fun from(main: Int, gray: Int?, strong: Boolean) = platform.schemes.from(main, gray, strong, dark)?.let { Made(Theme.of("id=$id\ncorner=3\nrows=1\ntext=1\nline=1\nicons=1\nletters=sans"), it) }
        when (id) {
            Look.DEVICE -> device?.let { from(it.main.toArgb(), it.gray?.toArgb(), it.strong) }
            Look.OWN -> from(look.own.toArgb(), null, false)
            else -> Looks.made(look.text(id), dark)
        } ?: Looks.made("graphite", dark)!!
    }
}
@Composable
fun paletteFor(look: Look, dark: Boolean): Palette = madeFor(look, dark).palette

/** Is it dark now: as the person wants it, as the device has it, or by the clock. */
@Composable
fun isDark(look: Look): Boolean = when (look.light) {
    Light.System -> isSystemInDarkTheme(); Light.Dark -> true; Light.Light -> false
    Light.Clock -> { var hour by remember { mutableStateOf(hourNow()) }; LaunchedEffect(Unit) { while (true) { delay(30_000); hour = hourNow() } }; if (look.dawn <= look.dusk) hour < look.dawn || hour >= look.dusk else hour >= look.dusk && hour < look.dawn }
}

/**
 * The field one types in keeps some room to the screen keyboard: its frame is seen too. Only there: at the end of a list there is no more room to be had, and a list
 * inside of a list then pushes the outer one along.
 */
@OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)
@Composable
fun keepRoom(): androidx.compose.foundation.gestures.BringIntoViewSpec {
    val d = androidx.compose.ui.platform.LocalDensity.current; val keys = WindowInsets.ime
    return remember(d, keys) {
        object : androidx.compose.foundation.gestures.BringIntoViewSpec {
            override fun calculateScrollDistance(offset: Float, size: Float, containerSize: Float): Float {
                val room = with(d) { 14.dp.toPx() }
                val end = offset + size + (if (keys.getBottom(d) > 0 && size + 2 * room <= containerSize) room else 0f) - containerSize
                return when { offset >= 0f && end <= 0f -> 0f; offset < 0f && end > 0f -> 0f; kotlin.math.abs(offset) < kotlin.math.abs(end) -> offset; else -> end }
            }
        }
    }
}

@OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)
@Composable
fun BenchTheme(look: Look = Look(), content: @Composable () -> Unit) {
    val dark = isDark(look); val made = madeFor(look, dark)
    val motion = remember(look.still, LocalPlatform.current.still) { Motion(look.still) }
    val still = look.still || LocalPlatform.current.still
    CompositionLocalProvider(
        androidx.compose.foundation.gestures.LocalBringIntoViewSpec provides keepRoom(), LocalPalette provides made.palette, LocalForm provides made.form, LocalDark provides dark, LocalType provides rememberType(made.form),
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
