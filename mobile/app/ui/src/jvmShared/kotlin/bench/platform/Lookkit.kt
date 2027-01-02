package bench.platform

import bench.theme.Palette
import java.nio.ByteBuffer

/** The Rust library beside the screens (lookkit/src/bridge.rs), the same on Android and on Linux. */
object Lookkit {
    /** false when the library is not there: the screens then stay with the ready-made schemes */
    val there: Boolean = runCatching { System.getProperty("lookkit.path")?.let { System.load(it) } ?: System.loadLibrary("lookkit") }.isSuccess

    @JvmStatic external fun scheme(main: Int, gray: Int, hasGray: Boolean, strong: Boolean, dark: Boolean): IntArray?

    /** the pretend 3D view; nothing on success, else what went wrong */
    @JvmStatic private external fun ask0(what: String, question: String): String?
    /** a question to the logic behind the screens (easy.rs); nothing when the library is not there */
    @JvmStatic fun ask(what: String, question: String): String? = if (there) ask0(what, question) else null

    /** "My spools" and the prints (store.rs): a question and its answer as JSON */
    @JvmStatic private external fun stock0(question: String): String?
    @JvmStatic fun stock(question: String): String? = if (there) stock0(question) else null

    /** sizes as text and back (units.rs) */
    @JvmStatic external fun length0(mm: Double, inches: Boolean, places: Int, how: Int): String?
    @JvmStatic external fun read0(text: String, inches: Boolean): Double
    @JvmStatic external fun nudge0(mm: Double, step: Double, up: Boolean, inches: Boolean): Double

    @JvmStatic external fun drawing0(what: String, value: Double, choice: Int, second: Double, text: String, w: Double, h: Double, big: Boolean, dot: Double): String?

    @JvmStatic external fun look0(what: String, text: String): String?
    @JvmStatic external fun pattern0(word: String): Int

    @JvmStatic external fun draw(spec: String, out: ByteBuffer): String?
}

/** Color schemes made in Rust from one color. */
object RustSchemes : SchemeMaker {
    override fun from(main: Int, gray: Int?, strong: Boolean, dark: Boolean): Palette? =
        if (!Lookkit.there) null else Lookkit.scheme(main, gray ?: 0, gray != null, strong, dark)?.let { Palette(it) }
}

internal actual fun drawingMarks(what: String, value: Float, choice: Int, second: Float, text: String, w: Float, h: Float, big: Boolean, dot: Float): String =
    (if (Lookkit.there) Lookkit.drawing0(what, value.toDouble(), choice, second.toDouble(), text, w.toDouble(), h.toDouble(), big, dot.toDouble()) else null).orEmpty()

internal actual fun lookkitLook(what: String, text: String): String = (if (Lookkit.there) Lookkit.look0(what, text) else null).orEmpty()
internal actual fun hourNow(): Int = java.util.Calendar.getInstance().get(java.util.Calendar.HOUR_OF_DAY)
internal actual fun patternOf(word: String): Int = if (Lookkit.there) Lookkit.pattern0(word) else 0

// without the library (it is always there in the app) the screens still show millimeters
internal actual fun sizeText(value: Double, inches: Boolean, places: Int, how: Int): String =
    (if (Lookkit.there) Lookkit.length0(value, inches, places, how) else null) ?: String.format(java.util.Locale.ROOT, "%.${places}f", value)
internal actual fun readSize(text: String, inches: Boolean): Double? =
    if (Lookkit.there) Lookkit.read0(text, inches).takeIf { it.isFinite() } else text.trim().replace(',', '.').toDoubleOrNull()?.takeIf { it.isFinite() }
internal actual fun nextSize(mm: Double, step: Double, up: Boolean, inches: Boolean): Double =
    if (Lookkit.there) Lookkit.nudge0(mm, step, up, inches) else if (up) mm + step else mm - step
