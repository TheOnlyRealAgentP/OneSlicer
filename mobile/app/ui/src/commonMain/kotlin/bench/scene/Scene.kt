package bench.scene

import androidx.compose.runtime.Immutable
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.min
import kotlin.math.sin
import kotlin.math.sqrt
import kotlin.math.tan

/** A place on or above the plate, in millimeters: x to the right, y to the back, z up. */
@Immutable
data class P3(val x: Float, val y: Float, val z: Float) {
    operator fun plus(o: P3) = P3(x + o.x, y + o.y, z + o.z)
    operator fun minus(o: P3) = P3(x - o.x, y - o.y, z - o.z)
    operator fun times(k: Float) = P3(x * k, y * k, z * k)
    fun dot(o: P3) = x * o.x + y * o.y + z * o.z
    fun cross(o: P3) = P3(y * o.z - z * o.y, z * o.x - x * o.z, x * o.y - y * o.x)
    fun unit() = this * (1f / sqrt(dot(this)).coerceAtLeast(1e-9f))
}

/** Where one looks from: turned by [azimuth], raised by [elevation] degrees, [dist] millimeters from [target]. */
@Immutable
data class Eye(val target: P3, val dist: Float, val azimuth: Float, val elevation: Float, val fov: Float = 24f, val ortho: Boolean = false) {
    /** where the eye is */
    val from: P3 get() { val a = azimuth * PI.toFloat() / 180f; val e = elevation * PI.toFloat() / 180f; return target + P3(sin(a) * cos(e), -cos(a) * cos(e), sin(e)) * dist }
}

/**
 * Turns places in the 3D view into places on the screen, so that sizes, handles and lessons sit exactly on the model.
 * [free] is the part of the view that no panel covers; what the eye looks at sits in its middle. The engine uses the
 * same rule (lookkit/src/scene/math.rs), the two are compared in a test.
 */
@Immutable
class Camera(eye: Eye, val free: Rect) {
    private val a = eye.azimuth * PI.toFloat() / 180f
    private val e = eye.elevation * PI.toFloat() / 180f
    private val from = eye.target + P3(sin(a) * cos(e), -cos(a) * cos(e), sin(e)) * eye.dist
    private val front = (eye.target - from).unit()
    private val right = front.cross(if (abs(front.z) > 0.999f) P3(-sin(a), cos(a), 0f) else P3(0f, 0f, 1f)).unit()
    private val up = right.cross(front)
    private val ortho = eye.ortho
    private val flat = 0.5f * min(free.width, free.height) / tan(eye.fov * PI.toFloat() / 360f) / eye.dist
    private val focal = 0.5f * min(free.width, free.height) / tan(eye.fov * PI.toFloat() / 360f)

    /** looks straight at a plane that faces this way, or nearly so */
    fun straightAt(out: P3) = front.dot(out) < -0.998f

    fun at(p: P3): Offset {
        val d = p - from
        if (ortho) return Offset(free.center.x + flat * d.dot(right), free.center.y - flat * d.dot(up))
        val z = d.dot(front)
        return Offset(free.center.x + focal * d.dot(right) / z, free.center.y - focal * d.dot(up) / z)
    }
    fun at(x: Float, y: Float, z: Float) = at(P3(x, y, z))

    /** pixels a millimeter takes at this place */
    fun scale(p: P3): Float = if (ortho) flat else focal / (p - from).dot(front)

    /** the smallest upright rectangle around a box in space */
    fun around(lo: P3, hi: P3): Rect {
        var l = Float.MAX_VALUE; var t = Float.MAX_VALUE; var r = -Float.MAX_VALUE; var b = -Float.MAX_VALUE
        for (x in listOf(lo.x, hi.x)) for (y in listOf(lo.y, hi.y)) for (z in listOf(lo.z, hi.z)) {
            val p = at(x, y, z)
            l = min(l, p.x); t = min(t, p.y); r = maxOf(r, p.x); b = maxOf(b, p.y)
        }
        return Rect(l, t, r, b)
    }
}

/** How a model is drawn. */
enum class SceneLook { Solid, Lines, Design }
enum class SceneShade { Kind, Speed }

/** One model on the plate. [lo] and [hi] are its box around its own origin. */
@Immutable
data class ScenePart(
    val shape: String, val x: Float, val y: Float, val z: Float = 0f, val turn: Float = 0f, val color: Color? = null,
    val selected: Boolean = false, val blocked: Boolean = false, val supports: Boolean = false, val ghost: Boolean = false,
)

/** What the 3D view shows. The engine draws it, colors come from the scheme by role. */
@Immutable
data class SceneSpec(
    val eye: Eye,
    val free: Rect,
    val parts: List<ScenePart> = emptyList(),
    /** the printable area; 0 x 0: a work plane for designing */
    val plate: Pair<Float, Float> = 220f to 220f,
    val numbers: Boolean = true,
    /** where the plate lies, and what its corner counts as (some printers count from the middle) */
    val corner: Pair<Float, Float> = 0f to 0f, val count: Pair<Float, Float> = 0f to 0f,
    val blocked: List<Rect> = emptyList(),
    val look: SceneLook = SceneLook.Solid,
    /** the preview: printed up to this height */
    val cut: Float = 1e9f,
    val layer: Float = 0.2f,
    val shade: SceneShade = SceneShade.Kind,
) {
    val camera: Camera by lazy(LazyThreadSafetyMode.NONE) { Camera(eye, free) }
}
