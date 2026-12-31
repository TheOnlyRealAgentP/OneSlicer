import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.background
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asSkiaBitmap
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SkikoComposeUiTest
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import bench.PretendPlatform
import bench.demo.PretendEngine
import bench.model.UiState
import bench.parts.Txt
import bench.platform.LocalPlatform
import bench.screens.App
import bench.theme.Bench
import bench.theme.BenchTheme
import bench.theme.Light
import java.io.File
import org.jetbrains.skia.EncodedImageFormat
import org.jetbrains.skia.Image

/** A screen to draw on: its pixels, how many of them make a dp, and the room its system takes. */
class Device(val id: String, val name: String, val w: Int, val h: Int, val density: Float, val top: Dp = 0.dp, val bottom: Dp = 0.dp, val side: Dp = 0.dp, val clock: Boolean = false, /** there are pictures to compare with; else it is only looked over */ val stored: Boolean = true) {
    val bars get() = PaddingValues(start = side, top = top, bottom = bottom)
}

val TABLET = Device("tablet", "Tablet, 2960 x 1848", 2960, 1848, 1.75f, 28.dp, 20.dp, clock = true)
val PHONE = Device("phone", "Phone, 1080 x 2340", 1080, 2340, 2.625f, 34.dp, 18.dp, clock = true)
/** the narrowest phones that are still around: nothing may be cut off there either */
val NARROW = Device("phone-360", "Phone, 360 x 780 dp", 1080, 2340, 3f, 30.dp, 16.dp, clock = true, stored = false)
val SIDEWAYS = Device("phone-side", "Phone on its side, 2340 x 1080", 2340, 1080, 2.625f, bottom = 12.dp, side = 34.dp)
val CHROMEBOOK = Device("chromebook", "Chromebook, 1366 x 768", 1366, 768, 1f)
val DESKTOP = Device("desktop", "Desktop, 1920 x 1080", 1920, 1080, 1f)
/** the same tablet held upright: the panel stands beside the picture there too, and takes a third of it */
val UPRIGHT = Device("tablet-upright", "Tablet upright, 1848 x 2960", 1848, 2960, 1.75f, 28.dp, 20.dp, clock = true)
val DEVICES = listOf(TABLET, UPRIGHT, PHONE, NARROW, SIDEWAYS, CHROMEBOOK, DESKTOP)

private val cache = File(System.getProperty("shots.cache") ?: "build/scene-cache")

/** The app on a device, with the thin line of the system at the top as it is on real ones. */
@Composable
fun OnDevice(d: Device, e: PretendEngine, rtl: Boolean = false) {
    val platform = PretendPlatform(d.bars, still = true, cache = cache)
    CompositionLocalProvider(LocalLayoutDirection provides if (rtl) LayoutDirection.Rtl else LayoutDirection.Ltr) {
        Box(Modifier.fillMaxSize()) {
            App(e.s, e, platform)
            CompositionLocalProvider(LocalPlatform provides platform) { BenchTheme(e.s.look) { if (d.clock) SystemLine(d) } }
        }
    }
}

@Composable
private fun SystemLine(d: Device) {
    val c = Bench.colors.ink2
    Row(Modifier.fillMaxWidth().height(d.top).padding(horizontal = 18.dp), verticalAlignment = Alignment.CenterVertically) {
        Txt("9:41", style = Bench.type.small, color = c); Spacer(Modifier.weight(1f))
        for (h in listOf(4, 6, 8, 10)) Box(Modifier.padding(start = 1.5.dp).height(10.dp).width(3.dp), Alignment.BottomCenter) { Box(Modifier.width(3.dp).height(h.dp).background(c)) }
        Spacer(Modifier.width(7.dp)); Box(Modifier.size(20.dp, 10.dp).background(c.copy(alpha = 0.4f)), Alignment.CenterStart) { Box(Modifier.size(15.dp, 10.dp).background(c)) }
    }
}

class Picture(val image: ImageBitmap, val problems: List<String>)

/** Draws a state on a device and looks it over: cut-off texts, small targets, things without a name. */
@OptIn(ExperimentalTestApi::class)
fun picture(d: Device, s: UiState, textScale: Float = 1f, rtl: Boolean = false): Picture {
    lateinit var out: Picture
    runSkikoComposeUiTest(Size(d.w.toFloat(), d.h.toFloat()), Density(d.density, textScale)) {
        val e = PretendEngine(s)
        setContent { OnDevice(d, e, rtl) }
        waitForIdle()
        out = Picture(onRoot0().captureToImage(), check(onRoot0().fetchSemanticsNode(), d, s.mode == bench.model.Mode.Pro))
    }
    return out
}

@OptIn(ExperimentalTestApi::class)
private fun SkikoComposeUiTest.onRoot0() = onAllNodes(isRoot())[0]

/** What a machine can see: everything a person should not have to report. */
fun check(root: SemanticsNode, d: Device, dense: Boolean = false): List<String> {
    val out = mutableListOf<String>()
    val window = Rect(0f, 0f, d.w.toFloat(), d.h.toFloat())
    fun name(n: SemanticsNode): String = n.config.getOrNull(SemanticsProperties.ContentDescription)?.joinToString() ?: n.config.getOrNull(SemanticsProperties.Text)?.joinToString { it.text } ?: n.children.joinToString(" / ") { name(it) }.take(80)
    fun visit(n: SemanticsNode, scrolls: Boolean) {
        val inScroll = scrolls || n.config.getOrNull(SemanticsProperties.VerticalScrollAxisRange) != null || n.config.getOrNull(SemanticsProperties.HorizontalScrollAxisRange) != null
        val b = n.boundsInRoot
        val seen = b.width > 0 && b.height > 0 && b.overlaps(window)
        if (seen) {
            n.config.getOrNull(SemanticsActions.GetTextLayoutResult)?.action?.let { get ->
                val l = mutableListOf<TextLayoutResult>(); get(l)
                l.firstOrNull()?.let { r -> if (r.multiParagraph.didExceedMaxLines || r.multiParagraph.height > r.size.height + 2 || (0 until r.lineCount).any { r.isLineEllipsized(it) }) out += "cut off: \"${r.layoutInput.text.text.take(60)}\"" }
            }
            val press = n.config.getOrNull(SemanticsActions.OnClick) != null && n.config.getOrNull(SemanticsProperties.Disabled) == null
            if (press) {
                val t = n.touchBoundsInRoot; val need = (if (dense) 44f else 47.5f) * d.density   // 48 dp, less a hairline; 44 in Pro's dense lists
                if (!inScroll || (b.top >= 0 && b.bottom <= d.h)) if (minOf(t.width, t.height) < need - 0.5f) out += "small target ${(t.width / d.density).toInt()} x ${(t.height / d.density).toInt()} dp: ${name(n)}"
                if (name(n).isBlank()) out += "no name: a target at ${b.topLeft / d.density}"
                if (!inScroll && (b.left < -1 || b.top < -1 || b.right > d.w + 1 || b.bottom > d.h + 1)) out += "outside the window: ${name(n)}"
            }
        }
        n.children.forEach { visit(it, inScroll) }
    }
    visit(root, false)
    return out.distinct()
}

fun ImageBitmap.save(f: File) { f.parentFile.mkdirs(); f.writeBytes(Image.makeFromBitmap(asSkiaBitmap()).encodeToData(if (f.extension == "jpg") EncodedImageFormat.JPEG else EncodedImageFormat.PNG, 88)!!.bytes) }
