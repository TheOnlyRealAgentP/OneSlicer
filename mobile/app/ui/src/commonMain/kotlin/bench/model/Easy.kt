package bench.model

import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.vector.ImageVector
import bench.parts.Tone

/*
 * What Easy has beside quality and strength: what the part is for, whether everything fits, and what is folded under "More for this part". All words and
 * all rules are in lookkit (purpose.rs, ready.rs, more.rs, by.rs), the same for the page.
 */

/** One answer to "What is it for?". [with]: what it chooses. [filament]: how the loaded filament stands that, [poor]: it does not. */
@Immutable data class Use(val id: String, val name: String, val line: String, val icon: ImageVector, val on: Boolean, val with: String, val filament: String, val poor: Boolean)

/** Something in the way of the print, or a better way, with the buttons that put it right. */
@Immutable data class Finding(val id: String, val tone: Tone, val title: String, val text: String, val fixes: List<FixInfo>)

/** One try of "Ready by". */
@Immutable data class ByRow(val name: String, val at: String, val fits: Boolean, val state: String, val percent: Int)
/** [by]: minutes of the day. [say]: what was found; [take]: what the button sets, with its name. */
@Immutable data class ReadyBy(val by: Int, val h12: Boolean, val rows: List<ByRow>, val running: Boolean, val say: String, val note: String, val take: String, val name: String)

@Immutable
data class Easy(
    val uses: List<Use> = emptyList(), /** the line under the use that is chosen */ val useLine: String = "",
    /** the head of the box when nothing is in the way; empty: nothing lies on the plate, or it is not known yet */
    val title: String = "", val line: String = "", val items: List<Finding> = emptyList(),
    /** "x", "y", "z" or nothing: where it pulls */ val pulls: String = "",
    val open: Boolean = false, val more: String = "", val marked: Boolean = false, /** what stands outside of the fold */ val out: Set<String> = emptySet(),
    val copies: Int = 0, val copiesNote: String = "", val fits: Int = 0,
    /** id, name, is it chosen */ val seams: List<Triple<String, String, Boolean>> = emptyList(), val seamNote: String = "",
    val supportsNote: String = "", val holdNote: String = "",
    /** the last thing that was chosen here, and can be taken back */ val back: String? = null,
) { val use get() = uses.firstOrNull { it.on } }
