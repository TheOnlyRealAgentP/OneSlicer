package bench.model

import androidx.compose.runtime.Immutable

/** "Compare" as lookkit/src/compare.rs says it: the same plate with several settings. [kind]: quality, strength, old_color or own. */
@Immutable data class Compare(val kind: String = "quality", val rows: List<CompareRow> = emptyList(), val say: String = "", /** it is slicing one after the other */ val running: Boolean = false, /** presets to choose from for "own", and the chosen ones */ val presets: List<Pair<String, String>> = emptyList(), val chosen: List<String> = emptyList(), /** why it cannot be done now */ val wait: String? = null, /** the old color can go to more than one place */ val oldColor: Boolean = false)
/** [state]: waiting, slicing, done, error or canceled; [best]: the least time, grams and money */
@Immutable data class CompareRow(val id: String, val name: String, val about: String, val now: Boolean, val state: String, val percent: Int, val text: String, val time: String = "", val timeDiff: String = "", val grams: String = "", val gramsDiff: String = "", val cost: String = "", val costDiff: String = "", val best: Triple<Boolean, Boolean, Boolean> = Triple(false, false, false))
