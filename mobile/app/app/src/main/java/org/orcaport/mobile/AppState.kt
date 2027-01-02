package org.orcaport.mobile

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.engine.Engine
import org.orcaport.mobile.engine.jobj
import org.orcaport.mobile.settings.Layout
import org.orcaport.mobile.ui.runSpeedDial
import org.orcaport.mobile.ui.tr

enum class MainTab(val label: String) { Home("Home"), Prepare("Prepare"), Preview("Preview"), Device("Device"), Project("Project"), Models("Models"), Calibration("Calibration"), Plugin("Plugin") }

/** UI-side state shared by the screens; refreshed from engine events. */
/** GLCanvas3D::highlight_gizmo: the hints' gizmo ids and the app's gizmo names */
/** files that hold plain models; a 3MF can be a whole project */
private val MODELS = listOf(".stl", ".obj", ".amf", ".step", ".stp")
private val PRESETS = listOf(".orca_printer", ".orca_filament", ".orca_bundle", ".json")
/** everything that can be opened here; Android offers this app for every file it doesn't know the kind of */
private val KNOWN = MODELS + PRESETS + listOf(".3mf", ".zip", ".svg", ".dxf", ".drc", ".gcode", ".gco", ".g")

val TIP_GIZMOS = mapOf("Move" to "Move", "Rotate" to "Rotate", "Scale" to "Scale", "Flatten" to "Lay on face", "Cut" to "Cut",
    "FdmSupports" to "Support painting", "Seam" to "Seam painting", "MmuSegmentation" to "Color painting", "Text" to "Text shape",
    "MeshBoolean" to "Mesh boolean", "Measure" to "Measure", "Assembly" to "Assemble", "BrimEars" to "Brim ears", "FuzzySkin" to "Fuzzy skin painting",
    "TextureDisplacement" to "Texture displacement")

class AppState(ctx: Context) {
    val engine = Engine(ctx.applicationContext)
    val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    val printers = org.orcaport.mobile.printers.Printers(engine, scope, org.orcaport.mobile.printers.KeystoreVault(ctx.applicationContext), org.orcaport.mobile.printers.WifiSearchLock(ctx.applicationContext),
        org.orcaport.mobile.printers.SendService.Guard(ctx.applicationContext), org.orcaport.mobile.printers.UsbCables(ctx.applicationContext, engine))
    /** the slicer's web page prints through this device; off until somebody switches it on */
    val station = org.orcaport.mobile.printers.Station(engine, scope, printers, org.orcaport.mobile.printers.KeystoreVault(ctx.applicationContext, "station"), org.orcaport.mobile.printers.StationService.Guard(ctx.applicationContext))
        .also { org.orcaport.mobile.printers.StationService.station = it }
    init { org.orcaport.mobile.ui.OrcaAssets.resources = engine.resourcesDir }
    /** the filament at home and the prints made with it (lookkit) */
    val shelf by lazy { org.orcaport.mobile.look.Shelf(this) }
    /** AMS, CFS, MMU3 and the others: what the printer has, and what is in it */
    val units = org.orcaport.mobile.printers.FilamentUnits(this)
    val filling = org.orcaport.mobile.printers.PutIntoSlot(this)
    /** the part of the phone that reads the tags of spools; null on a device without one */
    var tags by mutableStateOf<org.orcaport.mobile.printers.TagReader?>(null)
    val scan = org.orcaport.mobile.printers.TagScan(this)
    /** the person's own Spoolman, and every print that starts from here written down */
    val spoolman by lazy { org.orcaport.mobile.printers.Spoolman(engine, scope) { shelf.later(it) } }
    private val diary by lazy { org.orcaport.mobile.printers.Diary(engine, scope, printers, object : org.orcaport.mobile.printers.PrintBook {
        override suspend fun ask(q: JSONObject) = shelf.later(q)
        override suspend fun sheet(name: String, facts: JSONObject) = shelf.sheetOf(facts, name)
        override suspend fun picture(print: String, file: String) = shelf.picture(print, file)
    }) }
    /** the plate with other settings, to be compared */
    val compare by lazy { org.orcaport.mobile.look.CompareState(this) }

    var starting = false
    var startup by mutableStateOf("Starting…")
    var startupError by mutableStateOf<String?>(null)
    var ready by mutableStateOf(false)
    var firstRun by mutableStateOf(false)
    var version by mutableStateOf("")

    var tab by mutableStateOf(MainTab.Prepare)
    // ---- the new screens (look/): off until the switch in Preferences is on
    private val lookPrefs = (ctx.applicationContext ?: ctx).getSharedPreferences("look", Context.MODE_PRIVATE)
    var newLook by mutableStateOf(lookPrefs.getBoolean("on", true)); private set
    fun useNewLook(on: Boolean) { lookPrefs.edit().putBoolean("on", on).apply(); newLook = on; classic = false; lookPlaced = false }
    /** a present screen is open, for a tool the new ones do not have yet */
    var classic by mutableStateOf(false)
    /** a single page of the present screens (models, printer) without their bars; its title */
    var single by mutableStateOf<String?>(null)
    var look: org.orcaport.mobile.look.LookState? = null
    var lookPlaced = false
    fun leaveClassic() { gizmo = null; if (assembleView) setAssembleView(false); tab = if (look?.step == bench.model.Step.Preview) MainTab.Preview else MainTab.Prepare; classic = false; single = null }
    /** "Print from the web page", from wherever one is; Back leads there again. */
    fun openStation() {
        val phone = newLook && look?.wide == false
        if (station.page && (classic || !phone)) return
        val (from, was, title) = Triple(tab, classic, single)
        station.back = { station.page = false; if (phone && !was) leaveClassic() else { tab = from; single = title } }
        station.page = true
        if (phone) { if (!was) single = bench.screens.STATION; classic = true }
        tab = MainTab.Device
    }
    private fun share(name: String, cmd: String, args: JSONObject) = scope.launch {
        val ctx = appContext ?: return@launch
        progress = tr("Exporting") + "…"
        try {
            val f = java.io.File(java.io.File(ctx.cacheDir, "export").apply { mkdirs() }, name)
            engine.call(cmd, args.put("path", f.absolutePath).put("name", name))
            val uri = androidx.core.content.FileProvider.getUriForFile(ctx, ctx.packageName + ".files", f)
            val i = android.content.Intent(android.content.Intent.ACTION_SEND).setType("application/octet-stream").putExtra(android.content.Intent.EXTRA_STREAM, uri).addFlags(android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION)
            ctx.startActivity(android.content.Intent.createChooser(i, name).addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK))
        } catch (e: Exception) { toast = e.message }
        progress = null
    }
    /** a small file of ours as it is, such as a maker somebody made */
    fun shareText(name: String, text: String) = scope.launch {
        val ctx = appContext ?: return@launch
        try {
            val f = java.io.File(java.io.File(ctx.cacheDir, "export").apply { mkdirs() }, name)
            f.writeText(text)
            val uri = androidx.core.content.FileProvider.getUriForFile(ctx, ctx.packageName + ".files", f)
            val i = android.content.Intent(android.content.Intent.ACTION_SEND).setType("application/octet-stream").putExtra(android.content.Intent.EXTRA_STREAM, uri).addFlags(android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION)
            ctx.startActivity(android.content.Intent.createChooser(i, name).addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK))
        } catch (e: Exception) { toast = e.message }
    }
    fun shareGcode() = scope.launch { val plate = project.optInt("current_plate"); val name = runCatching { engine.call("slice.gcode_name", jobj("plate" to plate)) as String }.getOrDefault("plate.gcode"); share(name, "slice.export_gcode", jobj("plate" to plate)) }
    fun shareProject() = share(project.optString("project").ifEmpty { "Untitled" }.removeSuffix(".3mf") + ".3mf", "project.save", JSONObject())
    /** the settings editor being shown: "print", "filament", "printer" or null */
    var editing by mutableStateOf<String?>(null)
    /** the setup wizard's start page, null when closed */
    var wizard by mutableStateOf<String?>(null)
    var presets by mutableStateOf(JSONObject())

    /** print_config_def as JSON (option key -> definition), loaded once */
    var schema: JSONObject = JSONObject(); private set
    var layout: Layout? = null; private set

    var toast by mutableStateOf<String?>(null)

    /** Plater state: objects, plates, selection, undo (Plater.cpp state()) */
    private var projectNow by mutableStateOf(JSONObject())
    var project: JSONObject
        get() = projectNow
        set(v) {
            projectNow = v
            // an opened print file stands for itself: no result of a plate and no document of the project before belongs to it
            if (v.optBoolean("only_gcode")) { sliceResults.clear(); projectUri = null }
        }
    /** mm or inches for the size of things (use_inches); the engine writes some of the texts itself and is asked for new ones */
    fun inches(on: Boolean) {
        if (bench.model.Units.inches == on) return
        unitIs(on)
        call("prefs.set", jobj("key" to "use_inches", "value" to if (on) "1" else "0")); redraw()
    }
    private fun unitIs(on: Boolean) { if (bench.model.Units.inches != on) { bench.model.Units.inches = on; look?.design?.changed() } }
    /** a new installation starts with the unit of the country; later only the switch changes it */
    private fun firstUnit() {
        val tag = listOf("LC_ALL", "LC_MEASUREMENT", "LANG").firstNotNullOfOrNull { n -> System.getenv(n)?.ifEmpty { null } } ?: java.util.Locale.getDefault(java.util.Locale.Category.FORMAT).toLanguageTag()
        inches(bench.platform.Lookkit.ask("units", jobj("tag" to tag).toString())?.let { JSONObject(it).optBoolean("inches") } == true)
    }
    /** loading progress text (null: idle) */
    var progress by mutableStateOf<String?>(null)
    /** the pure command a progress' Cancel calls (a job run by the engine, e.g. the texture bake), its percentage */
    var progressCancel by mutableStateOf<String?>(null)
    /** where the 3D view's GL surface sits in the window (px): gizmo overlays positioned over it (the projection frame) */
    var glOrigin by mutableStateOf(androidx.compose.ui.geometry.Offset.Zero)
    var glSize by mutableStateOf(androidx.compose.ui.unit.IntSize(1, 1))
    var progressPercent by mutableIntStateOf(-1)
    /** slicing: per plate state ("progress", "done", "error" ...) and the last event */
    var slicing by mutableStateOf(false)
    var sliceEvent by mutableStateOf<JSONObject?>(null)
    val sliceResults = androidx.compose.runtime.mutableStateMapOf<Int, JSONObject>()
    val sliceWarnings = androidx.compose.runtime.mutableStateListOf<String>()
    /** NotificationType::BBLMixedFilamentBroken: a mixed filament's components are invalid or of different types */
    var mixedBroken by mutableStateOf<String?>(null)
    /** the texture import's clustering progress (texture_import_progress), null when not computing */
    var textureProgress by mutableStateOf<JSONObject?>(null)
    /** G-code preview legend / slider state (Preview.cpp info()) */
    var preview by mutableStateOf(JSONObject())
    /** MainFrame slice / print buttons */
    var sliceAll by mutableStateOf(false)
    /** what the button beside Slice does; empty: Print as soon as a printer is known, else the file */
    var exportAction by mutableStateOf("")
    /** the sliced plate goes to a printer: its slots and the last tap are on the Device page */
    fun printPlate() { printers.open(); printers.prepare(); tab = MainTab.Device }
    val hasObjects get() = (project.optJSONArray("objects")?.length() ?: 0) > 0
    /** the new look also knows when a result is older than the settings or the parts: then it is not given out. A print file that was opened is there as it is */
    val canExport get() = project.optBoolean("only_gcode") || sliceResults[project.optInt("current_plate")]?.optString("state") == "done" && (!newLook || look?.sliced != false)
    /** the 3D view's overlay anchors (plate labels), refreshed after each frame */
    var overlay by mutableStateOf(JSONObject())

    /** the sidebar's Process section shows the object list ("Objects") instead of the global settings */
    var objectsMode by mutableStateOf(false)
    /** the per-object / per-part settings of the selection are shown (ObjectSettings, "Edit in Parameter Table") */
    var editingObject by mutableStateOf(false)
    /** the object list's "Layers" item ({"obj", "root": true}) or one height range ({"obj", "range": [min, max]}) */
    var layerItem by mutableStateOf<JSONObject?>(null)
    /** the parameter table dialog (Edit in Parameter Table) */
    var objectTable by mutableStateOf(false)
    /** the Preferences dialog */
    var preferences by mutableStateOf(false)
    /** the Export Preset Bundle dialog */
    var exportBundle by mutableStateOf(false)
    /** the printer combo's "Create printer" (CreatePrinterPresetDialog) */
    var createPrinter by mutableStateOf(false)
    /** the calibration dialog that is open ("pa", "temp", ...) */
    var calibration by mutableStateOf<String?>(null)
    /** the Assembly view (Plater assemble_view) and its selection mode (Object / Part) */
    var assembleView by mutableStateOf(false)
    var assemblePartMode by mutableStateOf(false)
    /** touch stand-in for Ctrl+click: taps on objects (3D view and object list) add to / remove from the selection */
    var multiSelect by mutableStateOf(false)
    fun setAssembleView(on: Boolean) = call("assemble.set", jobj("view" to on)) {
        gizmo = null; assembleView = on; redraw()
    }
    /** Help > Show Tip of the Day (DailyTipsWindow) */
    var dailyTips by mutableStateOf(false)
    /** the web dialogs open (webdialog.open: "preset_bundle", "export_preset_bundle"), the last one on top */
    val webDialogs = mutableStateListOf<String>()
    // the OrcaCloud account (cloud.state) and the home page, which the core sends scripts to (GUI_App::run_script)
    var cloud by mutableStateOf(org.json.JSONObject())
    var authorizing by mutableStateOf<org.json.JSONObject?>(null)
    var homeHandle: org.orcaport.mobile.ui.WebPageHandle? = null
    // the home page's OrcaCloud pane: open, and what the core asks it to load next (seed / load / signout)
    var cloudPane by mutableStateOf(false)
    /** GUI_App::open_orca_cloud(next): the page the OrcaCloud pane opens on */
    var cloudNext by mutableStateOf("")
    fun openOrcaCloud(next: String) { gizmo = null; cloudNext = next; tab = MainTab.Home; cloudPane = true }
    var cloudPaneEvent by mutableStateOf<org.json.JSONObject?>(null)
    /** Help > About */
    var about by mutableStateOf(false)
    /** is there a newer OneSlicer? */
    val updates by lazy { Updates(this) }

    /** the settings mode changed outside the settings pages (Speed Dial's "Mode: ..."): the pages reload */
    var modeVersion by mutableIntStateOf(0)
    /** Sidebar::jump_to_option: the option a Speed Dial setting action jumps to ({key, type, category}) */
    var jumpOption by mutableStateOf<JSONObject?>(null)

    /** Help > Benchmark 3D Scene: the running benchmark's status / its report ("benchmark" events) */
    var benchmark by mutableStateOf<JSONObject?>(null)
    fun startBenchmark() = call("benchmark.start") { redraw() }

    /** Help > Troubleshoot Center */
    var troubleshoot by mutableStateOf(false)
    /** "Clean or Thrifty": the panel is open, and what the choices cost (prepare/ColorChangeDialog.kt). */
    var colorAsk by mutableStateOf(false)
    /** the panel was opened to choose where the old color goes: that comes first */
    var colorPlace by mutableStateOf(false)
    /** the guided examples, and what their steps watch: finished slices and print files that left the program */
    val examples = org.orcaport.mobile.examples.Examples(this)
    var slices by mutableIntStateOf(0)
    var saves by mutableIntStateOf(0)
    /** The print doctor is open, and what it changed (ui/DoctorDialog.kt). */
    var doctor by mutableStateOf(false)
    val doctorSteps = androidx.compose.runtime.mutableStateListOf<org.orcaport.mobile.ui.DoctorStep>()
    /** "Save to card or stick": what the system offers and what the panel says (card/CardSave.kt). */
    var cards: org.orcaport.mobile.card.Cards? = null
    var cardAsk by mutableStateOf<org.orcaport.mobile.card.CardState?>(null)
    var purge by mutableStateOf<JSONObject?>(null)
    /** The arrange panel is open: for this plate, or -1 for all. */
    var arrangeAsk by mutableStateOf<Int?>(null)
    /** "Arrange" was tapped: Easy mode arranges at once, the others ask for gap, turning and plates first. */
    fun platesInUse() = project.optJSONArray("objects")?.let { o ->
        (0 until o.length()).flatMap { i -> o.getJSONObject(i).optJSONArray("instances")?.let { l -> (0 until l.length()).map { l.getJSONObject(it).optInt("plate", -1) } }.orEmpty() }
    }.orEmpty().filter { it >= 0 }.toSet().size
    fun arrange(plate: Int = -1) {
        // parts on several plates: arranging all of them moves what is on the others, so which ones is asked in every mode
        if (newLook && look?.mode == bench.model.Mode.Easy && (plate >= 0 || platesInUse() < 2)) projectCall("arrange", if (plate < 0) JSONObject() else jobj("plate" to plate))
        else arrangeAsk = plate
    }

    /** Help > Show Configuration Folder (desktop_open_datadir_folder): the data folder in the system's file manager,
     *  served by DataFolderProvider */
    fun showConfigFolder() {
        val ctx = appContext ?: return
        val auth = ctx.packageName + ".data"
        val tries = listOf(
            android.content.Intent(android.content.Intent.ACTION_VIEW)
                .setDataAndType(android.provider.DocumentsContract.buildRootUri(auth, "orca"), android.provider.DocumentsContract.Root.MIME_TYPE_ITEM),
            android.content.Intent(android.content.Intent.ACTION_VIEW)
                .setDataAndType(android.provider.DocumentsContract.buildDocumentUri(auth, "root"), android.provider.DocumentsContract.Document.MIME_TYPE_DIR))
        for (i in tries) {
            // not this app (it opens content:// documents itself)
            val target = ctx.packageManager.queryIntentActivities(i, 0).firstOrNull { it.activityInfo.packageName != ctx.packageName } ?: continue
            i.setClassName(target.activityInfo.packageName, target.activityInfo.name)
                .addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK or android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION)
            if (runCatching { ctx.startActivity(i) }.isSuccess) return
        }
        toast = engine.dataDir.absolutePath
    }

    /** the Troubleshoot Center cleaned the system profiles: the app starts again (GUI_App restarts the executable) */
    private fun restartApp() {
        val ctx = appContext ?: return
        org.orcaport.mobile.plugins.restartApp(ctx, "self")   // from outside: an exit in here can wait for a plugin for ever
    }

    /** the engine asks for the project to be saved (Plater::save_project inside another command): the document is
     *  picked here and handed to the engine as an open file descriptor, which it writes the 3MF into */
    fun answerSaveProject(ask: org.orcaport.mobile.engine.Ask) {
        val ctx = appContext ?: return ask.reply(JSONObject())
        fun reply(uri: android.net.Uri?) {
            saveCanceled = null
            val pfd = uri?.let { runCatching { ctx.contentResolver.openFileDescriptor(it, "wt") }.getOrNull() }
            if (pfd == null) return ask.reply(JSONObject())
            projectUri = uri
            ask.reply(JSONObject().put("fd", pfd.detachFd()).put("name", displayName(ctx, uri)))
        }
        val target = projectUri
        if (target != null) reply(target)
        else {
            saveCanceled = { reply(null) }
            saveDocument(project.optString("project").ifEmpty { "Untitled" }.removeSuffix(".3mf") + ".3mf") { reply(it) }
        }
    }

    /** Help > Open Network Test: the result label of each test job and the log ("network_test" events) */
    var networkTest by mutableStateOf(false)
    /** keyboard shortcuts: KBShortcutsDialog open on a context's page; what each key matches per context; the menus' key labels */
    var shortcutsDialog by mutableStateOf<String?>(null)
    /** the pages for plugins and the maker, and who runs right now (plugins/PluginLayer.kt) */
    val plugins = org.orcaport.mobile.plugins.AppPlugins(this)
    /** the plugin system's UI (PluginsUi.cpp): HTML windows, docked panels, progress dialogs and notifications by id;
     *  the scripts the engine runs in a window, a panel or a web dialog go out through [pageScripts] */
    val pluginWindows = mutableStateMapOf<Int, JSONObject>()
    val pluginDocks = mutableStateMapOf<Int, JSONObject>()
    val pluginProgress = mutableStateMapOf<Int, JSONObject>()
    val pluginNotifications = mutableStateListOf<JSONObject>()
    /** PluginPages: the plugins' pages as main tabs (plugins.pages), how many show before the overflow menu, the one shown */
    var pluginPages by mutableStateOf(JSONArray())
    var pluginPagesVisible by mutableIntStateOf(3)
    var pluginPage by mutableStateOf<String?>(null)
    fun loadPluginPages() = call("plugins.pages") { r ->
        if (r !is JSONObject) return@call
        pluginPages = r.optJSONArray("pages") ?: JSONArray()
        pluginPagesVisible = r.optInt("visible", 3)
        // a page that went away: back to Prepare
        if (tab == MainTab.Plugin && (0 until pluginPages.length()).none { pluginPages.getJSONObject(it).optString("id") == pluginPage }) tab = MainTab.Prepare
    }
    val pageScripts = kotlinx.coroutines.flow.MutableSharedFlow<JSONObject>(extraBufferCapacity = 256)
    /** a call the engine queues and does not answer, sent outside its command queue (a modal plugin window runs its own loop) */
    fun post(cmd: String, args: JSONObject) = scope.launch(Dispatchers.IO) { runCatching { org.orcaport.mobile.engine.Native.call(cmd, args.toString()) } }
    /** PublishSettingsDialog's state (publish.open / publish.action) while it is open */
    var publishDialog by mutableStateOf<JSONObject?>(null)
    var shortcutTable = JSONObject()
    var shortcutLabels by mutableStateOf(JSONObject())
    fun loadShortcuts() {
        call("shortcuts.table") { if (it is JSONObject) shortcutTable = it }
        call("shortcuts.labels") { if (it is JSONObject) shortcutLabels = it }
    }
    fun keyOf(shortcut: String): String = shortcutLabels.optString(shortcut)
    /** the Plater sidebar is folded away (the "<>" button, Shift+Tab) */
    var sidebarCollapsed by mutableStateOf<Boolean?>(null)
    /** a key for the preview's sliders (layer / moves steps, one layer mode, go to layer), handled by the layer slider */
    var sliderKey by mutableStateOf<JSONObject?>(null)
    /** bumped by the Search key (Sidebar::can_search) and the device page reload key (F5) */
    var settingsSearch by mutableIntStateOf(0)
    var deviceReload by mutableIntStateOf(0)
    val networkTestResults = androidx.compose.runtime.mutableStateMapOf<Int, String>()
    var networkTestLog by mutableStateOf("")
    /** the view toggles (view.options: canvas menu / View menu) */
    var viewOptions by mutableStateOf(JSONObject())
    fun setViewOption(key: String, on: Boolean) = call("view.set", jobj("key" to key, "on" to on)) { if (it is JSONObject) { viewOptions = it; redraw() } }
    /** Device tab: the print host's web UI, the print actions and the upload queue (device.state) */
    var device by mutableStateOf(JSONObject())
    /** the printer connection dialog (PhysicalPrinterDialog) and its network lookup */
    var printerHost by mutableStateOf<JSONObject?>(null)
    var printHostBrowse by mutableStateOf<JSONObject?>(null)
    /** PrintHostSendDialog's data (printhost.send_prepare) */
    var sendDialog by mutableStateOf<JSONObject?>(null)
    /** PrintHostQueueDialog's jobs; notifications closed by the user */
    var uploadJobs by mutableStateOf(org.json.JSONArray())
    val dismissedUploads = mutableStateListOf<Int>()
    /** a dialog asked for by a menu action (rename, number of copies, clone, confirmation, tip) */
    var menuDialog by mutableStateOf<org.json.JSONObject?>(null)
    /** the start is over, the question about unsaved work included: files from other apps may come in */
    var settled by mutableStateOf(false)

    /** the active gizmo (GLGizmosManager), by its toolbar name */
    var gizmo by mutableStateOf<String?>(null)
    /** GizmoObjectManipulation's m_coordinates_type ("world" / "object") and m_uniform_scale: members of the canvas on the
     *  desktop, so they outlive the gizmo window (issue #11). Move and Scale share the coordinate system, as upstream. */
    var gizmoCoords by mutableStateOf("world")
    var uniformScale by mutableStateOf(true)
    /** the scale gizmo's "Single sided scaling" (Ctrl + drag on the desktop): the panel's check box or a held hardware Ctrl */
    var singleSidedScale by mutableStateOf(false)
    var ctrlHeld = false
        set(v) { field = v; updateSingleSided() }
    fun updateSingleSided() = org.orcaport.mobile.engine.Native.vpSingleSided(singleSidedScale || ctrlHeld)

    /** Preferences > Control's mouse rows as GLCanvas3D::on_mouse / on_mouse_wheel read them (issue #9): what dragging
     *  each button does (0 None, 1 Pan, 2 Rotate), the wheel's direction and whether it zooms toward the pointer */
    class MousePrefs(val left: Int = 2, val middle: Int = 1, val right: Int = 1, val reverseWheel: Boolean = false, val zoomToMouse: Boolean = false)
    @Volatile var mouse = MousePrefs()
    fun loadMousePrefs() = scope.launch {
        runCatching {
            suspend fun get(key: String) = (engine.call("app.get", jobj("key" to key)) as? String).orEmpty().trim('"', ' ')
            suspend fun action(key: String, def: Int) = get(key).toIntOrNull()?.takeIf { it in 0..2 } ?: def
            suspend fun flag(key: String) = get(key).let { it == "true" || it == "1" }
            mouse = MousePrefs(action("left_mouse_drag_action", 2), action("middle_mouse_drag_action", 1), action("right_mouse_drag_action", 1),
                flag("reverse_mouse_wheel_zoom"), flag("zoom_to_mouse"))
        }
    }
    /** bumped when a gizmo changed something only the engine knows (the cut plane): the panel reloads */
    var gizmoRevision by mutableIntStateOf(0)
    /** extra arguments of the next gizmo.set (the volume type of "Add part > Text"), and a counter that reopens the same gizmo */
    var gizmoArgs: org.json.JSONObject? = null
    var gizmoRequest by mutableIntStateOf(0)
    /** the cut gizmo is in connector editing: taps on the 3D view add / select connectors */
    var cutEditing by mutableStateOf(false)
    /** opens the system file picker for import (set by the main screen) */
    var openImporter: () -> Unit = {}

    /** opens the system "create document" picker (MainScreen) and hands back the chosen document */
    var saveDocument: (name: String, then: (android.net.Uri) -> Unit) -> Unit = { _, _ -> }
    /** called when that picker is closed without a document */
    var saveCanceled: (() -> Unit)? = null
    /** opens the system document picker for one file of these MIME types (MainScreen) */
    var openDocument: (mimes: Array<String>, then: (android.net.Uri) -> Unit) -> Unit = { _, _ -> }

    /** the documents behind the cached copies the engine loaded (Reload from disk copies them again) */
    val sourceUris = mutableMapOf<String, android.net.Uri>()
    /** MainFrame::open_recent_project: the document is copied again when the app still may read it (it may have changed) */
    fun openRecent(path: String) = scope.launch {
        val ctx = appContext ?: return@launch
        progress = "Loading…"
        try {
            val prefs = ctx.getSharedPreferences("recent_documents", Context.MODE_PRIVATE)
            val uri = prefs.getString(path, null)?.let { android.net.Uri.parse(it) }
            if (uri != null) kotlinx.coroutines.withContext(Dispatchers.IO) {
                runCatching { ctx.contentResolver.openInputStream(uri)?.use { i -> java.io.File(path).outputStream().use { o -> i.copyTo(o) } } }
            }
            project = engine.obj("project.load", jobj("paths" to JSONArray().put(path), "names" to JSONArray().put(java.io.File(path).name), "new_project" to true))
            if (project.optBoolean("canceled")) { progress = null; return@launch }
            projectUri = uri
            if (uri != null) sourceUris[path] = uri
            presets = engine.obj("presets.state")
            tab = MainTab.Prepare
        } catch (e: Exception) { toast = e.message }
        progress = null
        redraw()
    }

    /** MainFrame::load_config_file: presets from .json / .zip / .orca_printer / .orca_bundle / .orca_filament files */
    fun importConfigs(ctx: Context): Unit = openDocuments { uris -> presetFiles.open(ctx, uris) }
    val presetFiles = org.orcaport.mobile.settings.PresetFiles(this)

    /** the settings of a print file as presets of one's own */
    var settingsFile by mutableStateOf<org.orcaport.mobile.printers.SettingsFile?>(null)
    fun openSettingsFile(ctx: Context): Unit = openDocuments { uris ->
        val uri = uris.firstOrNull() ?: return@openDocuments
        val s = org.orcaport.mobile.printers.SettingsFile(this, displayName(ctx, uri)); settingsFile = s
        scope.launch { try { s.read(copyToCache(ctx, uri)) } catch (e: Exception) { settingsFile = null; toast = e.message } }
    }

    /** opens the system picker for several documents (MainScreen) */
    var openDocuments: (then: (List<android.net.Uri>) -> Unit) -> Unit = { }

    /** ObjectList::load_subobject: parts / modifiers of the selected object from model files */
    fun loadPart(ctx: Context, type: String): Unit = openDocuments { uris ->
        scope.launch {
            try {
                val paths = JSONArray(); val names = JSONArray()
                for (u in uris) { val pth = copyToCache(ctx, u); sourceUris[pth] = u; paths.put(pth); names.put(displayName(ctx, u)) }
                project = engine.obj("object.load_part", jobj("paths" to paths, "names" to names, "type" to type)); redraw()
            } catch (e: Exception) { toast = e.message }
        }
    }

    /** opens the system folder picker (MainScreen) */
    var openFolder: (then: (android.net.Uri) -> Unit) -> Unit = { }

    /** Plater::reload_from_disk: fresh copies of the remembered documents, then the engine reloads; a missing source
     *  is asked for with the document picker (the desktop's "Please select a file" loop) */
    fun reloadFromDisk(ctx: Context, all: Boolean = false, located: JSONObject = JSONObject()): kotlinx.coroutines.Job = scope.launch {
        try {
            kotlinx.coroutines.withContext(Dispatchers.IO) {
                for ((path, u) in sourceUris) runCatching { ctx.contentResolver.openInputStream(u)?.use { i -> java.io.File(path).outputStream().use { o -> i.copyTo(o) } } }
            }
            val r = engine.obj(if (all) "object.reload_all" else "object.reload", jobj("located" to located))
            if (r.has("objects")) { project = r; redraw() }
            r.optString("notice").takeIf { it.isNotEmpty() }?.let { toast = it }
            val missing = r.optJSONArray("missing")?.optJSONObject(0) ?: return@launch
            toast = r.optString("title") + " " + missing.optString("name")
            openDocument(arrayOf("*/*")) { u ->
                scope.launch {
                    val path = copyToCache(ctx, u)
                    sourceUris[path] = u
                    reloadFromDisk(ctx, all, JSONObject(located.toString()).put(missing.optString("source"), path))
                }
            }
        } catch (e: Exception) { toast = e.message }
    }

    /** Plater::replace_with_stl */
    fun replaceVolume(ctx: Context): Unit = openDocument(arrayOf("*/*")) { u ->
        scope.launch {
            try {
                val path = copyToCache(ctx, u)
                sourceUris[path] = u
                project = engine.obj("object.replace", jobj("path" to path)); redraw()
            } catch (e: Exception) { toast = e.message }
        }
    }

    /** Plater::replace_all_with_stl: the files of the picked folder copied into the cache, then replaced by name */
    fun replaceAll(ctx: Context): Unit = openFolder { tree ->
        scope.launch {
            try {
                val dir = java.io.File(ctx.cacheDir, "replace").apply { deleteRecursively(); mkdirs() }
                var dirName = ""
                kotlinx.coroutines.withContext(Dispatchers.IO) {
                    val docId = android.provider.DocumentsContract.getTreeDocumentId(tree)
                    dirName = docId.substringAfterLast(':')
                    val children = android.provider.DocumentsContract.buildChildDocumentsUriUsingTree(tree, docId)
                    ctx.contentResolver.query(children, arrayOf(android.provider.DocumentsContract.Document.COLUMN_DOCUMENT_ID,
                        android.provider.DocumentsContract.Document.COLUMN_DISPLAY_NAME, android.provider.DocumentsContract.Document.COLUMN_MIME_TYPE), null, null, null)?.use { c ->
                        while (c.moveToNext()) {
                            if (c.getString(2) == android.provider.DocumentsContract.Document.MIME_TYPE_DIR) continue
                            val doc = android.provider.DocumentsContract.buildDocumentUriUsingTree(tree, c.getString(0))
                            ctx.contentResolver.openInputStream(doc)?.use { i -> java.io.File(dir, c.getString(1).replace('/', '_')).outputStream().use { o -> i.copyTo(o) } }
                        }
                    }
                }
                val r = engine.obj("object.replace_all", jobj("dir" to dir.absolutePath, "dir_name" to dirName))
                project = r; redraw()
                menuDialog = JSONObject().put("ui", "message").put("title", r.optString("caption")).put("text", r.optString("message"))
            } catch (e: Exception) { toast = e.message }
        }
    }

    /** a content:// document copied into the cache, for the engine to read */
    suspend fun copyToCache(ctx: Context, u: android.net.Uri): String = kotlinx.coroutines.withContext(Dispatchers.IO) {
        val dir = java.io.File(ctx.cacheDir, "import").apply { mkdirs() }
        val f = java.io.File(dir, displayName(ctx, u))
        ctx.contentResolver.openInputStream(u)?.use { i -> f.outputStream().use { o -> i.copyTo(o) } }
        f.absolutePath
    }

    /** GLGizmoSVG::create_volume for a picked .svg (the part menus pass the volume type; a drop / import makes a part) */
    fun openSvg(ctx: Context, u: android.net.Uri, type: String = "part") = scope.launch {
        val path = copyToCache(ctx, u)
        gizmoArgs = jobj("path" to path, "type" to type)
        gizmoRequest++
        gizmo = "SVG"
    }
    /** the 3MF document this project was opened from or last saved to (Save Project writes back to it) */
    var projectUri: android.net.Uri? = null
    val appContext: Context? = ctx.applicationContext

    /** run an engine export into a temporary file, then copy it to the document */
    private fun exportInto(uri: android.net.Uri, cmd: String, args: JSONObject, name: String, done: String, then: () -> Unit = {}) = scope.launch {
        val ctx = appContext ?: return@launch
        progress = tr("Exporting") + "…"
        try {
            val tmp = java.io.File(java.io.File(ctx.cacheDir, "export").apply { mkdirs() }, name)
            engine.call(cmd, JSONObject(args.toString()).put("path", tmp.absolutePath).put("name", name))
            kotlinx.coroutines.withContext(Dispatchers.IO) {
                ctx.contentResolver.openOutputStream(uri, "wt")?.use { o -> tmp.inputStream().use { it.copyTo(o) } } ?: error("cannot write $name")
            }
            if (done.isNotEmpty()) { toast = tr("Exported successfully") + "\n" + name; saves++ }
            then()
        } catch (e: Exception) { toast = e.message }
        progress = null
    }

    /** a text of our own into a file the person picks */
    fun saveText(name: String, text: String) = saveDocument(name) { uri ->
        scope.launch {
            try {
                kotlinx.coroutines.withContext(Dispatchers.IO) { appContext!!.contentResolver.openOutputStream(uri, "wt")?.use { it.write(text.toByteArray()) } ?: error("cannot write $name") }
                toast = tr("Exported successfully") + "\n" + name; saves++
            } catch (e: Exception) { toast = e.message }
        }
    }
    fun export(cmd: String, args: JSONObject, name: String, done: String) {
        scope.launch { if (cmd != "project.export_sliced" || mayLeave(if (args.optBoolean("all")) -1 else args.optInt("plate", -1))) saveDocument(name) { uri -> exportInto(uri, cmd, args, name, done) } }
    }

    /** an export that writes several files (one per object, an OBJ with its MTL): into a folder the user picks; the
     *  engine writes them into the cache ("dir", or "path" for a named main file) and they are copied over */
    fun exportToFolder(cmd: String, args: JSONObject, done: String, mainName: String? = null): Unit = openFolder { tree ->
        scope.launch {
            val ctx = appContext ?: return@launch
            progress = tr("Exporting") + "…"
            try {
                val dir = java.io.File(ctx.cacheDir, "export_multi").apply { deleteRecursively(); mkdirs() }
                val a = JSONObject(args.toString())
                if (mainName != null) a.put("path", java.io.File(dir, mainName).absolutePath) else a.put("dir", dir.absolutePath)
                engine.call(cmd, a)
                kotlinx.coroutines.withContext(Dispatchers.IO) {
                    val parent = android.provider.DocumentsContract.buildDocumentUriUsingTree(tree, android.provider.DocumentsContract.getTreeDocumentId(tree))
                    for (f in dir.listFiles() ?: emptyArray()) {
                        val mime = when (f.extension.lowercase()) { "stl" -> "model/stl"; "obj" -> "model/obj"; else -> "application/octet-stream" }
                        val doc = android.provider.DocumentsContract.createDocument(ctx.contentResolver, parent, mime, f.name) ?: continue
                        ctx.contentResolver.openOutputStream(doc, "wt")?.use { o -> f.inputStream().use { it.copyTo(o) } }
                    }
                }
                toast = tr("Exported successfully") + "\n" + android.provider.DocumentsContract.getTreeDocumentId(tree).substringAfter(':')
            } catch (e: Exception) { toast = e.message }
            progress = null
        }
    }

    /** Plater::export_gcode: the current plate's G-code, named like the desktop names it */
    fun exportGcode() { val plate = project.optInt("current_plate"); shelf.guard(plate, "Save anyway", "Change the spool and save") { exportGcode(plate) } }
    /** What would spoil the print is asked about before a place for the file is chosen; the ways out don't ask again. */
    private suspend fun mayLeave(plate: Int) = runCatching { engine.call("print_file.may_leave", jobj("plate" to plate)) }.getOrDefault(true) != false
    private fun exportGcode(plate: Int) = scope.launch {
        if (!mayLeave(plate)) return@launch
        val name = runCatching { engine.call("slice.gcode_name", jobj("plate" to plate)) as String }.getOrDefault("plate.gcode")
        saveDocument(name) { uri -> exportInto(uri, "slice.export_gcode", jobj("plate" to plate), name, "G-code exported") { shelf.saved(plate, "file", name) } }
    }

    /** Can this project be opened again another day? Not one that only passed through; for a document of the system the right to it is kept. */
    fun lasting(uri: android.net.Uri): Boolean { val ctx = appContext ?: return false
        if (uri.scheme != "content") return uri.path?.startsWith(ctx.cacheDir.path) != true
        return runCatching { ctx.contentResolver.takePersistableUriPermission(uri, android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION); true }.getOrDefault(false)
    }

    /** Plater::save_project: to the opened 3MF, or Save Project as */
    fun saveProject(saveAs: Boolean = false) {
        if (project.optBoolean("only_gcode")) { toast = org.orcaport.mobile.ui.tr("An opened print file is no project, so there is nothing to save."); return }
        val name = project.optString("project").ifEmpty { "Untitled" }.removeSuffix(".3mf") + ".3mf"
        val target = projectUri
        if (!saveAs && target != null) exportInto(target, "project.save", JSONObject(), name, "")
        else saveDocument(name) { uri -> exportInto(uri, "project.save", JSONObject(), appContext?.let { displayName(it, uri) } ?: name, "") { projectUri = uri } }   // it is called what the user called it
    }

    /** asks the 3D view for a new frame */
    var redraw: () -> Unit = {}

    fun start(ctx: Context) = scope.launch {
        try {
            val r = engine.start { startup = it }
            org.orcaport.mobile.ui.Tr.ready = true   // the catalog of the language is loaded
            version = r.optString("version")
            firstRun = r.optBoolean("first_run")
            if (firstRun) wizard = "welcome"
            r.optString("error").takeIf { it.isNotEmpty() }?.let { toast = it }

            shelf.warm(); printers.beforePrint = { plate, of, go -> shelf.guard(plate, of = of, go = go) }
            printers.saveFile = { name, bytes -> saveDocument(name) { uri -> scope.launch { toast = runCatching { withContext(Dispatchers.IO) { appContext!!.contentResolver.openOutputStream(uri, "wt")!!.use { it.write(bytes) } }; tr("Saved") }.getOrElse { tr("The file could not be written.") } } } }
            printers.pictureOf = shelf::look; printers.sheetOf = shelf::sheet; printers.spoolOf = { facts, i -> shelf.hangs(facts, i + 1) }
            spoolman.onPlace = { station.reportsChanged() }; station.reports = { spoolman.on }
            schema = engine.obj("config.schema")
            val lists = engine.obj("layout.lists")
            layout = Layout.load(ctx, lists)
            presets = engine.obj("presets.state")
            project = engine.obj("project.state")
            unitIs(project.optBoolean("inches"))
            if (firstRun) firstUnit()
            viewOptions = engine.obj("view.options")
            ready = true
            station.begin()
            loadShortcuts()
            loadMousePrefs()
            loadPluginPages()
            engine.host.forgetEvents()
            launch { engine.host.events.collect { onEvent(it.kind, it.data) } }
            diary.begin(); spoolman.begin()
            // what was weighed, typed or printed goes to Spoolman a moment later
            launch { androidx.compose.runtime.snapshotFlow { shelf.version }.collect { spoolman.changed() } }
            // what the engine queued while starting (the plugin system's start, GUI_App::CallAfter) runs now
            engine.call("maker.last_end", org.orcaport.mobile.plugins.lastEnd(ctx))
            call("core.call_after")
            // EVT_RESTORE_PROJECT: an unsaved project of an earlier session (Android may have ended it in the background)
            if (!firstRun) runCatching { engine.obj("project.restore_check") }.getOrNull()?.takeIf { it.optBoolean("available") }?.let {
                menuDialog = JSONObject().put("ui", "restore").put("title", it.optString("title")).put("text", it.optString("message"))
            }
            settled = true
            // GUI_App::on_init_inner: filament presets a profile update moved away from their printers (not after the wizard)
            if (!firstRun) call("presets.migrate_legacy", jobj("by_user" to false))
            if (!firstRun) updates.check(byHand = false)
            call("cloud.state") { if (it is JSONObject) cloud = it }
        } catch (e: Exception) {
            startupError = e.message ?: e.toString()
        } finally { settled = true }
    }

    private suspend fun onEvent(kind: String, data: JSONObject) {
        if (printers.onEvent(kind, data) || station.onEvent(kind, data) || diary.onEvent(kind, data) || spoolman.onEvent(kind, data)) return
        plugins.heard(kind, data)
        when (kind) {
            "presets" -> { presets = data; redraw() }
            "toast" -> toast = data.optString("text")
            "cad" -> look?.design?.changed()
            "redraw" -> redraw()
            "gizmo_changed" -> gizmoRevision++   // a click in the 3D view changed the open gizmo's state   // a result computed off the engine thread is ready to draw (the texture displacement preview)
            "project" -> {
                project = data; unitIs(data.optBoolean("inches", bench.model.Units.inches)); redraw()
                if ((data.optJSONArray("objects")?.length() ?: 0) == 0) sliceWarnings.clear()   // they were about parts that are gone
            }
            "progress" -> {
                progress = data.optString("text").takeIf { it.isNotEmpty() && data.optInt("percent") < 100 }
                progressCancel = data.optString("cancel").takeIf { it.isNotEmpty() && progress != null }
                progressPercent = if (data.has("cancel")) data.optInt("percent", -1) else -1
            }
            "slice" -> {
                sliceEvent = data
                val plate = data.optInt("plate")
                when (data.optString("state")) {
                    "done", "error", "empty", "canceled" -> { sliceResults[plate] = data; if (data.optString("state") == "done") { slices++; printers.resliced(plate) } }
                    "warning" -> data.optString("text").takeIf { it.isNotEmpty() && it !in sliceWarnings }?.let { sliceWarnings += it }
                }
                if (data.has("warnings")) { val w = data.getJSONArray("warnings"); for (i in 0 until w.length()) w.optString(i).takeIf { it !in sliceWarnings }?.let { sliceWarnings += it } }
            }
            "compare" -> compare.onEvent(data)
            "sections" -> look?.colors?.onEvent(data)
            "slice_finished" -> { slicing = false; sliced?.complete(data); redraw() }
            "calib_prepare" -> tab = MainTab.Prepare
            "restart_app" -> restartApp()
            "call_after" -> call("core.call_after")
            "shortcuts" -> loadShortcuts()
            "plugin_window", "plugin_dock" -> {
                val map = if (kind == "plugin_window") pluginWindows else pluginDocks
                val id = data.optInt("id")
                when {
                    data.has("script") && !data.has("html") -> pageScripts.emit(JSONObject().put("target", kind).put("id", id).put("script", data.getString("script")))
                    data.has("open") && !data.optBoolean("open") -> map.remove(id)
                    data.optBoolean("open") -> map[id] = data
                    data.has("shown") -> map[id]?.let { map[id] = JSONObject(it.toString()).put("hidden", !data.optBoolean("shown")) }
                }
            }
            "plugin_progress" -> { val id = data.optInt("id"); if (data.optBoolean("open")) pluginProgress[id] = data else pluginProgress.remove(id) }
            "plugin_notification" -> pluginNotifications.add(data)
            "texture_import_progress" -> textureProgress = if (data.optBoolean("done")) null else data
            "mixed_filament_broken" -> mixedBroken = if (data.optBoolean("show")) data.optString("text") else null
            "plugin_pages" -> loadPluginPages()
            "plugin_page_select" -> { pluginPage = data.optString("id"); tab = MainTab.Plugin }
            "plugin_page" -> pageScripts.emit(JSONObject(data.toString()).put("target", "plugin_page"))
            "webdialog_run" -> pageScripts.emit(JSONObject(data.toString()).put("target", "webdialog"))
            "home_script" -> homeHandle?.run(data.optString("script"))
            // ZUserLogin: the app opens the login page, the loopback server closes it after a browser sign-in
            // a web dialog the engine opens (GUI_App::open_terminal_dialog); an open one stays
            "open_web_dialog" -> data.optString("name").takeIf { it.isNotEmpty() && it !in webDialogs }?.let { webDialogs.add(it) }
            "cloud_login" -> if (data.optBoolean("closed")) webDialogs.remove("login") else if ("login" !in webDialogs) webDialogs.add("login")
            "cloud" -> cloud = data
            "cloud_pane" -> cloudPaneEvent = data
            "cloud_conflict" -> menuDialog = JSONObject(data.toString()).put("ui", "cloud_conflict")
            "speed_dial_run" -> runSpeedDial(data.optString("key"), data.optString("param"))
            "jump_to_option" -> {
                jumpOption = data
                when (data.optString("type")) { "print" -> tab = MainTab.Prepare; else -> editing = data.optString("type") }
            }
            "mode_changed" -> modeVersion++
            "benchmark" -> when {
                data.optBoolean("closed") -> benchmark = null
                // SceneBenchmarkDialog::start_slicing: reslice, the Preview tab
                data.optBoolean("slice") -> { tab = MainTab.Preview; slice() }
                else -> { val b = JSONObject((benchmark ?: JSONObject()).toString()); for (k in data.keys()) b.put(k, data.get(k)); benchmark = b }
            }
            "info_dialog" -> menuDialog = JSONObject().put("ui", "message").put("title", data.optString("title")).put("text", data.optString("text"))
            "network_test" -> {
                if (data.optInt("job", -1) >= 0) networkTestResults[data.optInt("job")] = data.optString("text")
                networkTestLog += data.optString("log")
            }
            "physical_printer" -> if (printerHost != null) printerHost = data
            // OAuthDialog / TokenAuthDialog: "Authorizing..." with Cancel while the sign-in runs
            "authorizing" -> authorizing = if (data.optBoolean("open")) data else null
            "printhost_test" -> menuDialog = JSONObject().put("ui", "message").put("title", data.optString("title")).put("text", data.optString("message"))
            "printhost_browse" -> printHostBrowse?.let { b -> printHostBrowse = JSONObject(b.toString()).put("printers", data.optJSONArray("printers")).put("done", true) }
            "printhost_send" -> if (data.has("error")) menuDialog = JSONObject().put("ui", "message").put("title", "Error").put("text", data.optString("error")) else sendDialog = data
            "upload_queue" -> {
                uploadJobs = data.optJSONArray("jobs") ?: org.json.JSONArray()
                // PrintHostQueueDialog::on_error shows the error
                uploadJobs.optJSONObject(data.optInt("id"))?.takeIf { it.optString("state") == "error" }?.let {
                    menuDialog = JSONObject().put("ui", "message").put("title", "Error").put("text", it.optString("error"))
                }
            }
            "assemble" -> assemblePartMode = data.optBoolean("part_mode")
            "select_tab" -> when (data.optString("tab")) { "monitor" -> tab = MainTab.Device; "prepare" -> tab = MainTab.Prepare; "preview" -> tab = MainTab.Preview }
            // a hint's hypertext (HintDatabase callbacks): the page, the option, the dialog or the tool it names
            "tip_action" -> when {
                data.has("url") -> runCatching {
                    appContext?.startActivity(android.content.Intent(android.content.Intent.ACTION_VIEW, android.net.Uri.parse(data.optString("url")))
                        .addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK))
                }
                data.has("preferences") -> preferences = true
                data.has("settings") -> editing = when (data.optInt("type")) { 1 -> "filament"; 2, 3, 4 -> "printer"; else -> "print" }
                data.has("gizmo") -> { tab = MainTab.Prepare; gizmo = TIP_GIZMOS[data.optString("gizmo")] ?: gizmo }
                data.has("menubar") -> toast = data.optString("menubar").trimStart('&') + " > " + data.optString("item")
                else -> {}
            }
            "printer_url" -> call("device.state") { if (it is JSONObject) device = it }
            "open_url" -> runCatching {
                appContext?.startActivity(android.content.Intent(android.content.Intent.ACTION_VIEW, android.net.Uri.parse(data.optString("url")))
                    .addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK))
            }
            "slice_started" -> { sliceWarnings.clear(); sliceResults.remove(data.optInt("plate")); slicing = true }   // an automatic re-slice
            "preview" -> { preview = data; redraw() }
        }
    }

    /** files handed over by other apps (VIEW / SEND), imported once the engine is ready */
    val pendingOpen = mutableStateListOf<android.net.Uri>()   // MainScreen opens them once the engine is ready

    fun openIntent(ctx: Context, intent: android.content.Intent) {
        val uris = mutableListOf<android.net.Uri>()
        intent.data?.let { d ->
            // an "open in slicer" button of a model site, in the tablet's own browser
            if (d.scheme?.lowercase() in ModelLinks.SCHEMES) { pendingLink = d.toString(); return }
            uris += d
        }
        if (intent.action == android.content.Intent.ACTION_SEND)
            (intent.getParcelableExtra<android.net.Uri>(android.content.Intent.EXTRA_STREAM))?.let { uris += it }
        if (intent.action == android.content.Intent.ACTION_SEND_MULTIPLE)
            intent.getParcelableArrayListExtra<android.net.Uri>(android.content.Intent.EXTRA_STREAM)?.let { uris += it }
        if (uris.isEmpty()) return
        // for the tests: a file from the app's own folder, as if it had been downloaded in the Models tab
        if (BuildConfig.DEBUG && intent.getBooleanExtra("downloaded", false)) { val f = java.io.File(uris[0].path!!); scope.launch { arrive(ctx, f.copyTo(java.io.File(java.io.File(ctx.cacheDir, "models").apply { mkdirs() }, f.name), true), false) }; return }
        pendingOpen += uris
    }

    /** an "open in slicer" link from another app, taken once the engine is ready */
    var pendingLink by mutableStateOf<String?>(null)
    /** counts up when the Models page has to start over */
    var modelsPage by mutableIntStateOf(0)
    private var downloading = false

    /** What becomes of a model that comes in: "plate", "print", "edit", or "" to ask. */
    var afterDownload by mutableStateOf("")
        private set
    init { printers.onPresets = { presets = it; redraw() }; printers.orderHint = { units.plan?.optString("why")?.takeIf { units.order == "file" } }; printers.lookAtSlots = { id -> printers.current = id; units.lookAt(id) }; printers.filling = filling
        printers.hands.mode = { when (look?.mode) { bench.model.Mode.Easy -> "easy"; bench.model.Mode.Pro -> "pro"; else -> "intermediate" } } }
    private fun modelPrefs() = appContext?.getSharedPreferences("models", Context.MODE_PRIVATE)
    fun loadAfterDownload() { afterDownload = modelPrefs()?.getString("after_download", "").orEmpty() }
    fun afterDownload(what: String) { afterDownload = what; modelPrefs()?.edit()?.putString("after_download", what)?.apply() }
    /** A model that waits for the owner's choice. [temp]: the downloaded file, gone afterwards; none for a file of another app. */
    class Arrived(val name: String, val uri: android.net.Uri, val temp: java.io.File?) { val several get() = name.endsWith(".zip", true) }
    var arrived by mutableStateOf<Arrived?>(null)
        private set
    /** the design tool is there, and one file is one model */
    fun canEdit(a: Arrived) = newLook && look != null && !a.several
    var quick by mutableStateOf<org.orcaport.mobile.printers.QuickPrint?>(null)

    /** A link tapped on a page of a model site, or one from another app ([page] null). True: the web view has nothing to do. */
    fun takeLink(link: String, page: String?, agent: String? = null, go: (String) -> Unit = {}): Boolean {
        val t = ModelLinks.take(link)
        when (t.optString("do")) {
            "stay" -> return false
            "go" -> go(t.optString("url"))
            "file" -> downloadModel(android.net.Uri.parse(t.optString("url")), page, agent)
            "tell" -> toast = tr(t.optString("text"))
        }
        return true
    }

    /** The web view is at another page. True: it is one that only leads to another app, go back. */
    fun visited(url: String): Boolean {
        val t = ModelLinks.take(url)
        t.optString("text").takeIf { it.isNotEmpty() }?.let { toast = tr(it) }
        return t.optString("do") == "tell"
    }

    /** a model from one of the sites, downloaded with the sign-in of the Models tab. [print]: the button said "print" */
    fun downloadModel(from: android.net.Uri, page: String? = null, agent: String? = null, suggested: String? = null, print: Boolean = false) {
        val ctx = appContext ?: return
        if (downloading) { toast = "A model is already being downloaded"; return }
        downloading = true; progress = "Downloading…"; lastPage = page.orEmpty()
        scope.launch {
            try { arrive(ctx, kotlinx.coroutines.withContext(Dispatchers.IO) { ModelDownload.fetch(java.io.File(ctx.cacheDir, "models"), from, page, agent, suggested) }, print) }
            catch (e: Exception) { toast = if (e is java.net.UnknownHostException || e is java.net.ConnectException) "No connection to the site" else e.message ?: "The download failed" }
            finally { downloading = false; progress = null }
        }
    }

    /** a file that a page of a model site put together itself (see ModelPageScript) */
    fun openFromPage(file: java.io.File, page: String?, print: Boolean) { val ctx = appContext ?: return; lastPage = page.orEmpty(); scope.launch { arrive(ctx, file, print) } }

    private suspend fun arrive(ctx: Context, file: java.io.File, print: Boolean) = arrive(ctx, Arrived(file.name, android.net.Uri.fromFile(file), file), print)
    /** The one question about a model that comes in, unless it was answered for good. */
    private suspend fun arrive(ctx: Context, a: Arrived, print: Boolean) {
        loadAfterDownload()
        val model = (MODELS + listOf(".3mf", ".zip")).any { a.name.endsWith(it, true) }
        when {
            !model || !print && afterDownload == "plate" -> bring(ctx, a)
            print || afterDownload == "print" -> quickPrint(ctx, a)
            afterDownload == "edit" && canEdit(a) -> bring(ctx, a, edit = true)
            else -> { arrived?.temp?.delete(); arrived = a }
        }
    }

    fun arrivedAs(what: String?, always: Boolean) {
        val a = arrived ?: return; val ctx = appContext ?: return
        arrived = null
        if (what == null) { a.temp?.delete(); return }
        if (always) afterDownload(what)
        scope.launch { if (what == "print") quickPrint(ctx, a) else bring(ctx, a, edit = what == "edit") }
    }

    /** onto the plate, and into the design tool with [edit]; the copy of a download is temporary: Save asks for a place instead of writing into it */
    private suspend fun bring(ctx: Context, a: Arrived, edit: Boolean = false) {
        tab = MainTab.Prepare
        if (look?.ownView == true) look?.go(bench.model.Step.Model)   // the open design waits, "Edit" goes on with it
        val before = project.optJSONArray("objects")?.length() ?: 0
        try { importUris(ctx, listOf(a.uri)).join() } finally { a.temp?.delete() }
        if (a.temp != null && projectUri?.path == a.temp.path) projectUri = null
        if (!edit) return
        val now = project.optJSONArray("objects")?.length() ?: 0
        if (now == before + 1) look?.design?.edit(now - 1, lastPage)
        else if (now > before) toast = tr("This file has several parts. Pick one, then tap \"Edit the shape\".")
    }
    /** Files another app sent. One plain model gets the same question as a download; a project or several files are opened as they are. */
    fun openArrived(ctx: Context, all: List<android.net.Uri>) = scope.launch {
        lastPage = ""
        fun known(n: String) = KNOWN.any { n.endsWith(it, true) }
        // a file that comes without its name, or with a wrong one, is known by what is in it
        val seen = all.map { u -> if (known(displayName(ctx, u))) u else kotlinx.coroutines.withContext(Dispatchers.IO) { runCatching {
            val f = java.io.File(copyToCache(ctx, u)); val kind = ModelLinks.typeOf(f, presets = true)
            if (kind == null) { f.delete(); null } else android.net.Uri.fromFile(java.io.File(java.io.File(ctx.cacheDir, "arrived").apply { mkdirs() }, f.name + kind).also { f.copyTo(it, true); f.delete() })   // (not in "import": what is opened is copied to there)
        }.getOrNull() } }
        val uris = seen.filterNotNull()
        if (uris.size < all.size) {
            val left = all.filterIndexed { i, _ -> seen[i] == null }
            // the other app's permission ends when this one was left in between: then there is not even a name
            val (may, not) = left.partition { u -> runCatching { ctx.contentResolver.openInputStream(u)!!.close() }.isSuccess }
            menuDialog = JSONObject().put("ui", "message").put("title", "Not opened").put("text", listOfNotNull(
                may.takeIf { it.isNotEmpty() }?.joinToString(", ") { displayName(ctx, it) }?.let { "$it: this kind of file can't be opened here. STL, 3MF, STEP, OBJ, AMF, SVG, DXF, ZIP, G-code and files with presets can." },
                if (not.isEmpty()) null else "The other app doesn't let the file be read any more. Open it from there again.").joinToString("\n\n"))
            if (uris.isEmpty()) return@launch
        }
        val name = uris.singleOrNull()?.let { displayName(ctx, it) }.orEmpty()
        if (MODELS.any { name.endsWith(it, true) }) return@launch arrive(ctx, Arrived(name, uris[0], null), print = false)
        tab = MainTab.Prepare
        if (look?.ownView == true) look?.go(bench.model.Step.Model)
        importUris(ctx, uris)
    }
    /** the page the last model came from; it stays with the design made from it */
    var lastPage = ""
    val siteOfLast get() = bench.screens.siteOf(lastPage)

    /** a file from the picker, straight into the open design */
    fun openInDesign(uri: android.net.Uri, sheet: org.orcaport.mobile.look.DesignHost.Ticket) = scope.launch {
        val ctx = appContext ?: return@launch
        val design = look?.design ?: return@launch
        // it belongs to what was open when it was chosen, however long it takes to copy and read it
        val name = displayName(ctx, uri).substringBeforeLast('.')
        val f = design.reading(name, sheet) { copyToCache(ctx, uri) }
        design.openFile(f, name, sheet)
    }

    private suspend fun quickPrint(ctx: Context, a: Arrived) {
        if (look?.ownView == true) look?.go(bench.model.Step.Model)
        // it stays where the engine can read it again ("Reload from disk")
        val kept = copyToCache(ctx, a.uri); a.temp?.delete()
        quick?.close()
        quick = org.orcaport.mobile.printers.QuickPrint(engine, scope, quickHost, printers, a.name, kept).also { it.start() }
    }

    fun showQuick(where: MainTab) { quick = null; val l = look; if (where == MainTab.Device && l != null) l.classic("device") else tab = where; redraw() }

    private var sliced: kotlinx.coroutines.CompletableDeferred<JSONObject?>? = null
    private val quickHost = object : org.orcaport.mobile.printers.QuickHost {
        override fun opened(project: JSONObject, presets: JSONObject) { this@AppState.project = project; this@AppState.presets = presets; projectUri = null; redraw() }
        override suspend fun slice(plate: Int): JSONObject? {
            if (slicing) { engine.call("slice.cancel"); androidx.compose.runtime.snapshotFlow { slicing }.first { !it } }
            val end = kotlinx.coroutines.CompletableDeferred<JSONObject?>()
            sliceWarnings.clear(); sliceResults.remove(plate); sliced = end; slicing = true
            try {
                if (engine.call("slice.start", jobj("plate" to plate)) != true) { slicing = false; return null }   // stopped at a warning before slicing
                return end.await()?.let { sliceResults[plate] }?.takeIf { it.optString("state") != "canceled" }
            } catch (e: Exception) { slicing = false; throw e } finally { sliced = null }
        }
        override fun warnings() = sliceWarnings.toList()
        override fun stopSlicing() { call("slice.cancel") }
        override suspend fun supports() { presets = engine.obj("quick.supports") }
    }

    fun call(cmd: String, args: JSONObject = JSONObject(), then: (Any?) -> Unit = {}) = scope.launch {
        try {
            var r: Any? = null; val l = look
            when {
                l == null -> r = engine.call(cmd, args)
                // the strengths and extras belong to the preset they were worked out from
                cmd == "presets.select" -> l.withProfile { r = engine.call(cmd, args) }
                cmd == "presets.discard" && args.optString("type") == "print" -> { l.forgetProfile(); r = engine.call(cmd, args) }
                else -> r = engine.call(cmd, args)
            }
            then(r)
        } catch (e: Exception) { toast = e.message }
    }

    /** copy content:// documents to the cache (the engine reads files) and import them */
    /** Plater::new_project: kept when the user cancels saving the open one */
    fun newProject() = call("project.new") {
        if (it !is JSONObject || it.optBoolean("canceled")) return@call
        project = it; projectUri = null; tab = MainTab.Prepare; redraw()
    }

    /** MainFrame's Open Project (Plater::load_project): one project file, opened as a new project */
    fun openProject() { val ctx = appContext ?: return; openDocument(arrayOf("*/*")) { importUris(ctx, listOf(it), newProject = true) } }

    fun importUris(ctx: Context, uris: List<android.net.Uri>, newProject: Boolean = false) = scope.launch {
        // a ZIP: its model files are offered (Plater::preview_zip_archive / FileArchiveDialog)
        if (uris.size == 1 && displayName(ctx, uris[0]).endsWith(".zip", true)) {
            val path = copyToCache(ctx, uris[0])
            try {
                val l = engine.obj("zip.list", jobj("path" to path))
                // no model in it: several presets in one file, as the export writes them
                if ((l.optJSONArray("entries")?.length() ?: 0) == 0) presetFiles.open(ctx, uris) else menuDialog = l.put("ui", "zip").put("path", path)
            } catch (e: Exception) { toast = e.message }
            return@launch
        }
        // a .dxf is a flat drawing: the plate can't do anything with it, the design tool can. So can it with an .svg while it is open
        val l = look; val flat = uris.singleOrNull()?.let { displayName(ctx, it) }.orEmpty()
        if (newLook && l != null && (flat.endsWith(".dxf", true) || flat.endsWith(".svg", true) && l.page == bench.model.Page.Design)) {
            l.showDesign(); l.design.act("new", ""); openInDesign(uris[0], l.design.ticket())
            return@launch
        }
        // presets out of the file manager, or dropped onto the window
        if (uris.isNotEmpty() && uris.all { u -> displayName(ctx, u).let { n -> PRESETS.any { n.endsWith(it, true) } } }) { presetFiles.open(ctx, uris); return@launch }
        // one .svg is embossed (Plater::emboss_svg), not loaded as a model
        if (uris.size == 1 && displayName(ctx, uris[0]).endsWith(".svg", true)) { openSvg(ctx, uris[0]); return@launch }
        progress = "Loading…"
        try {
            val paths = org.json.JSONArray(); val names = org.json.JSONArray()
            kotlinx.coroutines.withContext(Dispatchers.IO) {
                val dir = java.io.File(ctx.cacheDir, "import").apply { mkdirs() }
                for (u in uris) {
                    val name = displayName(ctx, u)
                    val f = java.io.File(dir, name)
                    ctx.contentResolver.openInputStream(u)?.use { i -> f.outputStream().use { o -> i.copyTo(o) } }
                    paths.put(f.absolutePath); names.put(name)
                    sourceUris[f.absolutePath] = u
                }
            }
            project = engine.obj("project.load", jobj("paths" to paths, "names" to names, "new_project" to newProject))
            if (project.optBoolean("canceled")) { progress = null; return@launch }
            if (project.optBoolean("show_preview")) { tab = MainTab.Preview; sliceResults.clear() }   // a G-code: the viewer mode
            // a single opened 3MF becomes the project document (Save Project writes back to it)
            // and only one that was opened, not one added to a project that is already open
            if (uris.size == 1 && project.optBoolean("opened_document")) {
                projectUri = uris[0]
                // the recent projects list reopens it later: keep the permission and remember the document
                runCatching { ctx.contentResolver.takePersistableUriPermission(uris[0], android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION or android.content.Intent.FLAG_GRANT_WRITE_URI_PERMISSION) }
                ctx.getSharedPreferences("recent_documents", Context.MODE_PRIVATE).edit().putString(paths.getString(0), uris[0].toString()).apply()
            }
            presets = engine.obj("presets.state")
        } catch (e: Exception) { toast = e.message }
        progress = null
        redraw()
    }

    /** Sidebar's Connection button: PhysicalPrinterDialog */
    fun openPrinterHost() = call("printhost.dialog") { if (it is JSONObject) printerHost = it }

    /** BonjourDialog: Wi-Fi drops multicast unless a lock is held during the lookup */
    fun browsePrintHosts() {
        val wifi = appContext?.applicationContext?.getSystemService(Context.WIFI_SERVICE) as? android.net.wifi.WifiManager
        val lock = runCatching { wifi?.createMulticastLock("orca-bonjour")?.apply { setReferenceCounted(false); acquire() } }.getOrNull()
        call("printhost.browse") { r ->
            if (r is JSONObject) printHostBrowse = r
            scope.launch { kotlinx.coroutines.delay(15000); runCatching { lock?.release() } }
        }
    }

    /** the CA file's Browse: the certificate copied where the engine reads it */
    fun pickCaFile() = openDocument(arrayOf("application/x-x509-ca-cert", "application/x-pem-file", "*/*")) { u ->
        val ctx = appContext ?: return@openDocument
        scope.launch {
            val path = copyToCache(ctx, u)
            call("printhost.set", jobj("key" to "printhost_cafile", "value" to path)) { if (it is JSONObject) printerHost = it }
        }
    }

    /** MainFrame's "Print" for third-party printers (Plater::send_gcode_legacy) */
    /** The owner's own printers (Device tab); a print host set for the chosen printer keeps its dialog. */
    fun sendGcode() {
        if (device.optString("url").isEmpty()) { printers.open(); tab = MainTab.Device; printers.prepare(project.optInt("current_plate")) }
        else call("printhost.send_prepare", jobj("plate" to project.optInt("current_plate")))
    }

    fun displayName(ctx: Context, u: android.net.Uri): String {
        var name: String? = null
        runCatching {
            ctx.contentResolver.query(u, arrayOf(android.provider.OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
                if (c.moveToFirst()) name = c.getString(0)
            }
        }
        return (name ?: u.lastPathSegment ?: "model.stl").replace('/', '_')
    }

    fun slice(plate: Int = project.optInt("current_plate")) = scope.launch {
        sliceWarnings.clear()
        sliceResults.remove(plate)
        slicing = true
        try {
            val r = engine.call("slice.start", jobj("plate" to plate))
            if (r != true) slicing = false
            if (r is JSONObject && r.optBoolean("canceled")) tab = MainTab.Prepare   // the user stopped at a pre-slice warning
        } catch (e: Exception) { slicing = false; toast = e.message }
    }

    fun projectCall(cmd: String, args: JSONObject = JSONObject()) = call(cmd, args) { if (it is JSONObject && it.has("objects")) { project = it; redraw(); if (cmd == "arrange") shelf.spare(args.optInt("plate", -1)) } }

    fun selectPreset(type: String, name: String, slot: Int? = null) {
        val a = jobj("type" to type, "name" to name)
        if (slot != null) a.put("slot", slot)
        call("presets.select", a) { if (it is JSONObject) presets = it }
    }

    fun presetList(type: String, all: Boolean = false, then: (JSONArray) -> Unit) =
        call("presets.list", jobj("type" to type, "all" to all)) { then(it as JSONArray) }

    /** the presets that are switched on, and for filaments what else fits the printer (choosing one switches it on) */
    fun presetLists(type: String, then: (List<JSONObject>, List<JSONObject>) -> Unit) = presetList(type) { a ->
        val on = (0 until a.length()).map { a.getJSONObject(it) }
        if (type != "filament") then(on, emptyList())
        else call("presets.list", jobj("type" to type, "hidden" to true)) { b -> then(on, (b as? JSONArray)?.let { l -> (0 until l.length()).map { l.getJSONObject(it) } }.orEmpty()) }
    }
}
