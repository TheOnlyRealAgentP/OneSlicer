package org.orcaport.mobile.look

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import bench.model.CadBusy
import bench.model.CadCompared
import bench.model.CadHandle
import bench.model.CadMark
import bench.model.CadOffer
import bench.model.CadSource
import bench.model.CadState
import bench.model.CadStep
import bench.model.CadValue
import bench.model.Page
import bench.model.Step
import bench.scene.P3
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withTimeoutOrNull
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.AppState
import org.orcaport.mobile.engine.Native
import org.orcaport.mobile.engine.jobj
import java.io.File

/** The number of the sheet that is open. The design tool lives as long as the process, and so does this. */
private var sheets by androidx.compose.runtime.mutableLongStateOf(1L)
/** where paper is not A4 */
private val LETTER = setOf("US", "CA", "MX", "PH", "CL", "CO", "VE", "GT", "CR", "PA", "DO", "SV", "NI", "PR")

/** Between the design tool (src/cadkit, answers in JSON) and its page. Decides nothing by itself. */
class DesignHost(private val app: AppState, private val st: LookState) {
    var state by mutableStateOf(CadState()); private set
    private var listening: Job? = null
    private var prepared = false
    private val preparing = Mutex()

    // Nothing here may depend on a message that comes at the right moment: the page asks until the tool is finished and its
    // latest scene is really in the picture. News only make it faster.
    private val news = Channel<Unit>(Channel.CONFLATED)
    /** Something is new in the design tool. AppState says so: it is the one reader of the engine's events, a second one would take some away from it. */
    fun changed() { news.trySend(Unit) }
    private var scene = -1L
    /** where the part is cut open: that changes the picture, but not the scene */
    private var cut = 0L
    private var finished = false
    /** the view has to be fitted to what is shown, as soon as that is there */
    private var fit = false
    private var early = false
    /** the box around everything, and whether all of it was in sight before the last command */
    private var box: Pair<P3, P3>? = null
    private var sight: Boolean? = null
    private fun inSight(b: Pair<P3, P3>): Boolean {
        val eye = st.eye ?: return true; if (st.free.isEmpty) return true
        val cam = bench.scene.SceneSpec(eye, st.free).camera; val (l, h) = b
        return (0..7).all { st.free.contains(cam.at(P3(if (it and 1 == 0) l.x else h.x, if (it and 2 == 0) l.y else h.y, if (it and 4 == 0) l.z else h.z))) }
    }

    /** Where a file belongs while it is copied and read: the sheet, and the lesson or none, at the moment it was chosen. */
    class Ticket(val sheet: Long, val stage: Long)
    private var stage = 0L
    fun ticket() = Ticket(sheets, stage)
    private var reading by mutableStateOf<List<Pair<String, Ticket>>>(emptyList())
    /** says that a file is being read, as long as its sheet is the one that is open */
    suspend fun <T> reading(name: String, t: Ticket, work: suspend () -> T): T { val r = name to t; reading = reading + r; try { return work() } finally { reading = reading.filter { it !== r } } }
    /** "Print this" was tapped, and the part is not on the plate yet */
    private var putting by mutableStateOf(false)
    /** the lines of the sheet that is open, and which ones they are */
    private var onPaper by mutableStateOf<bench.model.CadPaper?>(null)
    private var paperNumber = -1L
    val shown get() = seen.let { if (it.leaf == null) it else it.copy(paper = onPaper) }
    private val seen get() = if (putting) state.copy(busy = CadBusy(org.orcaport.mobile.ui.tr("Putting it on the plate"), -1, false)) else reading.lastOrNull { it.second.sheet == sheets && it.second.stage == stage }?.takeIf { state.busy == null }?.let { state.copy(busy = CadBusy(org.orcaport.mobile.ui.tr("Opening") + " ${it.first}", -1, false)) } ?: state

    /**
     * The unit the design tool shows and reads in is the one of the switch. It only looks at the design through it: no step to
     * undo, nothing in the file. The lessons say their sizes in mm, so they are shown in mm.
     */
    private var told: Boolean? = null
    private suspend fun agree() {
        val inches = bench.model.Units.inches && state.lesson == null
        if (told == inches) return
        app.engine.pure("cad.call", jobj("do" to "units", "inches" to inches)); told = inches
        ask(jobj("do" to "show"))
    }
    private suspend fun ask(command: JSONObject) { (app.engine.pure("cad.call", command) as? JSONObject)?.let(::take) }
    private fun take(j: JSONObject) {
        val lesson = state.lesson; val drawing = state.pen?.out
        state = read(j)
        // one draws looking straight at the paper, and looks at the part again afterwards
        val paper = state.pen?.out
        if (paper != drawing) { Native.vpView(if (paper != null) "along ${paper.x} ${paper.y} ${paper.z}" else "bench"); fit = true }
        if (state.busy?.let { it.canCancel && it.opens } == true || lesson != state.lesson) fit = true   // a model is on its way, or a lesson took the stage or left it
        // rules are for those who asked for more than the simplest mode
        val more = st.mode != bench.model.Mode.Easy
        if (j.has("many") && j.optBoolean("many") != more) send(jobj("do" to "pen_more", "on" to more))
        sheets = maxOf(sheets, j.optLong("sheet")); stage = j.optLong("stage")
        val settled = j.optBoolean("settled"); val number = j.optLong("scene"); val place = j.optLong("cut")
        finished = settled && j.optLong("drawn", -1) == number && j.optLong("cut_drawn") == place
        fun corner(k: String) = j.optJSONArray(k)!!.let { P3(it.optDouble(0).toFloat(), it.optDouble(1).toFloat(), it.optDouble(2).toFloat()) }
        // a model on its way, or a part with many steps, can be seen before it is done: the view goes there once
        if (settled) early = false else if (fit && !early && j.optBoolean("looks")) { early = true; box = (corner("low") to corner("high")).takeIf { it.first != it.second }; look() }
        if (settled) {
            // with the drawings that are to be seen, so there can be something to look at without any part
            val empty = box == null
            box = (corner("low") to corner("high")).takeIf { it.first != it.second }
            // it has grown out of the picture, or going back led from an empty sheet to another part: the view follows. Who looks at a detail keeps it
            // (a tool that waits for a touch is not done yet)
            if (state.armed == null) { if ((sight == true || empty) && box?.let(::inSight) == false) fit = true; sight = null }
            if (fit) { fit = false; look() }
        }
        val leaf = state.leaf
        if (leaf == null) { onPaper = null; paperNumber = -1 } else if (leaf.number != paperNumber) {
            paperNumber = leaf.number
            app.scope.launch { try { (app.engine.pure("cad.call", jobj("do" to "paper_lines")) as? JSONObject)?.let { onPaper = readPaper(it) } } catch (e: CancellationException) { throw e } catch (e: Exception) { paperNumber = -1 } }
        }
        // the 3D view draws only when it is told to
        if (number != scene || place != cut || !finished) { scene = number; cut = place; app.redraw() }
    }
    private var sent: Job? = null
    private fun send(command: JSONObject) = app.scope.launch { if (sight == null) sight = box?.let(::inSight); try { ask(command) } catch (e: Exception) { app.toast = e.message }; changed() }.also { sent = it }

    /** The letters, and the design that was open last. Before anything else is opened: it would take its place. */
    suspend fun prepare() {
        preparing.withLock {
            if (prepared) return
            val e = app.engine
            ask(jobj("do" to "prepare", "font" to File(e.resourcesDir, "fonts/HarmonyOS_Sans_SC_Regular.ttf").path, "folder" to File(e.dataDir, "design").path))
            prepared = true
        }
    }

    /** Shows the design in the 3D view. */
    fun enter() {
        listening?.cancel()
        fit = true; finished = false
        listening = app.scope.launch {
            try { app.engine.pure("cad.view", jobj("on" to true)); prepare(); agree(); app.scope.launch { runCatching { app.engine.call("cad.print_with", JSONObject()) } }; Native.vpView("bench") } catch (e: CancellationException) { throw e } catch (e: Exception) { app.toast = e.message }
            var wait = 100L
            while (isActive) {
                try { ask(jobj("do" to "show")); agree() } catch (e: CancellationException) { throw e } catch (e: Exception) { finished = false }
                if (finished) { news.receive(); wait = 100 } else { withTimeoutOrNull(wait) { news.receive() }; wait = (wait * 3 / 2).coerceAtMost(if (state.busy != null) 250 else 1000) }
            }
        }
    }
    fun leave() {
        listening?.cancel(); listening = null
        app.scope.launch { runCatching { app.engine.pure("cad.view", jobj("on" to false)) }; app.redraw() }
    }
    private fun look() { if (st.page == Page.Design) Native.vpZoomTo("all"); app.redraw() }
    /** A lesson is over when its part is printed or another one is opened; the design from before comes back. */
    private suspend fun endLesson() {
        val id = state.lesson ?: return
        val last = lessons.firstOrNull { it.id == id }?.let { state.lessonStep >= it.steps.size - 1 } == true
        ask(jobj("do" to if (last) "lesson_next" else "lesson_leave"))
    }

    // ---- opening a model: Easy and Intermediate prepare it without a word, Pro asks what to do
    private val prefs get() = app.appContext?.getSharedPreferences("design", android.content.Context.MODE_PRIVATE)
    private var waiting: ((JSONObject) -> Unit)? = null
    private fun prepared(name: String, triangles: Int, file: Boolean, open: (JSONObject) -> Unit) {
        if (st.mode != bench.model.Mode.Pro) return open(JSONObject())
        prefs?.getString("prepare", null)?.let { return open(runCatching { JSONObject(it) }.getOrDefault(JSONObject())) }
        waiting = open; fromFile = file; asked = name
        st.ask(bench.model.Ask.Prepare(name, triangles, "What should be done before you edit it?"))
    }
    private var fromFile = false
    private var asked = ""
    /** the answer to the question; false when it was another question */
    fun answer(what: String, question: bench.model.Ask?): Boolean {
        if (!what.startsWith("prepare:")) return false
        val open = waiting ?: return true
        val (how, remember) = when (question) {
            is bench.model.Ask.Prepare -> when (question.choice) {
                0 -> JSONObject() to question.remember
                1 -> { st.ask(bench.model.Ask.PrepareSteps(asked, withUnit = fromFile, remember = question.remember)); return true }
                else -> jobj("repair" to false, "find_faces" to false) to question.remember
            }
            is bench.model.Ask.PrepareSteps -> jobj("repair" to question.repair, "find_faces" to question.faces).apply {
                bench.model.Ask.PrepareSteps.TOLERANCES[question.tolerance].toDoubleOrNull()?.let { put("tolerance", it) }
                if (fromFile && question.unit > 0) put("unit", bench.model.Ask.PrepareSteps.UNITS[question.unit])
            } to question.remember
            else -> return true
        }
        if (remember) prefs?.edit()?.putString("prepare", how.toString())?.apply()
        waiting = null; st.ask(null); open(how)
        return true
    }

    /** What was painted on an object, and texts one can still type: said before anything is done to it. */
    private fun goesAlong(o: JSONObject): List<String> {
        val painted = listOf("supports_painted" to "supports", "seam_painted" to "seams", "mm_painted" to "colors", "fuzzy_painted" to "fuzzy skin", "ironing_painted" to "ironing").filter { o.optBoolean(it.first) }.map { it.second }
        val names = if (painted.size > 1) painted.dropLast(1).joinToString(", ") + " and " + painted.last() else painted.firstOrNull()
        val typed = o.optJSONArray("volumes").objects().any { it.optBoolean("text") || it.optBoolean("svg") }
        return listOfNotNull(
            names?.let { "Painted $it stay where the surface stays, also when the part is moved or turned. On faces you pull or take away the paint goes." },
            if (o.optBoolean("variable_layer_height")) "Layer heights that vary are set back when the part gets higher or lower." else null,
            if (typed) "A text or drawing from the plate becomes a plain shape as soon as you change it here." else null)
    }
    private var along = emptyList<String>()

    /** an object of the plate comes here for editing */
    fun edit(obj: Int, page: String = "", license: String = "") {
        val o = app.project.optJSONArray("objects").objects().getOrNull(obj) ?: return
        prepared(o.optString("name"), o.optInt("facets"), file = false) { how ->
            app.scope.launch {
                runCatching { prepare(); endLesson() }
                along = goesAlong(o)
                app.call("cad.edit", how.put("sheet", ++sheets).put("obj", obj).put("page", page).put("license", license)) { r ->
                    if (r is JSONObject) take(r)
                    st.showDesign()
                }
            }
        }
    }
    /** one of the useful objects, as a design with its steps (cadkit: "object"). `about`: path, sizes, texts */
    fun openObject(about: JSONObject) = app.scope.launch {
        runCatching { prepare(); endLesson() }
        along = emptyList()
        send(org.json.JSONObject(about.toString()).put("do", "object").put("sheet", ++sheets))
        st.showDesign()
    }
    /** a file goes straight into the open design; it is removed when it was read */
    fun openFile(path: String, name: String, t: Ticket) {
        val drawing = File(path).extension.lowercase() in setOf("dxf", "svg")
        val read = { how: JSONObject ->
            app.scope.launch { reading(name, t) { app.call("cad.open_file", how.put("path", path).put("name", name).put("sheet", t.sheet).put("stage", t.stage)) { if (drawing) fit = true; changed() }.join() } }.invokeOnCompletion { File(path).delete() }
            Unit
        }
        // a drawing needs no preparing
        if (drawing) read(JSONObject()) else prepared(name, 0, file = true, read)
    }

    /** the drawing as a file: dxf, svg, or a pdf in its real size on the paper that is usual here */
    private fun saveDrawing(kind: String) = app.export("cad.call", jobj("do" to "save_drawing", "kind" to kind, "letter" to letter), "${fileName()}.$kind", "Drawing saved")
    private val letter get() = java.util.Locale.getDefault().country in LETTER
    private fun fileName() = state.title.ifEmpty { org.orcaport.mobile.ui.tr("Drawing") }.replace(Regex("[/\\\\:*?\"<>|]"), "_")

    /** Escape and Back: leaves what was begun, else lets go of what is selected. The part stays as it is. False: there was nothing to leave. */
    fun escape(): Boolean {
        val p = state.pen
        when { state.leaf != null -> act("paper_close", ""); p != null -> if (p.tool != "move") act("pen", "move") else return false; state.armed != null -> act("disarm", ""); state.selected != "none" -> act("act", "deselect"); else -> return false }
        return true
    }

    fun act(what: String, about: String) {
        when (what) {
            // "original": the model as it came goes back to the plate; undo in this tool leads back to what was made of it
            "print", "original" -> if (!putting) app.scope.launch { putting = true; sent?.join(); app.call("cad.print", jobj("original" to (what == "original"))) { r ->
                if (r is JSONObject && r.has("objects")) app.project = r
                // paint that went with the surface it was on: it is said, and the way back too
                (r as? JSONObject)?.optJSONObject("paint_lost")?.let { lost ->
                    val said = listOf("supports" to "supports", "seam" to "seams", "color" to "colors", "fuzzy" to "fuzzy skin", "ironing" to "ironing").mapNotNull { (k, name) -> lost.optDouble(k, 0.0).takeIf { it > 0 }?.let { if (it > 0.995) "all $name" else "${(it * 100).toInt().coerceAtLeast(1)} % of the $name" } }
                    val heights = if (r.optBoolean("heights_lost")) "The part has another height, so its varying layer heights were set back. Undo brings them back." else null
                    if (said.isEmpty()) heights?.let { app.toast = it } else app.toast = "Painting went with the faces that were changed: ${said.joinToString(", ")}. Undo brings it back." + (heights?.let { " $it" } ?: "")
                }
                st.page(Page.Path); st.go(Step.Model)
                app.scope.launch { runCatching { endLesson() } }
            }.invokeOnCompletion { putting = false } }
            "arm" -> { if (state.empty) fit = true; send(jobj("do" to "arm", "kind" to about)) }
            "combine" -> send(jobj("do" to "combine", "op" to about))
            "name" -> send(jobj("do" to "name", "name" to about.substringBefore('='), "value" to about.substringAfter('=')))
            "set" -> send(jobj("do" to "set", "key" to about.substringBefore('='), "value" to about.substringAfter('=')))
            "text" -> send(jobj("do" to "text", "value" to about))
            "how" -> send(jobj("do" to "how", "how" to about))
            "act" -> send(jobj("do" to "act", "what" to about))
            // back from a view that was turned beside the drawing
            "straight" -> state.pen?.let { Native.vpView("along ${it.out.x} ${it.out.y} ${it.out.z}"); app.redraw() }
            "pen" -> send(jobj("do" to "pen", "tool" to about))
            "compare" -> send(jobj("do" to "compare", "on" to (about == "on")))
            // only the picture is cut open, never the part
            "section" -> send(jobj("do" to "section", "way" to about))
            "section_to" -> send(jobj("do" to "section", "deep" to (about.toDoubleOrNull() ?: return)))
            "section_typed" -> send(jobj("do" to "section", "value" to about))
            "select" -> send(jobj("do" to "select", "step" to (about.toIntOrNull() ?: return)))
            // calls overtake each other: the number says which sheet is meant (Session::new_sheet, Session::open_for)
            "new" -> { along = emptyList(); send(jobj("do" to "new", "sheet" to ++sheets)) }
            "open" -> st.openForDesign()
            "save" -> saveDrawing(about)
            "paper" -> send(jobj("do" to "paper_open", "letter" to letter, "material" to about, "date" to java.time.LocalDate.now().toString()))
            "paper_set" -> send(jobj("do" to "paper_set", "key" to about.substringBefore('='), "value" to about.substringAfter('=')))
            "paper_touch" -> about.split(' ').map { it.toDouble() }.let { (x, y, r) -> send(jobj("do" to "paper_touch", "x" to x, "y" to y, "reach" to r)) }
            "paper_save" -> app.export("cad.call", jobj("do" to "paper_save", "kind" to about), "${fileName()}.$about", "Drawing saved")
            else -> send(jobj("do" to what))   // disarm, undo, redo, cancel_open
        }
    }

    private fun JSONArray?.words() = this?.let { a -> List(a.length()) { a.optString(it) } }.orEmpty()
    private fun JSONArray?.floats() = this?.let { a -> FloatArray(a.length()) { a.optDouble(it).toFloat() } } ?: FloatArray(0)
    /** the lines of the sheet; they are fetched only when they are others */
    private fun readPaper(j: JSONObject) = bench.model.CadPaper(j.optDouble("w").toFloat(), j.optDouble("h").toFloat(),
        j.optJSONArray("lines")?.let { l -> (0 until l.length()).map { l.getJSONArray(it).let { x -> bench.model.PaperLine(x.optString(0), x.optDouble(1).toFloat(), x.optJSONArray(2).floats().toList(), x.optJSONArray(3).floats()) } } }.orEmpty().filter { it.at.size > 3 },
        j.optJSONArray("arrows")?.let { l -> (0 until l.length()).map { l.optJSONArray(it).floats() } }.orEmpty(),
        j.optJSONArray("words").objects().map { bench.model.PaperWord(it.optDouble("x").toFloat(), it.optDouble("y").toFloat(), it.optDouble("h").toFloat(), it.optString("text"), it.optDouble("turn").toFloat(), it.optInt("hold"), it.optBoolean("small")) },
        j.optJSONArray("picked")?.let { l -> (0 until l.length()).map { l.optJSONArray(it).floats() } }.orEmpty(), j.optJSONArray("size")?.let { androidx.compose.ui.geometry.Offset(it.optDouble(0).toFloat(), it.optDouble(1).toFloat()) })

    private fun read(j: JSONObject): CadState {
        fun JSONObject.text(k: String) = if (isNull(k)) null else optJSONObject(k)?.let(::sentence)
        fun JSONArray?.point() = this?.takeIf { it.length() == 3 }?.let { P3(it.optDouble(0).toFloat(), it.optDouble(1).toFloat(), it.optDouble(2).toFloat()) }
        fun JSONObject.p(k: String) = optJSONArray(k).point() ?: P3(0f, 0f, 0f)
        fun JSONObject.word(k: String) = if (isNull(k)) null else optString(k)
        val source = j.optJSONObject("source") ?: JSONObject()
        val report = j.optJSONObject("report")
        return CadState(
            j.optString("title"), j.optBoolean("empty"), j.optString("selected"), j.optString("name"), j.word("text"), j.word("how"),
            j.optJSONArray("values").objects().map { CadValue(it.optString("key"), it.optString("name"), it.optString("value"), it.optString("unit"), it.word("formula")) },
            j.optJSONArray("handles").objects().map { CadHandle(it.optString("id"), it.p("at"), it.p("dir")) },
            j.optJSONArray("marks").objects().map { CadMark(it.optString("key"), it.optString("name"), it.optString("value"), it.optString("lead"), it.p("a"), it.p("b"), it.p("from_a"), it.p("from_b"), it.optJSONArray("side").point()) },
            j.optJSONArray("guides")?.let { g -> (0 until g.length()).mapNotNull { i -> val l = g.optJSONArray(i); (l?.optJSONArray(0).point() ?: return@mapNotNull null) to (l?.optJSONArray(1).point() ?: return@mapNotNull null) } }.orEmpty(),
            j.optJSONArray("actions")?.let { a -> List(a.length()) { a.optString(it) } }.orEmpty(), j.optJSONArray("spot").point(), j.word("armed"),
            j.text("hint"), j.text("message"), j.optJSONObject("busy")?.let { CadBusy(sentence(it.optJSONObject("what") ?: JSONObject()), it.optInt("percent", -1), it.optBoolean("can_cancel"), it.optBoolean("opens")) },
            j.optJSONArray("size").point(), j.optDouble("volume", 0.0), j.optBoolean("inches"), j.optInt("parts"), j.optBoolean("can_undo"), j.optBoolean("can_redo"),
            j.optJSONArray("steps").objects().map { CadStep(it.optInt("id"), it.optString("name"), it.text("note"), it.optBoolean("left_out")) },
            CadSource(source.optString("name"), source.optString("page"), source.optString("license"), j.optBoolean("original"), source.optString("author"), j.text("allows")),
            report?.optJSONArray("lines").objects().map(::sentence), report?.optDouble("largest_distance", 0.0) ?: 0.0,
            j.optJSONObject("lesson")?.optString("id"), j.optJSONObject("lesson")?.optInt("at") ?: 0,
            pen = j.optJSONObject("pen")?.let { p ->
                fun line(a: JSONArray?) = a?.let { l -> (0 until l.length()).mapNotNull { l.optJSONArray(it).point() } }.orEmpty()
                bench.model.CadPen(p.optString("tool"), p.optJSONArray("curves").objects().map { bench.model.CadCurve(line(it.optJSONArray("points")), it.optBoolean("picked"), it.optBoolean("help"), it.optBoolean("settled")) }, line(p.optJSONArray("points")),
                    p.optJSONArray("areas").objects().map { x -> bench.model.CadArea(x.optJSONArray("loops").let { l -> (0 until (l?.length() ?: 0)).map { line(l?.optJSONArray(it)) } }, x.optBoolean("on")) },
                    p.p("out"), p.optInt("free"), p.optBoolean("can_raise"), p.optBoolean("can_turn"), p.optBoolean("picked"), p.optBoolean("help"),
                    p.optBoolean("many"), line(p.optJSONArray("picked_points")), p.optJSONArray("offers").objects().map { it.optString("id") to it.text("name").orEmpty() }, p.optJSONArray("rules").objects().map { it.optString("id") to it.text("name").orEmpty() })
            },
            goesAlong = if (j.optJSONObject("lesson") == null && !j.optBoolean("empty")) along else emptyList(),
            places = report?.optJSONArray("places")?.let { l -> (0 until l.length()).mapNotNull { i -> (l.optJSONArray(i)?.optJSONArray(0).point() ?: return@mapNotNull null) to (l.optJSONArray(i)?.optJSONArray(1).point() ?: return@mapNotNull null) } }.orEmpty(),
            compared = j.optJSONObject("compared")?.let { CadCompared(it.optDouble("added"), it.optDouble("removed"), it.p("size"), it.optDouble("volume")) },
            which = j.optLong("which"), kind = j.word("kind"),
            firstLook = j.optBoolean("first_look"),
            inside = j.optJSONObject("section")?.let { bench.model.CadInside(it.optString("way"), it.optDouble("deep"), it.optDouble("whole"), it.optString("value")) },
            filament = j.optJSONArray("filament").objects().map(::sentence), mates = j.optJSONArray("mates").words(), again = j.word("again"),
            names = j.optJSONArray("names").objects().map { bench.model.CadName(it.optString("name"), it.optString("label"), it.optString("value"), it.optString("unit")) },
            pick = j.optJSONObject("pick")?.let { bench.model.CadPick(it.optString("name"), it.optJSONArray("options").words(), it.optInt("now")) },
            leaf = j.optJSONObject("leaf")?.let { l -> bench.model.CadLeaf(l.optLong("number"), l.optString("paper"), l.optBoolean("third"), l.optString("scale"), l.optString("drawn"), l.optJSONArray("scales").words(), l.optJSONArray("seats").words(),
                l.optBoolean("hidden"), l.optBoolean("holes"), l.optBoolean("cut"), l.optInt("body"), l.optJSONArray("bodies")?.let { b -> (0 until b.length()).map { b.getJSONArray(it).let { x -> x.optInt(0) to x.optString(1) } } }.orEmpty(),
                l.optString("material"), l.optString("person"), l.optString("note"), l.optString("date"), l.optJSONArray("sizes").objects().map { bench.model.CadLeafSize(it.optInt("id"), it.optString("text"), it.optBoolean("picked"), it.optBoolean("lost")) },
                l.optJSONArray("offers").objects().map { it.optString("id") to it.text("name").orEmpty() }, l.text("said"), l.optBoolean("ready")) },
            loose = j.optJSONArray("loose").objects().map { x -> bench.model.CadCurve(x.optJSONArray("points").let { l -> (0 until (l?.length() ?: 0)).mapNotNull { k -> l?.optJSONArray(k).point() } }, help = x.optBoolean("help")) }, drawing = j.optBoolean("drawing"),
            offer = j.optJSONObject("offer")?.let { CadOffer(it.text("text"), it.text("label").orEmpty(), it.optString("act")) },
        ).also { new -> if (new.lesson == null && state.lesson != null) loadLessons() }
    }

    /** the lessons, with how far each one is */
    var lessons by mutableStateOf<List<bench.model.Lesson>>(emptyList()); private set
    fun loadLessons() = app.scope.launch { runCatching {
        val list = (app.engine.pure("cad.call", jobj("do" to "lessons")) as? JSONArray).objects()
        fun say(s: String) = org.orcaport.mobile.ui.tr(s)
        lessons = list.map { l -> bench.model.Lesson(l.optString("id"), say(l.optString("title")), say(l.optString("about")), l.optInt("minutes"),
            l.optJSONArray("steps").objects().map { s -> bench.parts.LessonStep(if (s.isNull("target")) null else s.optString("target"), say(s.optString("title")), say(s.optString("text")), s.optBoolean("waits")) }, l.optInt("at"), "Designing", bench.icons.Icons.Sketch) }
    } }
    fun lesson(id: String?, step: Int) {
        val now = state.lesson
        if (id == null) { send(jobj("do" to "lesson_leave")); return }
        if (id == now) { send(jobj("do" to "lesson_next")); return }
        st.showDesign()
        app.scope.launch { try { prepare(); ask(jobj("do" to "lesson", "id" to id, "at" to step)) } catch (e: Exception) { app.toast = e.message }; changed() }
    }

    /** a sentence in the app's language, with its gaps filled */
    private fun sentence(t: JSONObject): String {
        var s = org.orcaport.mobile.ui.tr(t.optString("msg"))
        t.optJSONArray("args")?.let { a -> for (i in 0 until a.length()) s = s.replace("%${i + 1}%", a.optString(i)) }
        return s
    }
}
