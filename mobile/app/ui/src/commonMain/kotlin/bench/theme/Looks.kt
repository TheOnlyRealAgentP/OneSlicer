package bench.theme

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import bench.platform.lookkitLook

/** What a look is beside its colors: corners, rows, letters, outlines, icons. The usual values are those of Graphite. */
@Immutable
data class Form(val corner: Float = 3f, val rows: Int = 1, val text: Float = 1f, val line: Float = 1f, val icons: Float = 1f, val letters: String = "sans") {
    val mark = RoundedCornerShape((corner / 2).coerceAtMost(5f).dp)
    val control = RoundedCornerShape(corner.dp)
    val card = RoundedCornerShape((corner * 4 / 3).dp)
    val sheet = (corner * 2).coerceAtMost(28f).dp.let { RoundedCornerShape(topStart = it, topEnd = it) }
    /** a corner that is [usual] in Graphite */
    fun corner(usual: Dp): Dp = (usual * (corner / 3f)).coerceAtMost(maxOf(usual, 20.dp))
}

val LocalForm = staticCompositionLocalOf { Form() }

/**
 * A look as it is kept: the values of lookkit/src/theme.rs by their names. What they mean, which ones there can be and what follows from them
 * is decided there; here they are only shown, changed and handed on.
 */
@Immutable
class Theme private constructor(private val values: Map<String, String>) {
    operator fun get(key: String): String = values[key].orEmpty()
    val id get() = get("id")
    val name get() = get("name")
    val note get() = get("note")
    /** made for the light */
    val light get() = get("light") == "true"
    fun number(key: String): Float = get(key).toFloatOrNull() ?: 0f
    fun color(key: String): Color? = get(key).removePrefix("#").takeIf { it.length == 6 }?.toLongOrNull(16)?.let { Color(0xFF000000 or it) }
    fun with(vararg change: Pair<String, String>) = Theme(values + change)
    fun with(key: String, color: Color?) = with(key to (color?.let { hexOf(it) } ?: ""))
    val text: String get() = values.entries.joinToString("\n") { "${it.key}=${it.value}" }
    val form get() = Form(number("corner"), number("rows").toInt(), number("text"), number("line"), number("icons"), get("letters"))
    override fun equals(other: Any?) = other is Theme && other.values == values
    override fun hashCode() = values.hashCode()

    companion object {
        fun of(lines: String) = Theme(lines.lineSequence().filter { '=' in it }.associate { it.substringBefore('=') to it.substringAfter('=') })
    }
}

fun hexOf(c: Color): String = "#" + (c.toArgb() and 0xFFFFFF).toString(16).uppercase().padStart(6, '0')

/** A look with everything that follows from it. [notes]: where a wish had to give way so that all of it can be read. */
@Immutable
class Made(val theme: Theme, val palette: Palette, val form: Form = theme.form, val notes: List<String> = emptyList())

object Looks {
    val presets: List<Theme> by lazy(LazyThreadSafetyMode.NONE) { lookkitLook("presets", "").split("--\n").filter { it.isNotBlank() }.map(Theme::of) }

    private val last = object : LinkedHashMap<Pair<String, Boolean>, Made>(32, 0.75f, true) { override fun removeEldestEntry(e: MutableMap.MutableEntry<Pair<String, Boolean>, Made>) = size > 80 }
    /** [text]: the id of a preset, or the lines of a look */
    fun made(text: String, dark: Boolean): Made? = last[text to dark] ?: run {
        // (the six of before are there without asking, so the first frame waits for nothing)
        SCHEMES.firstOrNull { it.id == text }?.let { s -> return@run Made(Theme.of("id=${s.id}\nname=${s.name}\ncorner=3\nrows=1\ntext=1\nline=1\nicons=1\nletters=sans"), if (dark) s.dark else s.light) }
        val parts = lookkitLook(if (dark) "dark" else "light", text).split("--\n")
        if (parts.size < 3) return null
        val colors = parts[0].trim().split(' ').mapNotNull { it.toIntOrNull() }
        if (colors.size != Palette.ROLES.size) return null
        Made(Theme.of(parts[1]), Palette(colors.toIntArray()), notes = parts[2].lines().filter { it.isNotBlank() })
    }.also { last[text to dark] = it }

    fun picture(text: String, w: Float, h: Float): String = lookkitLook("picture $w $h", text)
    fun file(theme: Theme): String = lookkitLook("write", theme.text)
    /** a look out of a file, or the sentence that says why it is none */
    fun read(file: String): Pair<Theme?, String> = lookkitLook("read", file).let { if (it.startsWith("!")) null to it.drop(1) else if (it.isBlank()) null to "This is not a look of OneSlicer." else Theme.of(it) to "" }
}
