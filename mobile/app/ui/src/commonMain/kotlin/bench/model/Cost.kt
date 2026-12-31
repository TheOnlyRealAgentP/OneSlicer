package bench.model

import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color

/**
 * What a plate costs, as lookkit/src/cost.rs says it: every text is ready to be shown, so that it reads the same on the web
 * page. [line] is what the preview shows of it.
 */
@Immutable
data class Cost(
    val line: String, val total: String, val currency: String, val about: String = "", val missing: String = "", val each: String? = null, val time: String = "", val old: String = "", val bar: List<CostShare> = emptyList(), val items: List<CostItem> = emptyList(),
    val objects: List<CostObject> = emptyList(), val objectsNote: String = "", val waste: List<CostWaste> = emptyList(), val sell: String? = null, val profit: CostField? = null, val currencies: List<Pair<String, String>> = emptyList(), val none: String? = null,
    /** what Easy keeps behind "More" */
    val more: String = "",
    /** filaments whose spool has not enough: the slot, and what is missing */
    val short: List<Pair<Int, String>> = emptyList(),
)

/** a part of the bar; [role] is a color of the scheme */
@Immutable data class CostShare(val name: String, val share: Float, val percent: String, val role: String)

/** [from]: own, preset, estimate, missing or off */
@Immutable data class CostItem(
    val id: String, val name: String, val role: String, val color: Color?, val amount: String?, val how: String, val from: String, val source: String, val lines: List<List<String>> = emptyList(), val fields: List<CostField> = emptyList(), val note: String = "", val easy: Boolean = true,
    /** one price for all of a brand and material: what the switch says, and whether it is on; what the button in the row says */
    val all: Triple<String, String, Boolean>? = null, val button: String = "",
    /** the price is that of a spool of "My spools": which one, and what the button that opens it says */
    val spool: Pair<String, String>? = null,
)
@Immutable data class CostField(val id: String, val label: String, val value: String, val unit: String, val hint: String = "")
@Immutable data class CostObject(val name: String, val count: Int, val grams: String, val amount: String, val each: String? = null)
@Immutable data class CostWaste(val id: String, val text: String, val button: String)
