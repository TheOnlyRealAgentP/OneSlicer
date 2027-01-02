package desk

import android.content.Intent
import android.content.res.Configuration
import android.net.Uri
import android.view.KeyEvent
import androidx.activity.compose.BackKeys
import androidx.compose.foundation.draganddrop.dragAndDropTarget
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.*
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.LocalSystemTheme
import androidx.compose.ui.Modifier
import androidx.compose.ui.SystemTheme
import androidx.compose.ui.awt.ComposeWindow
import androidx.compose.ui.draganddrop.DragAndDropEvent
import androidx.compose.ui.draganddrop.DragAndDropTarget
import androidx.compose.ui.draganddrop.DragData
import androidx.compose.ui.draganddrop.dragData
import androidx.compose.ui.awt.awtEventOrNull
import androidx.compose.ui.platform.InterceptPlatformTextInput
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Window
import androidx.compose.ui.window.WindowPlacement
import androidx.compose.ui.window.WindowPosition
import androidx.compose.ui.window.application
import androidx.compose.ui.window.rememberWindowState
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import org.json.JSONArray
import org.orcaport.mobile.AppState
import org.orcaport.mobile.BuildConfig
import org.orcaport.mobile.ModelLinks
import org.orcaport.mobile.engine.Native
import org.orcaport.mobile.printers.SendService
import org.orcaport.mobile.ui.AppContent
import org.orcaport.mobile.ui.onKeyBeforeFocus
import org.orcaport.mobile.ui.onShortcutKey
import java.io.File
import java.nio.file.Files

@OptIn(ExperimentalComposeUiApi::class, androidx.compose.foundation.ExperimentalFoundationApi::class)
fun main(args: Array<String>) {
    if ("--version" in args) { println("${BuildConfig.APP_NAME} ${BuildConfig.VERSION_NAME}"); return }
    val given = args.filter { !it.startsWith("-") }.map { a -> if (Uri.parse(a).scheme.let { it == null || it.length < 2 }) File(a).absolutePath else a }
    // one running copy: the files and links go to it
    if (System.getProperty("app.alone") == null && !Kit.ask("first", "name" to BuildConfig.FOLDER, "args" to JSONArray(given)).optBoolean("first", true)) return
    System.setProperty("sun.awt.X11.XWMClass", BuildConfig.FOLDER)
    runCatching { java.awt.Toolkit.getDefaultToolkit().let { t -> t.javaClass.getDeclaredField("awtAppClassName").apply { isAccessible = true }.set(t, BuildConfig.FOLDER) } }   // the window belongs to our icon
    if (java.awt.GraphicsEnvironment.isHeadless()) { System.err.println("${BuildConfig.APP_NAME} needs a display: X11, or Wayland with XWayland."); kotlin.system.exitProcess(1) }
    // Without a graphics card behind OpenGL the window is drawn by the processor from the start: Skiko's own change to it, when
    // its OpenGL fails, can end the program (seen on a display without one)
    if (System.getProperty("skiko.renderApi") == null && System.getenv("SKIKO_RENDER_API") == null && Kit.there) {
        val gl = Kit.ask("gl").let { if (it.isNull("gl")) "" else it.getString("gl") }
        if (gl.isEmpty() || listOf("llvmpipe", "softpipe", "swrast").any { it in gl }) System.setProperty("skiko.renderApi", "SOFTWARE")
    }
    val desk = Desk()
    linkResources(desk)
    val app = AppState(desk)
    app.cards = LinuxCards()
    desk.say = { app.toast = it }
    app.updates.kind = if (System.getenv("APPIMAGE") == null && System.getProperty("app.home")?.startsWith("/opt/") == true) "deb" else "appimage"
    desk.restart = { ProcessHandle.current().info().command().ifPresent { c -> runCatching { ProcessBuilder(listOf(System.getenv("APPIMAGE") ?: System.getProperty("app.start") ?: c)).inheritIO().start() } } }
    app.starting = true
    val broken = runCatching { Native.pure("", "{}") }.exceptionOrNull()   // loads the engine; a system too old for it is told, not waited for
    if (broken is LinkageError) { System.err.println(broken); app.startupError = "The slicing engine could not be loaded: " + (broken.cause ?: broken).message } else app.start(desk)
    fun open(list: List<String>) = list.forEach { a -> app.openIntent(desk, Intent(Intent.ACTION_VIEW, if (Uri.parse(a).scheme == null) Uri.fromFile(File(a)) else Uri.parse(a))) }
    open(given)
    // the tests' hands (src/test/desk/Remote.kt), never part of the program itself
    if (System.getProperty("app.test") != null) Class.forName("desk.Remote").getMethod("start", AppState::class.java, Desk::class.java).invoke(null, app, desk)

    application(exitProcessOnExit = false) {
        val prefs = remember { desk.getSharedPreferences("window", 0) }
        val state = rememberWindowState(if (prefs.getBoolean("full", false)) WindowPlacement.Maximized else WindowPlacement.Floating, position = WindowPosition.PlatformDefault,
            size = DpSize(prefs.getInt("w", 1360).coerceIn(480, 8000).dp, prefs.getInt("h", 860).coerceIn(360, 8000).dp))
        var dark by remember { mutableStateOf(SystemTheme.Unknown) }
        LaunchedEffect(Unit) { withContext(Dispatchers.IO) {
            var op = "look"
            while (true) { val a = Kit.ask(op); if (a.has("none") || a.has("error")) break; dark = if (a.isNull("dark")) SystemTheme.Light else if (a.getBoolean("dark")) SystemTheme.Dark else SystemTheme.Light; op = "look_wait" }
        } }
        val typing = remember { intArrayOf(0) }
        val held = remember { mutableSetOf<Int>() }
        fun key(e: androidx.compose.ui.input.key.KeyEvent): KeyEvent? {
            val a = e.awtEventOrNull ?: return null
            return if (a.id == java.awt.event.KeyEvent.KEY_TYPED) null else KeyEvent.from(a, a.keyCode in held)
        }
        val title = app.project.optString("project").let { p -> (if (p.isEmpty()) "" else "$p - ") + BuildConfig.APP_NAME }
        var asked by remember { mutableStateOf(false) }

        /** closing: a file on its way and an unsaved project are asked about, then the program ends */
        fun close() {
            if (asked) return
            asked = true
            app.scope.launch {
                val stay = app.ready && (if (org.orcaport.mobile.printers.StationService.busy && !sure(window(), "A web page is using the print station. Close anyway?")) true else if (SendService.holding != null && !sure(window(), "A print is running over the USB cable. It ends when this program is closed. Close anyway?")) true else if (SendService.waiting != null && !sure(window(), "A print starts by itself later. It will not when this program is closed. Close anyway?")) true else if (SendService.sending != null && !sure(window(), "A file is still being sent to the printer. Close anyway?")) true
                    else runCatching { app.engine.obj("project.new").optBoolean("canceled") }.getOrDefault(false))
                // what was heated from here goes off with the program, because nobody would watch the time any more
                val hot = if (stay || !app.ready) null else runCatching { app.engine.pure("printers.leave") as? org.json.JSONObject }.getOrNull()?.optJSONArray("hot")
                val leave = hot == null || hot.length() == 0 || sure(window(), "A printer that was heated from here does not answer and may still be hot. Switch it off at the printer. Close anyway?")
                asked = false
                if (stay || !leave) return@launch
                prefs.edit().putBoolean("full", state.placement == WindowPlacement.Maximized).apply()
                if (state.placement == WindowPlacement.Floating) prefs.edit().putInt("w", state.size.width.value.toInt()).putInt("h", state.size.height.value.toInt()).apply()
                exitApplication(); end()
            }
        }
        Window(::close, state, title = title,
            onPreviewKeyEvent = { e ->
                val k = key(e)
                if (k == null || layerOpen()) false else {   // an open menu or dialog has the keys
                    e.awtEventOrNull?.keyCode?.let { c -> if (k.action == KeyEvent.ACTION_DOWN) held += c else held -= c }
                    if (app.ready) {
                        if (k.keyCode == KeyEvent.KEYCODE_SHIFT_LEFT || k.keyCode == KeyEvent.KEYCODE_SHIFT_RIGHT) Native.vpShift(k.action == KeyEvent.ACTION_DOWN)
                        if (k.keyCode == KeyEvent.KEYCODE_CTRL_LEFT || k.keyCode == KeyEvent.KEYCODE_CTRL_RIGHT) app.ctrlHeld = k.action == KeyEvent.ACTION_DOWN
                    }
                    // the setup and the settings editor lie over the window, but are no layers of their own: only Escape goes to them
                    if (app.wizard != null || app.editing != null) typing[0] == 0 && k.action == KeyEvent.ACTION_DOWN && k.keyCode == KeyEvent.KEYCODE_ESCAPE && BackKeys.back()
                    // while a field takes typing only the Ctrl and Alt keys come before it
                    else if (typing[0] == 0) app.onShortcutKey(k) || k.action == KeyEvent.ACTION_DOWN && k.keyCode == KeyEvent.KEYCODE_ESCAPE && BackKeys.back()
                    else app.onKeyBeforeFocus(k)
                }
            },
            onKeyEvent = { e -> val k = key(e); k != null && typing[0] > 0 && app.wizard == null && app.editing == null && !layerOpen() && app.onShortcutKey(k) }) {
            LaunchedEffect(Unit) {
                // each size as it was drawn for it; the desktop takes the one that fits
                window.iconImages = listOf(16, 24, 32, 48, 64, 128).map { javax.imageio.ImageIO.read(Desk::class.java.getResourceAsStream("/icon/$it.png")) }
                window.minimumSize = java.awt.Dimension(420, 420); FileDialogs.window = window.windowHandle
                Kit.aside("next copy") { while (true) {
                    val a = Kit.ask("next"); if (!a.has("args")) break
                    javax.swing.SwingUtilities.invokeLater { open(Kit.strings(a.getJSONArray("args"))); if (window.isMinimized) window.isMinimized = false; window.toFront(); window.requestFocus() }
                } }
            }
            LaunchedEffect(app.ready) { if (app.ready) app.printers.wake() }
            // an unsaved project is kept for the next start, should this one end badly (the engine writes it only when something changed)
            LaunchedEffect(Unit) { while (true) { kotlinx.coroutines.delay(120_000); if (app.ready && app.progress == null) runCatching { app.engine.call("project.backup_now") } } }
            val size = LocalWindowInfo.current.containerSize; val density = LocalDensity.current.density
            desk.resources.displayMetrics.density = density
            val config = remember(size, density) { Configuration().apply { screenWidthDp = (size.width / density).toInt(); screenHeightDp = (size.height / density).toInt(); densityDpi = (density * 160).toInt() } }
            val view = remember { android.view.View(desk) }
            val drop = remember { object : DragAndDropTarget {
                override fun onDrop(event: DragAndDropEvent): Boolean {
                    val files = (event.dragData() as? DragData.FilesList)?.readFiles().orEmpty(); files.forEach { app.pendingOpen += Uri.parse(java.net.URI(it).let { u -> Uri.fromFile(File(u)).toString() }) }
                    return files.isNotEmpty()
                }
            } }
            CompositionLocalProvider(LocalContext provides desk, LocalConfiguration provides config, LocalView provides view, LocalSystemTheme provides dark) {
                InterceptPlatformTextInput({ request, next -> typing[0]++; try { next.startInputMethod(request) } finally { typing[0]-- } }) {
                    Box(Modifier.fillMaxSize().dragAndDropTarget({ it.dragData() is DragData.FilesList }, drop)) { AppContent(app, desk) }
                }
            }
        }
    }
}

/** A menu or a dialog is open over the window: a layer with something to click in it. A hint beside a button is none. */
@OptIn(ExperimentalComposeUiApi::class, androidx.compose.runtime.tooling.ComposeToolingApi::class)
private fun layerOpen(): Boolean {
    fun clicks(n: androidx.compose.ui.semantics.SemanticsNode): Boolean =
        n.config.contains(androidx.compose.ui.semantics.SemanticsActions.OnClick) || n.config.contains(androidx.compose.ui.semantics.SemanticsProperties.IsDialog) || n.children.any(::clicks)
    return (window() as? ComposeWindow)?.semanticsOwners.orEmpty().drop(1).any { clicks(it.unmergedRootSemanticsNode) }
}

private fun window() = java.awt.Window.getWindows().firstOrNull { it is ComposeWindow && it.isShowing }
private fun sure(w: java.awt.Window?, text: String) =
    javax.swing.JOptionPane.showConfirmDialog(w, text, BuildConfig.APP_NAME, javax.swing.JOptionPane.YES_NO_OPTION) == javax.swing.JOptionPane.YES_OPTION

/** The engine's threads do not hold up the end; what it had to save is saved. */
private fun end() {
    Kit.aside("last word") { Thread.sleep(5000); Runtime.getRuntime().halt(0) }
    if (Picture.end()) Runtime.getRuntime().exit(0) else Runtime.getRuntime().halt(0)
}

/** the engine's resources are the installed ones: a link in the data folder leads there, renewed at every start (an AppImage has a new place each time) */
private fun linkResources(desk: Desk) {
    val from = (System.getProperty("app.resources")?.let(::File) ?: File(desk.home, "share/resources")).toPath().toAbsolutePath()
    val link = File(desk.filesDir, "resources").toPath()
    if (Files.isDirectory(link) && !Files.isSymbolicLink(link)) return   // unpacked by hand
    Files.deleteIfExists(link); Files.createSymbolicLink(link, from)
    File(desk.filesDir, "resources.stamp").writeText("0")
}
