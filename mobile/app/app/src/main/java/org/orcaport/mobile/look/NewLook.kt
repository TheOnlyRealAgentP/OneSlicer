package org.orcaport.mobile.look

import android.app.UiModeManager
import android.content.Context
import android.os.Build
import android.provider.Settings
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.background
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import bench.screens.ColorsPanel
import bench.screens.EasySettings
import bench.screens.ProSearch
import bench.screens.MiddleSettings
import bench.model.Page
import bench.model.Step
import bench.parts.Btn
import bench.parts.BtnKind
import bench.parts.Txt
import bench.parts.floating
import bench.platform.DeviceColors
import bench.platform.FileHost
import bench.platform.FileKinds
import bench.platform.LocalPlatform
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
import bench.scene.Eye
import bench.scene.P3
import bench.scene.SceneSpec
import bench.screens.App
import bench.theme.Bench
import bench.theme.BenchTheme
import bench.theme.Gap
import bench.theme.Palette
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.AppState
import org.orcaport.mobile.engine.Native
import org.orcaport.mobile.engine.jobj
import org.orcaport.mobile.prepare.GLView
import org.orcaport.mobile.prepare.OrcaContextMenu

/** The new screens on the real engine. The 3D view lies under them and stays; dialogs of the present app open over them. */
@Composable
fun NewLook(app: AppState) {
    val st = remember(app) { app.look ?: LookState(app).also { app.look = it } }
    val platform = remember(st) { AndroidPlatform(app, st) }
    var menu by remember { mutableStateOf<JSONObject?>(null) }
    LookEffects(app, st)
    LaunchedEffect(app.preview) { st.previewArrived() }
    LaunchedEffect(app.slicing) { if (!app.slicing && st.sliced && st.step == Step.Preview) { Native.vpZoomTo("all"); app.redraw() } }
    // after the first setup
    StandardAfterSetup(app, st)
    // the engine left the preview by itself (a warning was refused, a file arrived): the path follows
    LaunchedEffect(app.tab) { if (app.tab == org.orcaport.mobile.MainTab.Prepare && st.step == Step.Preview && !st.sliced && !app.slicing) st.go(Step.Model); if (app.tab == org.orcaport.mobile.MainTab.Preview && st.step != Step.Preview) st.go(Step.Preview) }
    LaunchedEffect(app.project.optInt("current_plate"), st.preview) { Native.vpPreview(st.preview, app.project.optInt("current_plate")); app.redraw() }
    LaunchedEffect(app.gizmo) { app.call("gizmo.set", jobj("name" to (app.gizmo ?: ""))) { r -> if (r is JSONObject && r.has("objects")) app.project = r; app.redraw() } }
    val hasSel = (app.project.optJSONArray("selection")?.length() ?: 0) > 0
    LaunchedEffect(hasSel) { if (!hasSel && st.tool != null) st.tool(null) }
    BackHandler(st.question != null || st.page != Page.Path || st.tool != null || st.step != Step.Model) { st.goBack() }
    DisposableEffect(Unit) { onDispose { app.call("look.scene", jobj("on" to false)); Native.vpFree(0.0, 0.0, 0.0, 0.0) } }
    Box(Modifier.fillMaxSize()) {
        RealScene(app, st, onMenu = { menu = it })
        App(st.ui, st, platform)
        CompositionLocalProvider(LocalPlatform provides platform) { BenchTheme(st.look) {
            SystemBars(Bench.dark)   // for the pages too: the 3D view, which wants the same, is not there then
            app.progress?.let { p ->
                Row(Modifier.align(Alignment.Center).floating(Bench.colors.edge).widthIn(min = 220.dp, max = 420.dp).padding(start = Gap.l, end = Gap.s, top = Gap.s, bottom = Gap.s), verticalAlignment = Alignment.CenterVertically) {
                    Txt(if (app.progressPercent >= 0) "$p ${app.progressPercent} %" else p, Modifier.weight(1f, false).padding(vertical = Gap.s), Bench.type.strong)
                    app.progressCancel?.let { c -> Spacer(Modifier.width(Gap.m)); Btn("Cancel", { app.scope.launch { runCatching { app.engine.pure(c) } } }, kind = BtnKind.Quiet) }
                }
            }
        } }
        st.pro.Editors()
        st.colorSlot?.let { i -> org.orcaport.mobile.ui.ColorPickerDialog(org.orcaport.mobile.settings.parseColor(app.presets.optJSONArray("filaments")?.optJSONObject(i)?.optString("color").orEmpty()), opacity = true, onDismiss = { st.colorSlot = null }) { hex ->
            st.colorSlot = null; app.call("presets.filament_color", jobj("slot" to i, "color" to hex)) { if (it is JSONObject) app.presets = it }
        } }
        st.menuAt?.let { (x, y) -> with(androidx.compose.ui.platform.LocalDensity.current) { OrcaContextMenu(app, androidx.compose.ui.unit.DpOffset(x.toDp(), y.toDp())) { st.menuAt = null } } }
        menu?.let { m -> OrcaContextMenu(app, with(androidx.compose.ui.platform.LocalDensity.current) { androidx.compose.ui.unit.DpOffset(m.optDouble("x").toFloat().toDp(), m.optDouble("y").toFloat().toDp()) }) { menu = null } }
    }
}

/** After the setup the print starts with the standard quality of the printer, not with the first one of the alphabet. */
@Composable
private fun StandardAfterSetup(app: AppState, st: LookState) {
    var open by remember { mutableStateOf(false) }
    LaunchedEffect(app.wizard) { if (app.wizard != null) open = true else if (open) { open = false; st.wantStandard = true; st.refreshValues() } }
}

/** What the engine is asked again when something changed, for both arrangements. */
@Composable
private fun LookEffects(app: AppState, st: LookState) {
    // what the engine is asked again when something it depends on changed; a burst of changes asks once
    LaunchedEffect(app.presets) { delay(80); st.refreshValues() }
    LaunchedEffect(app.presets.optJSONObject("printer")?.optString("name")) { st.refreshLists() }
    LaunchedEffect(app.project, app.presets) { delay(150); st.refreshInfo(); st.refreshCheck() }
    LaunchedEffect(app.presets, st.needsAll, app.layout) { if (st.needsAll) st.pro.reload() }
    LaunchedEffect(app.project) { st.keepScope() }
    val results = app.sliceResults.toMap()
    LaunchedEffect(results) { st.noteResults() }
    LaunchedEffect(results, app.preview.optBoolean("loaded"), app.project.optInt("current_plate")) { st.loadCost() }
}

@Composable
fun isWide(): Boolean = androidx.compose.ui.platform.LocalConfiguration.current.let { it.screenWidthDp >= 840 && it.screenHeightDp >= 460 }

/**
 * Tablets, Chromebooks and desktops keep the arrangement of the present screens, which is OrcaSlicer's: this gives them
 * the scheme, the letters and the icons (ui/Skin.kt) and the 3D view its colors. The settings column shows more or less by the mode.
 */
@Composable
fun WideLook(app: AppState, content: @Composable () -> Unit) {
    val st = remember(app) { app.look ?: LookState(app).also { app.look = it } }
    val platform = remember(st) { AndroidPlatform(app, st) }
    if (app.ready) LookEffects(app, st)
    LaunchedEffect(app.ready) { st.wide = true; app.classic = false; app.single = null; if (app.ready) { Native.vpFree(0.0, 0.0, 0.0, 0.0); if (app.look != null && !app.lookPlaced) { app.lookPlaced = true; Native.vpView("bench"); Native.vpZoomTo("plate"); app.redraw() } } }
    // another plate is worked on: the view goes there
    val plate = app.project.optInt("current_plate"); val plates = app.project.optJSONArray("plates")?.length() ?: 1
    LaunchedEffect(plate, plates) { if (app.ready && plates > 1) { kotlinx.coroutines.delay(120); Native.vpZoomTo("plate"); app.redraw() } }
    val density = androidx.compose.ui.platform.LocalDensity.current
    val legend = app.tab == org.orcaport.mobile.MainTab.Preview && app.preview.optBoolean("loaded")
    LaunchedEffect(legend, app.glSize, app.ready) { if (app.ready) { val w = app.glSize.width; val take = with(density) { 640.dp.toPx() }; val least = with(density) { 280.dp.toPx() }
        // the part stands beside the legend, as long as what is left is wide enough to show it
        if (legend && w - take >= least) Native.vpFree(0.0, 0.0, (w - take).toDouble(), app.glSize.height.toDouble()) else Native.vpFree(0.0, 0.0, 0.0, 0.0); app.redraw() } }
    DisposableEffect(Unit) { onDispose { st.wide = false; Native.vpFree(0.0, 0.0, 0.0, 0.0); app.call("look.scene", jobj("on" to false)) } }
    StandardAfterSetup(app, st)
    // Back closes what is open before it leaves the app
    BackHandler(app.ready && (app.gizmo != null || app.tab != org.orcaport.mobile.MainTab.Prepare)) { if (app.gizmo != null) app.gizmo = null else app.tab = org.orcaport.mobile.MainTab.Prepare }
    run {
        val colors = Bench.colors; val form = bench.theme.LocalForm.current
        SideEffect { if (st.palette != colors) st.palette = colors; org.orcaport.mobile.ui.Skin.scheme = colors; org.orcaport.mobile.ui.Skin.form = form }
        LaunchedEffect(colors, app.ready) { if (app.ready) app.call("look.scene", sceneColors(colors)) { app.redraw() } }
        SystemBars(Bench.dark)
    }
    Box(Modifier.fillMaxSize()) {
        content()
        // pages of the new look that lie over everything, and its questions
        if (st.page != bench.model.Page.Path) { BackHandler { st.goBack() }; App(st.ui, st, platform) }
        else st.question?.let { q -> BackHandler { st.ask(null) }; CompositionLocalProvider(LocalPlatform provides platform) { BenchTheme(st.look) { bench.screens.AskLayer(q, st.ui, st) } } }
    }
}

/** The design tool has the window to itself, whatever arrangement the rest of the app has: its own 3D view under its page. */
@Composable
fun DesignLook(app: AppState) {
    val st = app.look ?: return
    val platform = remember(st) { AndroidPlatform(app, st) }
    BackHandler { st.goBack() }
    // the app may have started right here, with a file from another app: printer, material and quality are asked for as well
    if (app.ready) LookEffects(app, st)
    // the plate is shown again when this is left in any way
    DisposableEffect(Unit) { onDispose { if (!st.ownView) Native.vpFree(0.0, 0.0, 0.0, 0.0) } }
    Box(Modifier.fillMaxSize()) { RealScene(app, st, onMenu = { }); App(st.ui, st, platform) }
}

/** The scheme and the letters for everything the app shows while the new look is on. */
@Composable
fun LookTheme(app: AppState, content: @Composable () -> Unit) {
    if (!app.newLook) return content()
    val st = remember(app) { app.look ?: LookState(app).also { app.look = it } }
    val platform = remember(st) { AndroidPlatform(app, st) }
    CompositionLocalProvider(LocalPlatform provides platform) { BenchTheme(st.look, content) }
}

/** The search over all settings in the place of the pages. */
@Composable
fun LookSearch(app: AppState, st: LookState, onClose: () -> Unit, modifier: Modifier) {
    LaunchedEffect(app.presets) { st.pro.reload() }
    DisposableEffect(Unit) { st.searching = true; onDispose { st.searching = false; st.search("") } }
    BackHandler(onBack = onClose)
    st.onPlace = onClose
    Column(modifier) { ProSearch(st.ui, st) }
}

/** The line shown last, on a ruler. */
@Composable
fun LookMoves(app: AppState, from: Int, to: Int, now: Int, modifier: Modifier) {
    val n = (to - from).coerceAtLeast(1)
    fun set(v: Float) { Native.previewSet(jobj("view_range" to JSONArray().put(from).put(from + v.toInt())).toString()); app.redraw() }
    androidx.compose.foundation.layout.Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.background(Bench.colors.panel, bench.theme.Corner.control).padding(horizontal = Gap.s, vertical = 4.dp).widthIn(min = 64.dp)) { Txt("Line", style = Bench.type.small, color = Bench.colors.ink3); Txt(bench.screens.grouped(now - from), style = Bench.type.strong) }
        Spacer(Modifier.width(Gap.s))
        val step = generateSequence(1f) { it * 10 }.flatMap { listOf(it, it * 2, it * 5) }.first { n / it <= 7 }
        bench.parts.Scale((now - from).toFloat(), bench.parts.Marks(0f, kotlin.math.ceil(n / step) * step, step / 5, 5) { v -> bench.screens.grouped(v.toInt()) }, { set(it.coerceIn(0f, n.toFloat())) }, "Line of the layer", Modifier.weight(1f), say = "Line ${now - from} of $n", height = 40.dp, snap = false)
    }
}

/** The settings of Easy or Intermediate, with their drawings, for the column of the present screens. */
@Composable
fun LookSettings(app: AppState, st: LookState, modifier: Modifier) {
    val platform = remember(st) { AndroidPlatform(app, st) }
    CompositionLocalProvider(LocalPlatform provides platform) { BenchTheme(st.look) {
        Column(modifier.background(Bench.colors.panel)) { if (st.colors.open) ColorsPanel(st.ui, st) else if (st.mode == bench.model.Mode.Easy) EasySettings(st.ui, st, bare = true) else MiddleSettings(st.ui, st, bare = true) }
    } }
}

/** What is wrong with the job, with the ways out, over the 3D view. */
@Composable
fun LookNotices(app: AppState, st: LookState, modifier: Modifier) {
    val list = st.ui.notices; if (list.isEmpty()) return
    val platform = remember(st) { AndroidPlatform(app, st) }
    CompositionLocalProvider(LocalPlatform provides platform) { BenchTheme(st.look) {
        Column(modifier.widthIn(max = 420.dp), androidx.compose.foundation.layout.Arrangement.spacedBy(Gap.s)) { for (x in list) Box(Modifier.floating(Bench.colors.edge, raised = true)) { bench.screens.NoticeLine(x, st, Modifier) } }
    } }
}

/** The bar over a present screen that was opened from the new ones: the way back. */
@Composable
fun ClassicBar(app: AppState, content: @Composable () -> Unit) {
    val st = app.look ?: return content()
    BackHandler { app.leaveClassic() }
    // a model came from a site: on with it
    LaunchedEffect(app.tab) { if (app.single != null && app.tab != org.orcaport.mobile.MainTab.Models && app.tab != org.orcaport.mobile.MainTab.Device) app.leaveClassic() }
    val platform = remember(st) { AndroidPlatform(app, st) }
    Column(Modifier.fillMaxSize()) {
        CompositionLocalProvider(LocalPlatform provides platform) { BenchTheme(st.look) { SystemBars(Bench.dark); ClassicStrip(app.single) { app.leaveClassic() } } }
        Box(Modifier.weight(1f).consumeWindowInsets(WindowInsets.statusBars)) { content() }
    }
}

@Composable
private fun ClassicStrip(title: String?, onBack: () -> Unit) = Box(Modifier.background(Bench.colors.frame).padding(top = LocalPlatform.current.bars().calculateTopPadding())) { bench.screens.PageStrip(title ?: "More tools", onBack, note = if (title == null) "Everything the new screens do not have yet" else null) }

@Composable
private fun RealScene(app: AppState, st: LookState, onMenu: (JSONObject) -> Unit) {
    val state by rememberUpdatedState(st)
    fun select(o: Int?, add: Boolean = false) = app.projectCall("selection.set", jobj("items" to JSONArray().apply { if (o != null) put(jobj("obj" to o, "inst" to -1, "vol" to -1)) }, "add" to add))
    var gl by remember { mutableStateOf<GLView?>(null) }
    AndroidView(factory = { c ->
        GLView(c, object : GLView.Listener {
            override fun mouse() = app.mouse
            override fun onPick(hit: JSONObject, add: Boolean) {
                if (state.preview || hit.optBoolean("design")) return   // the design tool has taken the touch already
                if (state.colors.tap(hit.optDouble("x"), hit.optDouble("y"))) return
                hit.optJSONObject("flatten")?.let { f -> app.projectCall("object.lay_on_face", jobj("obj" to f.getInt("obj"), "inst" to f.getInt("inst"), "normal" to f.getJSONArray("normal"))); return }
                val p = hit.optInt("plate", -1)
                if (hit.optBoolean("hit")) select(hit.getInt("obj"), add || app.multiSelect)
                else { if (p >= 0 && p != app.project.optInt("current_plate")) app.projectCall("plate.select", jobj("plate" to p)); select(null) }
            }
            override fun onDoubleTap(hit: JSONObject) { Native.vpZoomTo(if (hit.optBoolean("hit")) "selection" else "plate"); app.redraw() }
            override fun onLongPress(hit: JSONObject, x: Float, y: Float) {
                if (state.preview || !hit.optBoolean("hit")) return
                select(hit.getInt("obj"))
                app.scope.launch { delay(150); onMenu(JSONObject(hit.toString()).put("x", x.toDouble()).put("y", y.toDouble())) }
            }
            override fun onMoved(result: String) {
                if (result.trim().startsWith("[")) app.projectCall("selection.translate", jobj("delta" to JSONArray(result)))
                else JSONObject(result).let { g -> if (g.has("wipe_tower")) app.projectCall("wipe_tower.move", jobj("plate" to g.getInt("wipe_tower"), "delta" to g.getJSONArray("delta"))) else if (g.has("matrix")) app.projectCall("selection.transform_world", jobj("matrix" to g.getJSONArray("matrix"), "name" to g.optString("name"))) }
            }
            override fun onFrame() { camera(state) }
        }).also { v -> gl = v; app.redraw = { v.requestRender() } }
    }, modifier = Modifier.fillMaxSize().colorsUnder(app).pointerInput(Unit) {
        // the wheel arrives in Compose, not in the view
        awaitPointerEventScope { while (true) { val e = awaitPointerEvent(); if (e.type == PointerEventType.Scroll) e.changes.forEach { gl?.onWheel(-it.scrollDelta.y, it.position.x, it.position.y) } } }
    })
}

/** where the engine's camera is now, for what the screens lay over the picture */
private fun camera(st: LookState) {
    val c = runCatching { Native.vpCamera() }.getOrNull() ?: return
    fun f(i: Int) = c[i].toFloat()
    val e = Eye(P3(f(0), f(1), f(2)), f(3), f(4), f(5), f(6), c[7] > 0.5)
    if (e != st.eye) st.eye = e
    val b = if (c[8] > 0.5) P3(f(9), f(10), f(11)) to P3(f(12), f(13), f(14)) else null
    if (b != st.box) st.box = b
}

internal fun platformOf(app: AppState, st: LookState): Platform = AndroidPlatform(app, st)

internal class AndroidPlatform(private val app: AppState, private val st: LookState) : Platform {
    override val scene = object : SceneHost {
        override val under = true
        override val handles = true
        override val numbers = false
        @Composable
        override fun View(spec: SceneSpec, colors: Palette, dark: Boolean, modifier: Modifier) {
            val form = bench.theme.LocalForm.current
            SideEffect { if (st.palette != colors) st.palette = colors; org.orcaport.mobile.ui.Skin.scheme = colors; org.orcaport.mobile.ui.Skin.form = form }
            LaunchedEffect(colors) { app.call("look.scene", sceneColors(colors)) { app.redraw() } }
            SystemBars(dark)
            // panels slide: the view follows them, and shows the whole plate once it knows its place
            var shown by remember { mutableStateOf(false) }
            val free by rememberUpdatedState(spec.free); SideEffect { st.free = spec.free }
            LaunchedEffect(Unit) { snapshotFlow { free }.collectLatest { f -> Native.vpFree(f.left.toDouble(), f.top.toDouble(), f.right.toDouble(), f.bottom.toDouble()); if (!shown && !app.lookPlaced) { shown = true; app.lookPlaced = true; Native.vpView("bench"); Native.vpZoomTo("plate"); Native.vpZoom(1.25, -1.0, -1.0) }; app.redraw() } }
        }
    }
    override val web = object : WebHost { @Composable override fun Page(url: String, onPlace: (WebPlace) -> Unit, onDownload: (WebDownload) -> Unit, control: WebControl, modifier: Modifier) { Box(modifier) } }
    override val files = object : FileHost { override suspend fun open(kinds: FileKinds, several: Boolean) = emptyList<PickedFile>(); override suspend fun save(name: String, write: suspend (String) -> Unit) = false }
    override val permissions = object : PermissionHost { override fun has(what: Permission) = false; override suspend fun ask(what: Permission) = false }
    override val schemes = RustSchemes
    override suspend fun printPicture(id: String) = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) { runCatching { android.graphics.BitmapFactory.decodeFile(app.shelf.picture(id).path)?.asImageBitmap() }.getOrNull() }
    override val still = Settings.Global.getFloat(app.appContext!!.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f

    @Composable
    override fun deviceColors(dark: Boolean): DeviceColors? {
        if (Build.VERSION.SDK_INT < 31) return null
        val c = LocalContext.current; LocalConfiguration.current   // read again when the wallpaper or the theme changed
        val strong = Build.VERSION.SDK_INT >= 34 && (c.getSystemService(Context.UI_MODE_SERVICE) as UiModeManager).contrast >= 0.5f
        return DeviceColors(Color(c.getColor(android.R.color.system_accent1_300)), Color(c.getColor(android.R.color.system_neutral1_500)), strong)
    }
    @Composable override fun bars(): PaddingValues = WindowInsets.systemBars.union(WindowInsets.displayCutout).asPaddingValues()
}

/** Who wants the bars of the system light or dark, the last one counts. The 3D view goes when a page comes, and the page under it stays. */
private val barsWanted = ArrayList<Pair<Any, Boolean>>()
/** The clock and the battery of the system stay readable on a light look. */
@Composable
private fun SystemBars(dark: Boolean) {
    val view = androidx.compose.ui.platform.LocalView.current
    val turned = LocalConfiguration.current   // Android sets its own colors again when the device is turned or the window changes
    DisposableEffect(dark, turned) {
        val bars = (view.context as? android.app.Activity)?.window?.let { androidx.core.view.WindowCompat.getInsetsController(it, view) }
        fun light(on: Boolean) { bars?.isAppearanceLightStatusBars = on; bars?.isAppearanceLightNavigationBars = on }
        fun last() = light(barsWanted.lastOrNull()?.second?.not() ?: false)
        val me = Any() to dark; barsWanted += me; last(); onDispose { barsWanted.removeAll { it.first === me.first }; last() }
    }
}

private fun hex(c: Color) = "#%06X".format(c.toArgb() and 0xFFFFFF)
private fun sceneColors(c: Palette) = jobj("on" to true,
    "colors" to jobj("ground" to hex(c.sceneGround), "sky" to hex(c.sceneSky), "plate" to hex(c.scenePlate), "grid" to hex(c.sceneGrid), "grid_bold" to hex(c.sceneGridBold), "rim" to hex(c.sceneRim), "select" to hex(c.sceneSelect), "blocked" to hex(c.sceneBlocked), "axis_x" to hex(c.axisX), "axis_y" to hex(c.axisY), "axis_z" to hex(c.axisZ), "model" to hex(c.sceneModel)),
    "paths" to JSONObject().apply { for (r in ROLES) put("${r.number}", hex(r.color(c))) })
