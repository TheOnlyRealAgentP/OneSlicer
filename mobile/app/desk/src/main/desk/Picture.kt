package desk

import android.opengl.GLSurfaceView
import androidx.compose.runtime.mutableStateOf
import org.jetbrains.skia.ColorAlphaType
import org.jetbrains.skia.ColorType
import org.jetbrains.skia.Data
import org.jetbrains.skia.Image
import org.jetbrains.skia.ImageInfo
import org.jetbrains.skia.impl.BufferUtil
import org.orcaport.mobile.engine.Native

/** The engine's picture of the 3D view, drawn on one thread that lives as long as the program: the view may come and go. */
object Picture {
    val shown = mutableStateOf<Image?>(null)
    val error = mutableStateOf<String?>(null)
    @Volatile var renderer = ""; private set
    @Volatile var frames = 0L; private set
    /** the last pictures' times in milliseconds: drawing, fetching */
    @Volatile var times = 0f to 0f; private set

    private val lock = Object()
    private var view: GLSurfaceView? = null
    private var wide = 0; private var high = 0
    private var wanted = false
    private var fresh = true   // a new view: told its size first
    private var thread: Thread? = null

    private val log = System.getProperty("app.log") != null
    private fun say(s: () -> String) { if (log) System.err.println("3D view: " + s()) }
    fun size(v: GLSurfaceView, w: Int, h: Int) = synchronized(lock) { say { "size $w x $h of ${System.identityHashCode(v)}" }; if (w > 0 && h > 0) { if (view !== v) fresh = true; view = v; wide = w; high = h; go() } }
    fun draw(v: GLSurfaceView) = synchronized(lock) { if (view !== v) say { "asked by ${System.identityHashCode(v)}, shown is ${view?.let(System::identityHashCode)}" }; if (view === v) go() }
    fun leave(v: GLSurfaceView) = synchronized(lock) { say { "gone ${System.identityHashCode(v)}" }; if (view === v) view = null }
    private fun go() { wanted = true; if (thread == null) thread = Kit.aside("3D view", ::run); lock.notifyAll() }

    private var ended = false
    /** Before the program ends: the graphics driver puts itself away then, and a picture that is still being drawn would crash in it. False: it did not finish in time. */
    fun end(): Boolean {
        val t = synchronized(lock) { ended = true; lock.notifyAll(); thread } ?: return true
        t.join(2000); return !t.isAlive
    }

    private fun run() {
        var w = 0; var h = 0
        while (true) {
            var v: GLSurfaceView; var nw: Int; var nh: Int; var new: Boolean
            synchronized(lock) {
                while (!ended && (!wanted || view == null)) lock.wait()
                if (ended) return
                wanted = false; v = view!!; nw = wide; nh = high; new = fresh; fresh = false
            }
            try {
                if (w == 0) {
                    val e = Native.glOpen(nw, nh)
                    if (e != null) { error.value = e; System.err.println("3D view: $e"); return }
                    renderer = Native.glName()
                    w = nw; h = nh
                } else if ((nw != w || nh != h) && Native.glSize(nw, nh)) { w = nw; h = nh }
                if (new) { v.renderer.onSurfaceCreated(null, null); v.renderer.onSurfaceChanged(null, w, h) }
                val t0 = System.nanoTime()
                v.renderer.onDrawFrame(null)
                val t1 = System.nanoTime()
                val row = w * 4
                val data = Data.makeUninitialized(row * h)
                val b = BufferUtil.getByteBufferFromPointer(data.writableData(), row * h)
                if (Native.glRead(b, true)) {
                    val i = Image.makeRaster(ImageInfo(w, h, ColorType.RGBA_8888, ColorAlphaType.OPAQUE), data, row)
                    frames++
                    times = (t1 - t0) / 1e6f to (System.nanoTime() - t1) / 1e6f
                    javax.swing.SwingUtilities.invokeLater { val old = shown.value; shown.value = i; old?.close() }
                }
                data.close()
                // no display to wait for as on Android: a view that keeps moving, or waits for the engine, gets 80 pictures a second at most
                val rest = 12 - (System.nanoTime() - t0) / 1_000_000
                if (rest > 0) Thread.sleep(rest)
            } catch (e: Throwable) { System.err.println("3D view: $e") }
        }
    }
}
