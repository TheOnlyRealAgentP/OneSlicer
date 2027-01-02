package bench.platform

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import bench.scene.SceneSpec
import bench.theme.Palette

/** lookkit/src/units.rs; the screens use it through bench.model.Units */
internal expect fun sizeText(value: Double, inches: Boolean, places: Int, how: Int): String
internal expect fun readSize(text: String, inches: Boolean): Double?
internal expect fun nextSize(mm: Double, step: Double, up: Boolean, inches: Boolean): Double

/** lookkit/src/drawings.rs: the drawing of a setting, one mark in a line; nothing without the library */
internal expect fun drawingMarks(what: String, value: Float, choice: Int, second: Float, text: String, w: Float, h: Float, big: Boolean, dot: Float): String

/** lookkit/src/infill.rs: which drawing a pattern has, by the engine's word for it */
internal expect fun patternOf(word: String): Int

/** lookkit/src/theme.rs, by the words of its bridge; nothing without the library */
internal expect fun lookkitLook(what: String, text: String): String

/** the hour of the clock on the wall, 0 to 23 */
internal expect fun hourNow(): Int

/** What only the system can do. The screens know these small interfaces and nothing of Android or of Linux. */
interface Platform {
    val scene: SceneHost
    val web: WebHost
    val files: FileHost
    val permissions: PermissionHost
    val schemes: SchemeMaker
    /** the system asks for less motion */
    val still: Boolean get() = false
    /** the system's own colors ("Match my device"); nothing where there are none */
    @Composable fun deviceColors(dark: Boolean): DeviceColors? = null
    /** the room the system takes at the edges: status bar, gesture bar, camera cutout */
    @Composable fun bars(): PaddingValues
    /** hand something over: a file to another app, a page to the browser */
    fun share(path: String, mime: String) {}
    fun openInBrowser(url: String) {}
    /** the small picture of the plate that is kept with a print */
    suspend fun printPicture(id: String): androidx.compose.ui.graphics.ImageBitmap? = null
}

@Immutable
data class DeviceColors(val main: Color, val gray: Color?, val strong: Boolean = false)

/** The 3D view: the engine's on Android and Linux, a drawn one in pictures. */
interface SceneHost {
    /** the view lies under all screens and stays there; the screens leave its place open and only tell it what to show */
    val under: Boolean get() = false
    /** it draws and moves its own handles for moving, turning and scaling */
    val handles: Boolean get() = false
    /** it writes the millimeters along the plate by itself */
    val numbers: Boolean get() = true
    @Composable fun View(spec: SceneSpec, colors: Palette, dark: Boolean, modifier: Modifier)
}

/** A web page inside the app, for the model sites and for plugins. */
interface WebHost {
    /** [onDownload]: the page offers a file; [onPlace]: the address changed */
    @Composable fun Page(url: String, onPlace: (WebPlace) -> Unit, onDownload: (WebDownload) -> Unit, control: WebControl, modifier: Modifier)
}

@Immutable data class WebPlace(val url: String, val title: String, val canGoBack: Boolean, val loading: Boolean)
@Immutable data class WebDownload(val url: String, val fromPage: String, val name: String?, val size: Long?)

/** back and reload, called by the bar around the page */
class WebControl { var back: () -> Unit = {}; var reload: () -> Unit = {} }

interface FileHost {
    /** the system's file picker; empty when nothing was picked. Paths can be read by the engine. */
    suspend fun open(kinds: FileKinds, several: Boolean): List<PickedFile>
    /** asks where to save, then lets [write] fill the file; false when canceled */
    suspend fun save(name: String, write: suspend (path: String) -> Unit): Boolean
}

enum class FileKinds { Models, Projects, Settings, Plugins, Pictures }
@Immutable data class PickedFile(val path: String, val name: String, val size: Long)

interface PermissionHost {
    fun has(what: Permission): Boolean
    /** asks once, with the reason shown before; false when the person says no */
    suspend fun ask(what: Permission): Boolean
}

enum class Permission { LocalNetwork, Notifications, Camera }

/** Colors made from one color. The rules live in Rust (lookkit). */
fun interface SchemeMaker {
    fun from(main: Int, gray: Int?, strong: Boolean, dark: Boolean): Palette?
}

val LocalPlatform = staticCompositionLocalOf<Platform> { error("no Platform given") }
