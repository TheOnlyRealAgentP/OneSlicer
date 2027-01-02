package bench.model

import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.ImageBitmap

/** One thing that can be chosen about a maker (src/makers says which there are, and which of them mean something now). */
@Immutable
data class MakeField(
    val key: String, val name: String, val note: String?, /** the heading it stands below */ val section: String, /** size, slider, count, choice, switch, text, color */ val kind: String, val value: String, val unit: String = "",
    val min: String = "", val max: String = "", val options: List<Pair<String, String>> = emptyList(), /** only for those who asked for more than Easy */ val more: Boolean = false, /** never kept */ val secret: Boolean = false,
    /** a small drawing for each choice, as a line in a square of 24 */ val drawings: Map<String, String> = emptyMap(), /** the answer is kept for each printer */ val remember: Boolean = false,
) { val on get() = value == "true" }

/** The picture a maker begins with; [crop]: the part that is used, left, top, right, bottom in shares of it. */
@Immutable
data class MakePicture(val name: String, val w: Int, val h: Int, val crop: List<Float>, val image: ImageBitmap?)

/** A maker as it is open: a photo, a text or a few numbers become something to print. */
@Immutable
data class MakeState(
    val id: String = "", val name: String = "", val line: String = "", val takesPicture: Boolean = false, val secrets: Boolean = false, val fields: List<MakeField> = emptyList(), val picture: MakePicture? = null,
    /** what is missing or will not do */ val wrong: String? = null, val notes: List<String> = emptyList(), /** width, depth, height as text */ val size: String? = null, val grams: Double? = null, val ready: Boolean = false,
    /** seen with light behind it, or not; nothing: it is not made for that */ val light: Boolean? = null,
    /** it is being made, or put on the plate: what is said about it */ val working: String? = null,
    /** drawings that go with what is said, as lines in a field of 200 x 60 */ val sketches: List<String> = emptyList(),
    /** it can be opened in the design tool */ val design: Boolean = false,
)
