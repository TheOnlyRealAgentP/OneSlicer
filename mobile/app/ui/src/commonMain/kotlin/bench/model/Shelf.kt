package bench.model

import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color

/**
 * "My spools" and "Prints" as lookkit/src/stock.rs says them: every text is ready to be shown, so that it reads the same on the
 * web page.
 */
@Immutable data class Spools(
    val rows: List<SpoolRow> = emptyList(), val total: Int = 0, val filters: List<ShelfFilter> = emptyList(), val sum: String = "", /** what is said when nothing is listed */ val none: String = "",
    /** the last change, when it can be taken back */ val undo: String? = null, /** written by a later version: only to be looked at */ val newer: Boolean = false, /** below how many grams */ val low: ShelfField? = null,
    val filter: String = "all", val search: String = "", val sort: String = "number", val open: SpoolOpen? = null, /** what just happened, or went wrong */ val say: String? = null,
    /** what "Add" offers: the filaments of the project; and where a spool can hang now */ val chosen: List<SpoolSlot> = emptyList(), val printer: String = "",
    /** "Add" is open */ val form: SpoolForm? = null, /** the limits for running low are open: for every material, then for each */ val limits: List<ShelfField>? = null, /** labels can be printed */ val labels: Boolean = false, /** this device can read the tags of spools */ val scan: Boolean = false,
)
@Immutable data class SpoolRow(val id: String, val number: Int, val title: String, val about: String, val color: Color, val left: String, val of: String, val share: Int, val low: Boolean = false, val gone: Boolean = false, val place: String? = null, val note: String = "")
@Immutable data class SpoolOpen(val row: SpoolRow, val others: String, val weigh: ShelfField, /** when nobody knows the weight of the empty spool: a question, and usual ones (what is sent, what is said) */ val usual: Pair<String, List<Pair<String, String>>>? = null, val price: ShelfField? = null, val from: String? = null, val fields: List<Pair<String, List<ShelfField>>>, /** name, day, grams */ val prints: List<List<String>> = emptyList(),
    /** a connected printer can be told that this spool hangs in it: where it hangs, or "" */ val put: String? = null)
/** [kind]: number, text, color or day */
@Immutable data class ShelfField(val id: String, val label: String, val value: String, val unit: String = "", val kind: String = "number", val hint: String = "")
@Immutable data class ShelfFilter(val id: String, val name: String, val count: Int)
/** a filament of the project, counted from 1, and the spool that hangs there */
@Immutable data class SpoolSlot(val slot: Int, val name: String, val color: Color, val spool: String? = null, val number: Int = 0, /** "Spool 12, 640 g left" */ val text: String = "")
/** a new spool: color, price and weight; [slot] 0: of no filament of the project; [hangs]: nothing hangs there yet */
@Immutable data class SpoolForm(val slot: Int, val title: String, val color: String, val price: ShelfField, val full: ShelfField, val weights: List<Pair<String, String>>, val hangs: Boolean)
/** a spool that could hang in a slot */
@Immutable data class SpoolChoice(val row: SpoolRow, val fits: Boolean, val enough: Boolean)

// ---- prints ----------------------------------------------------------------------------------------------------------------

/** "Prints": what was printed and how it went. [part]: which of the three the page shows. */
@Immutable data class Prints(
    val rows: List<PrintRow> = emptyList(), val total: Int = 0, val filters: List<ShelfFilter> = emptyList(), val none: String = "", val undo: String? = null, val newer: Boolean = false,
    /** what has to be done at a printer: id, what, since when */ val due: List<Triple<String, String, String>> = emptyList(),
    val filter: String = "all", val search: String = "", val part: PrintsPart = PrintsPart.List, val by: String = "month", val sums: List<PrintSum> = emptyList(), val machines: List<PrintMachine> = emptyList(), val ideas: List<Pair<String, Int>> = emptyList(),
    val open: PrintOpen? = null, val say: String? = null, /** for "Print again" */ val again: Boolean = true,
)
enum class PrintsPart { List, Sums, Printers }
/** [state]: printing, good, failed, stopped or unknown; [tone]: good, bad, warn, info or ask */
@Immutable data class PrintRow(val id: String, val title: String, val day: String, val about: String, val grams: String, val cost: String?, val state: String, val word: String, val tone: String, val pieces: String = "", val reason: String? = null, val colors: List<Color> = emptyList(), val picture: Boolean = false)
@Immutable data class PrintUsed(val slot: Int, val name: String, val color: Color, val grams: String, val from: String, val spool: String?)
@Immutable data class PrintOpen(val row: PrintRow, val facts: List<List<String>>, val used: List<PrintUsed>, /** percent, when it ended early */ val part: Int, val reason: String, val reasons: List<Pair<String, String>>, val note: ShelfField, val project: Boolean)
@Immutable data class PrintSum(val id: String, val name: String, val about: String, val hours: String, val grams: String, val cost: String)
@Immutable data class PrintMachine(val name: String, val hours: String, val nozzles: List<Pair<String, String>>, val reminders: List<PrintReminder>)
@Immutable data class PrintReminder(val id: String, val text: String, val hours: ShelfField, val due: Boolean, val about: String, val share: Int)
