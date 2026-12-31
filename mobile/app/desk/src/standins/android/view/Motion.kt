package android.view

import android.content.Context
import kotlin.math.hypot

object InputDevice { const val SOURCE_CLASS_POINTER = 2 }

/** What the mouse, a touchpad or a finger did, as Android tells it. */
class MotionEvent(val actionMasked: Int, private val points: List<Pair<Float, Float>>, val buttonState: Int = 0, val metaState: Int = 0,
                  private val mouse: Boolean = true, val actionIndex: Int = 0, private val wheel: Float = 0f) {
    val x get() = points[0].first; val y get() = points[0].second
    val pointerCount get() = points.size
    fun getX(i: Int) = points[i].first
    fun getY(i: Int) = points[i].second
    fun getToolType(i: Int) = if (mouse) TOOL_TYPE_MOUSE else TOOL_TYPE_FINGER
    fun getAxisValue(axis: Int) = wheel
    fun isFromSource(source: Int) = true
    companion object {
        const val ACTION_DOWN = 0; const val ACTION_UP = 1; const val ACTION_MOVE = 2; const val ACTION_CANCEL = 3
        const val ACTION_POINTER_DOWN = 5; const val ACTION_POINTER_UP = 6; const val ACTION_SCROLL = 8; const val ACTION_BUTTON_PRESS = 11; const val ACTION_BUTTON_RELEASE = 12
        const val TOOL_TYPE_FINGER = 1; const val TOOL_TYPE_MOUSE = 3; const val AXIS_VSCROLL = 9
        const val BUTTON_PRIMARY = 1; const val BUTTON_SECONDARY = 2; const val BUTTON_TERTIARY = 4
    }
}

/** Click, double click, long press. A click counts at once, as everywhere on a desktop: the second one is then the double click. */
class GestureDetector(c: Context, private val to: SimpleOnGestureListener) {
    open class SimpleOnGestureListener {
        open fun onSingleTapConfirmed(e: MotionEvent) = false
        open fun onDoubleTap(e: MotionEvent) = false
        open fun onLongPress(e: MotionEvent) {}
    }
    private var down: MotionEvent? = null; private var last: MotionEvent? = null; private var lastAt = 0L
    private var long = true
    private val timer = javax.swing.Timer(500) { down?.let { d -> down = null; if (long) to.onLongPress(d) } }.apply { isRepeats = false }
    fun setIsLongpressEnabled(on: Boolean) { long = on }
    fun onTouchEvent(e: MotionEvent): Boolean {
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> { down = e; if (long) timer.restart() }
            MotionEvent.ACTION_MOVE -> down?.let { if (hypot(e.x - it.x, e.y - it.y) > 4f) { down = null; timer.stop() } }
            MotionEvent.ACTION_UP -> {
                timer.stop(); val d = down ?: return true; down = null
                val before = last?.takeIf { System.nanoTime() - lastAt < 400_000_000L && hypot(d.x - it.x, d.y - it.y) < 8f }
                last = if (before == null) d else null; lastAt = System.nanoTime()
                return if (before != null) to.onDoubleTap(d) else to.onSingleTapConfirmed(MotionEvent(e.actionMasked, listOf(d.x to d.y), e.buttonState, e.metaState))
            }
            MotionEvent.ACTION_CANCEL -> { timer.stop(); down = null }
        }
        return true
    }
}

/** Two fingers on a touch screen. */
class ScaleGestureDetector(c: Context, private val to: SimpleOnScaleGestureListener) {
    open class SimpleOnScaleGestureListener { open fun onScale(d: ScaleGestureDetector) = false }
    var isQuickScaleEnabled = false
    var scaleFactor = 1f; private set
    var focusX = 0f; private set
    var focusY = 0f; private set
    private var span = 0f
    fun onTouchEvent(e: MotionEvent): Boolean {
        if (e.pointerCount < 2 || e.actionMasked != MotionEvent.ACTION_MOVE) { span = 0f; return true }
        val now = hypot(e.getX(1) - e.getX(0), e.getY(1) - e.getY(0))
        if (span > 0f && now > 0f) { scaleFactor = now / span; focusX = (e.getX(0) + e.getX(1)) / 2; focusY = (e.getY(0) + e.getY(1)) / 2; to.onScale(this) }
        span = now; return true
    }
}
