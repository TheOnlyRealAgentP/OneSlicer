package bench

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asComposeImageBitmap
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import bench.demo.sceneJson
import bench.icons.Ico
import bench.icons.Icons

import bench.parts.Txt
import bench.platform.DeviceColors
import bench.platform.FileHost
import bench.platform.FileKinds
import bench.platform.Lookkit
import bench.platform.Permission
import bench.platform.PermissionHost
import bench.platform.PickedFile
import bench.platform.Platform
import bench.platform.RustSchemes
import bench.platform.SceneHost
import bench.platform.WebControl
import bench.platform.WebDownload
import bench.platform.WebHost
import bench.platform.WebPlace
import bench.scene.SceneSpec
import bench.screens.ModelPicture
import bench.theme.Bench
import bench.theme.Gap
import bench.theme.Palette
import java.io.File
import java.nio.ByteBuffer
import java.security.MessageDigest
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.jetbrains.skia.Bitmap
import org.jetbrains.skia.ColorAlphaType
import org.jetbrains.skia.ColorType
import org.jetbrains.skia.EncodedImageFormat
import org.jetbrains.skia.Image
import org.jetbrains.skia.ImageInfo

/** Stands in for the system: the 3D view is drawn by lookkit, the web page is a sketch, files and permissions do nothing. */
class PretendPlatform(private val bars: PaddingValues = PaddingValues(), override val still: Boolean = false, private val device: DeviceColors? = DeviceColors(Color(0xFF9CC7E8), Color(0xFF7C858C)), wait: Boolean = true, cache: File? = null) : Platform {
    override val scene: SceneHost = DrawnScene(wait, cache)
    override val web: WebHost = SketchedPage
    override val files = object : FileHost { override suspend fun open(kinds: FileKinds, several: Boolean) = emptyList<PickedFile>(); override suspend fun save(name: String, write: suspend (String) -> Unit) = false }
    override val permissions = object : PermissionHost { override fun has(what: Permission) = false; override suspend fun ask(what: Permission) = false }
    override val schemes = RustSchemes
    @Composable override fun deviceColors(dark: Boolean) = device
    @Composable override fun bars() = bars
}

/** The 3D view as a picture from Rust. [wait]: finish it before the frame is done (for pictures), else draw it in the background. */
private class DrawnScene(private val wait: Boolean, private val cache: File?) : SceneHost {
    private val version by lazy { System.getProperty("lookkit.path")?.let { File(it).readBytes().let { b -> sha(b) } } ?: "" }

    @Composable
    override fun View(spec: SceneSpec, colors: Palette, dark: Boolean, modifier: Modifier) = BoxWithConstraints(modifier) {
        val density = LocalDensity.current.density
        val w = constraints.maxWidth; val h = constraints.maxHeight
        if (w <= 0 || h <= 0) return@BoxWithConstraints
        val order = remember(spec, colors, dark, w, h, density) { sceneJson(spec, colors, dark, w, h, density) }
        val picture: ImageBitmap? = if (wait) remember(order) { draw(order, w, h) } else {
            val p by produceState<ImageBitmap?>(null, order) { value = withContext(Dispatchers.Default) { draw(order, w, h) } }; p
        }
        Canvas(Modifier.fillMaxSize()) { if (picture != null) drawImage(picture, dstSize = IntSize(w, h)) else drawRect(colors.sceneGround) }
    }

    private fun draw(order: String, w: Int, h: Int): ImageBitmap {
        val file = cache?.let { File(it, sha((version + order).toByteArray()) + ".png") }
        if (file?.exists() == true) return Image.makeFromEncoded(file.readBytes()).let { i -> Bitmap.makeFromImage(i).asComposeImageBitmap() }
        val out = ByteBuffer.allocateDirect(w * h * 4)
        Lookkit.draw(order, out)?.let { error("the 3D picture: $it") }
        val bytes = ByteArray(w * h * 4).also { out.get(it) }
        val b = Bitmap().apply { allocPixels(ImageInfo(w, h, ColorType.RGBA_8888, ColorAlphaType.OPAQUE)); installPixels(bytes) }
        if (file != null) { file.parentFile.mkdirs(); File(file.path + ".part").let { t -> t.writeBytes(Image.makeFromBitmap(b).encodeToData(EncodedImageFormat.PNG)!!.bytes); t.renameTo(file) } }
        return b.asComposeImageBitmap()
    }
    private fun sha(b: ByteArray) = MessageDigest.getInstance("SHA-256").digest(b).joinToString("") { "%02x".format(it) }.take(32)
}

/** A page of a model site as a sketch. It copies nobody's page and says what it is. */
private object SketchedPage : WebHost {
    @Composable
    override fun Page(url: String, onPlace: (WebPlace) -> Unit, onDownload: (WebDownload) -> Unit, control: WebControl, modifier: Modifier) {
        val host = url.substringAfter("://").removePrefix("www.").substringBefore('/')
        val ground = Color(0xFFF4F5F6); val bar = Color(0xFFD9DCDF); val ink = Color(0xFF26292C); val quiet = Color(0xFF6A7076)
        BoxWithConstraints(modifier.background(ground)) {
            val wide = maxWidth > 700.dp
            Column(Modifier.fillMaxSize()) {
                Row(Modifier.fillMaxWidth().background(Color.White).height(52.dp).padding(horizontal = Gap.xl), verticalAlignment = Alignment.CenterVertically) {
                    Txt(host, style = Bench.type.title, color = ink); Spacer(Modifier.weight(1f)); repeat(if (wide) 4 else 2) { Box(Modifier.padding(start = Gap.xl).size(54.dp, 8.dp).background(bar)) }
                }
                @Composable fun facts(m: Modifier) = Column(m, Arrangement.spacedBy(10.dp)) {
                    Txt("Bearing bracket", style = Bench.type.read, color = ink); Txt("by workshop_nine", color = quiet)
                    Txt("CC BY-NC 4.0", color = quiet)
                    Row(Modifier.background(ink).padding(horizontal = Gap.l, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) { Ico(Icons.Download, size = 20.dp, color = Color.White); Spacer(Modifier.width(Gap.s)); Txt("Download STL, 4.2 MB", style = Bench.type.strong, color = Color.White) }
                    repeat(if (wide) 7 else 3) { i -> Box(Modifier.fillMaxWidth(listOf(0.95f, 0.9f, 0.97f, 0.62f, 0.93f, 0.88f, 0.4f)[i]).height(8.dp).background(bar)) }
                }
                @Composable fun picture(m: Modifier) = ModelPicture("bracket", m)
                if (wide) Row(Modifier.fillMaxWidth().padding(Gap.xl), Arrangement.spacedBy(Gap.xl)) {
                    Column(Modifier.weight(1.5f), Arrangement.spacedBy(Gap.s)) { picture(Modifier.fillMaxWidth().aspectRatio(1.6f)); Row(horizontalArrangement = Arrangement.spacedBy(Gap.s)) { repeat(4) { Box(Modifier.size(84.dp, 60.dp).background(bar)) } } }
                    facts(Modifier.weight(1f))
                } else Column(Modifier.padding(Gap.l), Arrangement.spacedBy(Gap.l)) { picture(Modifier.fillMaxWidth().aspectRatio(1.35f)); facts(Modifier) }
            }
            Txt("Stand-in for the site's own page", Modifier.align(Alignment.BottomCenter).padding(Gap.m).background(Color.White).border(1.dp, bar).padding(horizontal = 10.dp, vertical = 5.dp), Bench.type.small, quiet)
        }
    }
}
