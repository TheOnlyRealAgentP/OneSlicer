package org.orcaport.mobile.ui

import android.graphics.Bitmap
import android.graphics.Canvas
import android.util.LruCache
import androidx.compose.foundation.Image
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.caverock.androidsvg.SVG
import java.io.File

/** Orca's own artwork (resources/images, unpacked by the engine), as the desktop draws it. */
object OrcaAssets {
    lateinit var resources: File
    private val teal = Regex("#(009688|00967d|00ae42|26a69a)", RegexOption.IGNORE_CASE)
    private val white = Regex("#fff(fff)?\\b|\\bwhite\\b", RegexOption.IGNORE_CASE)
    private val cache = LruCache<String, ImageBitmap>(400)

    fun file(name: String): File = File(resources, "images/$name")

    /** the dark-theme variant ("<name>_dark.svg") when the desktop has one, like ScalableBitmap does */
    fun svgName(name: String, dark: Boolean): String {
        val base = name.removeSuffix(".svg")
        if (dark && !base.endsWith("_dark") && file("${base}_dark.svg").exists()) return "${base}_dark.svg"
        return "$base.svg"
    }

    fun bitmap(name: String, widthPx: Int, heightPx: Int = widthPx): ImageBitmap? {
        val accent = Skin.colors?.signal?.let { "#%06x".format(it.toArgb() and 0xFFFFFF) }
        val onMain = Skin.colors?.onMain?.let { "#%06x".format(it.toArgb() and 0xFFFFFF) } ?: "#ffffff"
        val key = "$name@$widthPx x $heightPx$accent$onMain"
        cache.get(key)?.let { return it }
        val f = file(name)
        if (!f.exists()) return null
        val bmp = runCatching {
            if (name.endsWith(".svg")) {
                val svg = if (accent == null) f.inputStream().use { SVG.getFromInputStream(it) } else SVG.getFromString(f.readText().replace(teal, accent).let { if (name.startsWith("check_on")) it.replace(white, onMain) else it })
                svg.setDocumentWidth(widthPx.toFloat()); svg.setDocumentHeight(heightPx.toFloat())
                val b = Bitmap.createBitmap(widthPx.coerceAtLeast(1), heightPx.coerceAtLeast(1), Bitmap.Config.ARGB_8888)
                svg.renderToCanvas(Canvas(b))
                b
            } else android.graphics.BitmapFactory.decodeFile(f.absolutePath)
        }.getOrNull() ?: return null
        val ib = bmp.asImageBitmap()
        cache.put(key, ib)
        return ib
    }

    val font: FontFamily by lazy {
        runCatching {
            FontFamily(
                Font(File(resources, "fonts/HarmonyOS_Sans_SC_Regular.ttf"), FontWeight.Normal),
                Font(File(resources, "fonts/HarmonyOS_Sans_SC_Bold.ttf"), FontWeight.Bold),
                Font(File(resources, "fonts/HarmonyOS_Sans_SC_Bold.ttf"), FontWeight.SemiBold),
            )
        }.getOrDefault(FontFamily.Default)
    }
}

/** An Orca icon by file name ("toolbar_move", "param_layer_height" ...), dark variant picked automatically. */
@Composable
fun OrcaIcon(name: String, size: Dp, modifier: Modifier = Modifier, height: Dp = size, darkVariant: Boolean = darkNow(), alpha: Float = 1f,
             tint: androidx.compose.ui.graphics.Color? = null) {
    val own = if (Skin.on) OWN_ICONS[name] else null
    if (own != null) {   // on a bar (no dark variant asked for) the bar's ink, elsewhere the panel's
        val ink = tint ?: if (darkVariant || Skin.dark == false && name.startsWith("canvas")) desk().text else if (name.startsWith("topbar") || name.startsWith("tab_") || name == "calib_sf") FrameColors.text else if (name == "sidebutton_dropdown") OrcaColors.onAccent else desk().text
        androidx.compose.foundation.layout.Box(modifier.size(size, height), androidx.compose.ui.Alignment.Center) { bench.icons.Ico(own, size = minOf(size, 24.dp), color = ink.copy(alpha = ink.alpha * if (name.endsWith("_inactive")) 0.35f else alpha)) }
        return
    }
    val d = LocalDensity.current
    val w = with(d) { size.roundToPx() }; val h = with(d) { height.roundToPx() }
    val file = remember(name, darkVariant) { OrcaAssets.svgName(name, darkVariant) }
    val bmp = remember(file, w, h, Skin.colors) { OrcaAssets.bitmap(file, w, h) }
    if (bmp != null) Image(bmp, null, modifier.size(size, height), alpha = alpha,
        colorFilter = tint?.let { androidx.compose.ui.graphics.ColorFilter.tint(it) })
    else androidx.compose.foundation.layout.Spacer(modifier.size(size, height))
}

val Int.px: Dp get() = this.dp
