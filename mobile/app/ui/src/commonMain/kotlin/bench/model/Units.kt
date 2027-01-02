package bench.model

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import bench.platform.nextSize
import bench.platform.readSize
import bench.platform.sizeText

/**
 * The size of things in mm or in inches. Everything is kept in mm and only turned into text here, so switching changes no
 * model and no preset. Layer height, line width, nozzle, speeds, °C and grams stay as they are: printers, presets and
 * spools say them that way; in the inch setting oz, ft and °F may stand beside them.
 */
object Units {
    /** what the engine's use_inches says; the app keeps the two the same */
    var inches by mutableStateOf(false)
    val name: String get() = if (inches) "in" else "mm"
    val area: String get() = if (inches) "in²" else "cm²"
    val volume: String get() = if (inches) "in³" else "cm³"

    private fun text(v: Number, places: Int, how: Int) = sizeText(v.toDouble(), inches, places, how).replace('-', '−')
    /** a readout: mm with this many decimals, inches with up to three */
    fun show(mm: Number, places: Int = 1): String = text(mm, places, 0)
    /** the same without zeros at the end */
    fun short(mm: Number, places: Int = 1): String = text(mm, places, 1)
    /** in running text, with its unit */
    fun said(mm: Number, places: Int = 1): String = text(mm, places, 2)
    /** lengths within a text of the engine: "11.1 mm beside the plate"; other units stay */
    fun inText(t: String): String = if (!inches) t else Regex("""(?<![\d.])(\d+(?:\.\d+)?) mm(?![³²/\p{L}])""").replace(t) { said(it.groupValues[1].toDouble(), 2) }
    /** what a field holds */
    fun field(mm: Number, places: Int = 2): String = sizeText(mm.toDouble(), inches, places, 0)
    fun areaText(mm2: Number): String = text(mm2, 0, 3)
    fun volumeText(mm3: Number): String = text(mm3, 0, 4)
    /** beside the metric value; nothing in the mm setting */
    fun ounces(grams: Number): String? = if (inches) text(grams, 0, 5) else null
    fun feet(meters: Number): String? = if (inches) text(meters.toDouble() * 1000, 0, 6) else null
    fun fahrenheit(celsius: Number): String? = if (inches) text(celsius, 0, 7) else null

    /** What was typed, in mm: `25.4mm`, `1in`, `1 1/2`; without a unit it is the one that is set. Nothing when it is no length. */
    fun read(text: String, inches: Boolean = this.inches): Double? = readSize(text, inches)
    /** the same in the unit that is set, for the places where the engine takes that */
    fun typed(text: String): Double? = read(text)?.let { if (inches) it / 25.4 else it }
    /** the next mark on the ruler: 1 mm goes with 1/32 inch */
    fun next(mm: Double, step: Double, up: Boolean): Double = nextSize(mm, step, up, inches)
}
