package bench.model

import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color

/*
 * "Colors": what a person touches takes the color that is chosen. The engine cuts the part into sections (toolpaths/src/sections.rs); what is said about
 * them and about what the colors cost is lookkit/src/colors.rs, the same for the page.
 */

/** A filament of the project. */
@Immutable data class ColorChip(val slot: Int, val color: Color, val name: String)
@Immutable data class SectionRow(val n: Int, val name: String, val note: String, /** the filament it has now, when all of it has one */ val color: Color?, val slot: Int, val picked: Boolean)
/** A cheaper way, or more of the same: a sentence and a button. */
@Immutable data class ColorHint(val title: String, val text: String, val act: String, val button: String)

@Immutable
data class Colors(
    val chips: List<ColorChip>, /** the one that the next touch gives, from 1 */ val slot: Int,
    /** "Filament 3 is not in the CFS.", or "" */ val missing: String,
    /** "section", "height", "letters" or "part" */ val tool: String, /** only what looks up takes the color */ val upOnly: Boolean, /** degrees */ val angle: Float, val angleSaid: String, val edges: String, /** what is lit while the angle is moved, or "" */ val here: String,
    /** the part is being cut */ val busy: Boolean, val count: String, val rows: List<SectionRow>, val listed: Boolean,
    val cost: String, val costNote: String, val hint: ColorHint?, val more: ColorHint?,
    /** what the main button says; with sections picked in the list it colors them */ val go: String, val picked: Int,
    val canUndo: Boolean, val painted: Boolean,
    /** for the height: where it begins, how high the part is, one layer */ val from: Float, val top: Float, val layer: Float,
    /** the tool "Letters" is there; the word that the next touch lays into the surface, and how high it is in mm */ val letters: Boolean = false, val word: String = "", val size: Float = 10f,
)
