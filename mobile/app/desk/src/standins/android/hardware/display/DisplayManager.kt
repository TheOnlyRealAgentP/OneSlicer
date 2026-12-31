package android.hardware.display

import android.util.DisplayMetrics
import java.awt.GraphicsEnvironment

class Display(private val d: java.awt.GraphicsDevice) {
    val displayId = 0; val name: String get() = d.iDstring
    fun getRealMetrics(m: DisplayMetrics) { m.widthPixels = d.displayMode.width; m.heightPixels = d.displayMode.height; m.density = d.defaultConfiguration.defaultTransform.scaleX.toFloat(); m.densityDpi = (m.density * 160).toInt() }
}
class DisplayManager { val displays: Array<Display> get() = runCatching { GraphicsEnvironment.getLocalGraphicsEnvironment().screenDevices.map(::Display).toTypedArray() }.getOrDefault(emptyArray()) }
