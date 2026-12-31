package android.opengl

import android.content.Context
import android.content.res.Configuration
import android.view.MotionEvent
import android.view.View
import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.input.pointer.*
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import desk.Picture
import javax.microedition.khronos.egl.EGLConfig
import javax.microedition.khronos.opengles.GL10

object GLES30 {
    const val GL_RENDERER = 0x1F01; const val GL_SHADING_LANGUAGE_VERSION = 0x8B8C
    fun glGetString(what: Int): String? = if (what == GL_RENDERER) Picture.renderer else "OpenGL ES GLSL ES 3.00"
}

/** The 3D view: the engine draws into memory on a thread of its own ([Picture]), and Compose shows that picture. */
open class GLSurfaceView(ctx: Context) : View(ctx) {
    interface Renderer {
        fun onSurfaceCreated(gl: GL10?, config: EGLConfig?)
        fun onSurfaceChanged(gl: GL10?, w: Int, h: Int)
        fun onDrawFrame(gl: GL10?)
    }
    companion object { const val RENDERMODE_WHEN_DIRTY = 0 }
    var preserveEGLContextOnPause = false
    var renderMode = 0
    internal lateinit var renderer: Renderer
    private var error by mutableStateOf<String?>(null)

    fun setEGLContextClientVersion(v: Int) {}
    fun setEGLConfigChooser(r: Int, g: Int, b: Int, a: Int, depth: Int, stencil: Int) {}
    fun setRenderer(r: Renderer) { renderer = r }
    fun requestRender() = Picture.draw(this)

    override fun gone() = Picture.leave(this)

    @OptIn(androidx.compose.ui.ExperimentalComposeUiApi::class)
    @Composable
    override fun Draw(modifier: Modifier) {
        val density = LocalDensity.current.density
        val focus = LocalFocusManager.current
        LaunchedEffect(density) { onConfigurationChanged(Configuration().apply { densityDpi = (density * 160).toInt() }) }
        Box(modifier.onSizeChanged { width = it.width; height = it.height; Picture.size(this, it.width, it.height) }
            .drawBehind {
                Picture.shown.value?.let { p -> drawIntoCanvas { c ->
                    // while the window is being resized the last picture stands in, as large as it was
                    c.nativeCanvas.drawImage(p, 0f, 0f)
                } }
            }
            .pointerInput(this) {
                awaitPointerEventScope {
                    var held = false
                    while (true) {
                        val e = awaitPointerEvent()
                        val mouse = e.changes.first().type == PointerType.Mouse
                        val at = e.changes.map { it.position.x to it.position.y }
                        val b = e.buttons
                        val state = (if (b.isPrimaryPressed) MotionEvent.BUTTON_PRIMARY else 0) or (if (b.isSecondaryPressed) MotionEvent.BUTTON_SECONDARY else 0) or (if (b.isTertiaryPressed) MotionEvent.BUTTON_TERTIARY else 0)
                        val meta = if (e.keyboardModifiers.isCtrlPressed) android.view.KeyEvent.META_CTRL_ON else 0
                        val finger = e.changes.indexOfFirst { it.changedToDown() || it.changedToUp() }.coerceAtLeast(0)
                        val down = if (mouse) state != 0 else e.changes.any { it.pressed }
                        val what = when (e.type) {
                            PointerEventType.Press -> if (!held) MotionEvent.ACTION_DOWN else if (at.size > 1) MotionEvent.ACTION_POINTER_DOWN else -1
                            PointerEventType.Release -> if (!down) (if (held) MotionEvent.ACTION_UP else -1) else if (at.size > 1) MotionEvent.ACTION_POINTER_UP else -1
                            PointerEventType.Move -> if (held) MotionEvent.ACTION_MOVE else -1
                            else -> -1   // the wheel is taken by the screen around this view
                        }
                        if (what < 0) continue
                        if (what == MotionEvent.ACTION_DOWN) { held = true; focus.clearFocus() }
                        if (what == MotionEvent.ACTION_UP) held = false
                        onTouchEvent(MotionEvent(what, at, state, meta, mouse, finger)); e.changes.forEach { it.consume() }
                    }
                }
            })
    }
}
