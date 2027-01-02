package bench.model

import androidx.compose.runtime.Immutable
import bench.scene.P3

/** What the design tool (src/cadkit) says there is to show. Nothing here is thought up by the screens. */
@Immutable
data class CadState(
    val title: String = "", val empty: Boolean = true,
    /** none, shape, face, feature or body */
    val selected: String = "none", val name: String = "", val text: String? = null,
    /** new, adds or cuts; nothing where there is no choice */
    val how: String? = null,
    val values: List<CadValue> = emptyList(), val handles: List<CadHandle> = emptyList(), val marks: List<CadMark> = emptyList(), val guides: List<Pair<P3, P3>> = emptyList(),
    val actions: List<String> = emptyList(), val spot: P3? = null, val armed: String? = null,
    val hint: String? = null, val message: String? = null, val busy: CadBusy? = null,
    val size: P3? = null, val volume: Double = 0.0, val inches: Boolean = false, val parts: Int = 0,
    val canUndo: Boolean = false, val canRedo: Boolean = false,
    val steps: List<CadStep> = emptyList(), val source: CadSource = CadSource(), val report: List<String> = emptyList(), val largestDistance: Double = 0.0,
    /** the lesson that runs, and its step */
    val lesson: String? = null, val lessonStep: Int = 0,
    /** another number whenever something else is selected */
    val which: Long = 0,
    /** box, hole, ... or round, bevel, hollow */
    val kind: String? = null,
    /** a button beside what is said */
    val offer: CadOffer? = null,
    /** the difference from the opened model, while it is shown */
    val compared: CadCompared? = null,
    /** the drawing that is open */
    val pen: CadPen? = null,
    /** what is on the part on the plate besides its shape, and what becomes of it */
    val goesAlong: List<String> = emptyList(),
    /** boxes around places of an opened model where its surface still runs through itself */
    val places: List<Pair<P3, P3>> = emptyList(),
    /** the lines of drawings nothing was made of yet */
    val loose: List<CadCurve> = emptyList(),
    /** there is a drawing that can be saved as a file: the open one, that of the selection, or the only one */
    val drawing: Boolean = false,
    /** what hollowing means for the filament, and for printing it */
    val filament: List<String> = emptyList(),
    /** sizes of the whole design that have a name; everything that uses one follows it */
    val names: List<CadName> = emptyList(),
    /** a size with a name, chosen from a list: that of a thread */
    val pick: CadPick? = null,
    /** how something is repeated (row, grid, round) or mirrored (mirror, across), or what becomes of a mirrored part (both, apart, only) */
    val again: String? = null,
    /** what can be made to fit to it: nut, cap, bolt */
    val mates: List<String> = emptyList(),
    /** the drawing on paper, while it is open: what was chosen, and its lines */
    val leaf: CadLeaf? = null, val paper: CadPaper? = null,
    /** the part is shown cut open, to look inside */
    val inside: CadInside? = null,
    /** what one sees is a first look, the exact part is still being worked out. Nobody has to wait for it */
    val firstLook: Boolean = false,
)

/** A drawing while one draws in it. [out] is where its plane looks to. */
@Immutable data class CadPen(
    /** line, rectangle, circle, arc, erase or move */
    val tool: String, val curves: List<CadCurve>, val points: List<P3>, val areas: List<CadArea>, val out: P3, val free: Int = 0,
    val canRaise: Boolean = false, val canTurn: Boolean = false, val picked: Boolean = false, val help: Boolean = false,
    /** Intermediate and Pro: several things can be picked, and get rules. [offers] fit to them, [rules] they have; the first of each pair goes back */
    val many: Boolean = false, val pickedPoints: List<P3> = emptyList(), val offers: List<Pair<String, String>> = emptyList(), val rules: List<Pair<String, String>> = emptyList(),
)
/** [settled]: it can't move or grow any more */
@Immutable data class CadCurve(val points: List<P3>, val picked: Boolean = false, val help: Boolean = false, val settled: Boolean = false)
/** Something that is closed all around: its border and its holes. [on]: it becomes a part of the solid. */
@Immutable data class CadArea(val loops: List<List<P3>>, val on: Boolean)

@Immutable data class CadValue(val key: String, val name: String, val value: String, val unit: String, val formula: String? = null)
@Immutable data class CadHandle(val id: String, val at: P3, val dir: P3)
@Immutable data class CadMark(val key: String, val name: String, val value: String, val lead: String, val a: P3, val b: P3, val fromA: P3, val fromB: P3, /** the side of the part it lies on; none when it is seen from everywhere */ val side: P3? = null)
/** in cubic millimeters, and what the model was before */
@Immutable data class CadCompared(val added: Double, val removed: Double, val size: P3, val volume: Double)
/** Cut open from the front, the side, the top or along a face ([way]). [deep] of [whole] millimeters are left out of the picture; [value] is how the first one is read. */
@Immutable data class CadInside(val way: String, val deep: Double, val whole: Double, val value: String)
@Immutable data class CadOffer(val text: String?, val label: String, val act: String)
@Immutable data class CadBusy(val text: String, val percent: Int, val canCancel: Boolean, /** a file is opened, not a step worked out */ val opens: Boolean = true)
@Immutable data class CadName(val name: String, val label: String, val value: String, val unit: String)
@Immutable data class CadPick(val name: String, val options: List<String>, val now: Int)
@Immutable data class CadStep(val id: Int, val name: String, val note: String?, val leftOut: Boolean)
/** [original]: the model can be had again as it came */
@Immutable data class CadSource(val name: String = "", val page: String = "", val license: String = "", val original: Boolean = false, val author: String = "", /** what the license allows, in plain words */ val allows: String? = null)

/** The drawing of the part on paper. [number] changes with everything that has to be drawn again; [ready]: it shows the part as it is now. */
@Immutable data class CadLeaf(
    val number: Long, val paper: String, /** American arrangement, else European */ val third: Boolean, /** "auto" or "1:2" */ val scale: String, val drawn: String, val scales: List<String>,
    /** front, side, top, slanted */
    val seats: List<String>, val hidden: Boolean, val holes: Boolean, val cut: Boolean, val body: Int = 0, val bodies: List<Pair<Int, String>> = emptyList(),
    val material: String = "", val person: String = "", val note: String = "", val date: String = "",
    val sizes: List<CadLeafSize> = emptyList(), /** what can be added from what is picked */ val offers: List<Pair<String, String>> = emptyList(), val said: String? = null, val ready: Boolean = true,
)
@Immutable data class CadLeafSize(val id: Int, val text: String, val picked: Boolean = false, val lost: Boolean = false)
/** What is on the sheet, in millimeters from its lower left corner. */
@Immutable class CadPaper(val width: Float, val height: Float, val lines: List<PaperLine>, val arrows: List<FloatArray>, val words: List<PaperWord>, val picked: List<FloatArray> = emptyList(), /** the middle of the size that is picked */ val size: androidx.compose.ui.geometry.Offset? = null)
/** [at]: x and y in turn. [dash]: lengths of its dashes and gaps, none for a full line */
@Immutable class PaperLine(val pen: String, val width: Float, val dash: List<Float>, val at: FloatArray)
/** [hold] 0: it begins at its place, 1: its middle is there, 2: it ends there. [height] is that of a capital letter. */
@Immutable class PaperWord(val x: Float, val y: Float, val height: Float, val text: String, val turn: Float, val hold: Int, val small: Boolean)
