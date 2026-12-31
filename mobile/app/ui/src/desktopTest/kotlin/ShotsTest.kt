import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.test.captureToImage
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.background
import androidx.compose.ui.unit.dp
import androidx.compose.ui.graphics.asSkiaBitmap
import bench.demo.SHOTS
import bench.demo.on
import bench.theme.SCHEMES
import java.io.File
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertTrue
import org.jetbrains.skia.Bitmap
import org.jetbrains.skia.EncodedImageFormat
import org.jetbrains.skia.FilterMipmap
import org.jetbrains.skia.FilterMode
import org.jetbrains.skia.Image
import org.jetbrains.skia.MipmapMode
import org.jetbrains.skia.Rect
import org.jetbrains.skia.Surface

/**
 * Every situation on every device. Each picture is looked over by the machine and compared with the stored one.
 * -Pshots=13,tablet  only pictures with one of the numbers or names and one of the devices
 * -PshotsOut=DIR     also writes them in full size
 * -PshotsKeep        stores the pictures of this run as the new references
 */
class ShotsTest {
    private val only = System.getProperty("shots.only").orEmpty().split(',').filter { it.isNotBlank() }
    private val out = System.getProperty("shots.out")?.takeIf { it.isNotBlank() }?.let(::File)
    private val keep = System.getProperty("shots.keep") == "true"
    private val ref = File("src/desktopTest/reference")

    private fun run(d: Device) {
        val devices = only.filter { o -> DEVICES.any { it.id == o } }
        if (only == listOf("schemes") || devices.isNotEmpty() && d.id !in devices) return
        val names = only - devices.toSet() - "schemes"
        val problems = mutableListOf<String>()
        for (x in SHOTS) {
            if (names.isNotEmpty() && names.none { x.id.startsWith(it) || x.id.contains(it) && it.toIntOrNull() == null }) continue
            // wide windows show these steps in the arrangement of the present screens, which is not drawn here
            if (!d.id.startsWith("phone") && x.id.take(2).toInt() in 4..21) continue
            // upright: the pages of the design tool, where the tools, the picture and the panel share a narrow window
            if (d == UPRIGHT && "-cad-" !in x.id) continue
            bench.model.Units.inches = x.inches
            val p = picture(d, x.on(d.id.startsWith("phone"))(SCHEMES[0].dark))
            out?.let { p.image.save(File(it, "${x.id}-${d.id}.png")) }
            problems += p.problems.map { "${x.id} on ${d.id}: $it" }
            compare(p.image, File(ref, "${x.id}-${d.id}.png"))?.let { problems += "${x.id} on ${d.id}: $it" }
            // pictures live outside the Java heap, which does not know how much they weigh
            p.image.asSkiaBitmap().close(); System.gc()
        }
        assertTrue(problems.isEmpty(), problems.size.toString() + " things to look at:\n" + problems.joinToString("\n"))
    }

    private fun small(b: ImageBitmap): Bitmap {
        val i = Image.makeFromBitmap(b.asSkiaBitmap()); val k = 700f / maxOf(i.width, i.height)
        val s = Surface.makeRasterN32Premul((i.width * k).toInt(), (i.height * k).toInt())
        s.canvas.drawImageRect(i, Rect.makeWH(i.width.toFloat(), i.height.toFloat()), Rect.makeWH(s.width.toFloat(), s.height.toFloat()), FilterMipmap(FilterMode.LINEAR, MipmapMode.LINEAR), null, true)
        return Bitmap.makeFromImage(s.makeImageSnapshot())
    }

    /** nothing when the picture is the stored one within a hair (another computer may round a color differently), else where it differs */
    private fun compare(now: ImageBitmap, f: File): String? {
        val a = small(now)
        if (keep || !f.exists()) {
            if (!keep) return "no stored picture yet"
            f.parentFile.mkdirs(); f.writeBytes(Image.makeFromBitmap(a).encodeToData(EncodedImageFormat.PNG)!!.bytes); return null
        }
        val b = Bitmap.makeFromImage(Image.makeFromEncoded(f.readBytes()))
        if (a.width != b.width || a.height != b.height) return "another size than the stored picture"
        var worst = 0f; var at = ""; val n = 14
        for (y in 0 until a.height step n) for (x in 0 until a.width step n) {
            var sum = 0; var cnt = 0
            for (yy in y until minOf(y + n, a.height)) for (xx in x until minOf(x + n, a.width)) { val p = a.getColor(xx, yy); val q = b.getColor(xx, yy); for (s in listOf(0, 8, 16)) sum += abs((p shr s and 255) - (q shr s and 255)); cnt += 3 }
            val m = sum.toFloat() / cnt; if (m > worst) { worst = m; at = "${x * 100 / a.width} %, ${y * 100 / a.height} %" }
        }
        return if (worst > 2.5f) "differs from the stored picture by $worst at $at" else null
    }

    /** One picture with the same screen in every scheme, dark beside light. */
    @Test fun schemes() {
        if (only.isNotEmpty() && "schemes" !in only) return
        val d = Device("sheet", "", 1366, 768, 1f)
        val looks = (SCHEMES.map { it.id } + listOf(bench.theme.Look.DEVICE, bench.theme.Look.OWN))
        val cw = 800; val ch = 450; val gap = 16
        val sheet = Surface.makeRasterN32Premul(4 * cw + 5 * gap, 4 * ch + 5 * gap)
        sheet.canvas.clear(0xFF6A6E72.toInt())
        val problems = mutableListOf<String>()
        looks.forEachIndexed { i, id -> for ((j, l) in listOf(bench.theme.Light.Dark, bench.theme.Light.Light).withIndex()) {
            val x = SHOTS.first { it.id.startsWith("08") }.state(SCHEMES[0].dark)
            val p = picture(d, x.copy(look = bench.theme.Look(id, l)))
            problems += p.problems.map { "$id $l: $it" }
            val col = (i % 2) * 2 + j; val row = i / 2
            sheet.canvas.drawImageRect(Image.makeFromBitmap(p.image.asSkiaBitmap()), Rect.makeWH(1366f, 768f), Rect.makeXYWH((gap + col * (cw + gap)).toFloat(), (gap + row * (ch + gap)).toFloat(), cw.toFloat(), ch.toFloat()), FilterMipmap(FilterMode.LINEAR, MipmapMode.LINEAR), null, true)
            p.image.asSkiaBitmap().close(); System.gc()
        } }
        out?.let { File(it, "schemes.png").writeBytes(sheet.makeImageSnapshot().encodeToData(EncodedImageFormat.PNG)!!.bytes) }
        assertTrue(problems.isEmpty(), problems.joinToString("\n"))
    }

    /** Every drawing of Pro small and large, with values from nothing to far too much: none may hang or fall over. */
    @OptIn(androidx.compose.ui.test.ExperimentalTestApi::class)
    @Test fun drawings() {
        if (only.isNotEmpty() && "drawings" !in only) return
        val keys = (bench.model.ALSO.entries.distinctBy { it.value.draw to it.value.choice }.map { it.key } + listOf("wall_sequence", "enable_arc_fitting", "reduce_crossing_wall", "only_one_wall_top", "detect_thin_wall", "alternate_extra_wall")).distinct()
        for (v in listOf("", "0", "1", "true", "0.42", "110%", "-1", "100000", "nil", "outer wall/inner wall")) androidx.compose.ui.test.runSkikoComposeUiTest(androidx.compose.ui.geometry.Size(1500f, 1500f)) {
            setContent { androidx.compose.runtime.CompositionLocalProvider(bench.platform.LocalPlatform provides androidx.compose.runtime.remember { bench.PretendPlatform(still = true) }) { bench.theme.BenchTheme {
                androidx.compose.foundation.layout.FlowRow(androidx.compose.ui.Modifier.background(bench.theme.Bench.colors.panel).padding(8.dp)) {
                    for (k in keys) androidx.compose.foundation.layout.Row(androidx.compose.ui.Modifier.width(360.dp).padding(6.dp)) {
                        bench.screens.SettingDrawing(k, v, androidx.compose.ui.Modifier.size(30.dp)); bench.screens.SettingDrawing(k, v, androidx.compose.ui.Modifier.padding(start = 8.dp).size(300.dp, 112.dp), big = true, text = v)
                    }
                }
            } } }
            waitForIdle()
            if (v == "1") out?.let { File(it, "drawings.png").writeBytes(Image.makeFromBitmap(onAllNodes(androidx.compose.ui.test.isRoot())[0].captureToImage().asSkiaBitmap()).encodeToData(EncodedImageFormat.PNG)!!.bytes) }
        }
    }

    @Test fun tablet() = run(TABLET)
    @Test fun tabletUpright() = run(UPRIGHT)
    @Test fun phone() = run(PHONE)
    @Test fun phoneSideways() = run(SIDEWAYS)
    @Test fun chromebook() = run(CHROMEBOOK)
    @Test fun desktop() = run(DESKTOP)
}
