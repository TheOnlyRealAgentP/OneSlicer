package bench.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import kotlinx.coroutines.launch
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.runtime.withFrameNanos
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import bench.parts.Num
import bench.theme.Corner
import bench.icons.Icons
import bench.model.Actions
import bench.model.CadMark
import bench.model.CadState
import bench.model.Mode
import bench.model.UiState
import bench.model.number
import bench.parts.Btn
import bench.parts.BtnKind
import bench.parts.Fix
import bench.parts.Hair
import bench.parts.IconBtn
import bench.parts.MainAction
import bench.parts.Notice
import bench.parts.NumberField
import bench.parts.NumberPad
import bench.parts.PanelHead
import bench.parts.Marks
import bench.parts.Readout
import bench.parts.Scale
import bench.parts.SceneLines
import bench.parts.Section
import bench.parts.Segments
import bench.parts.SelectionBar
import bench.parts.SizeTag
import bench.parts.TextField
import bench.parts.Tone
import bench.parts.Tool
import bench.parts.Txt
import bench.parts.floating
import bench.parts.lessonTarget
import bench.parts.numbers
import bench.parts.onScene
import bench.parts.overKeys
import bench.scene.Eye
import bench.scene.P3
import bench.scene.SceneLook
import bench.scene.SceneSpec
import bench.theme.Bench
import bench.theme.Gap
import bench.theme.Side
import bench.theme.line

private val SHAPES = listOf(
    Triple("box", "Box", Icons.Box), Triple("cylinder", "Cylinder", Icons.Cylinder), Triple("sphere", "Sphere", Icons.Ball), Triple("cone", "Cone", Icons.Cone),
    Triple("text", "Text", Icons.Text),
)
/** last in the row: these are the ones behind "More" where the window is low */
private val MORE = listOf(Triple("tube", "Tube", Icons.Tube), Triple("wedge", "Wedge", Icons.Wedge), Triple("ring", "Ring", Icons.Touch), Triple("slot", "Slot", Icons.Size), Triple("bolt", "Bolt", Icons.Screw), Triple("nut", "Nut", Icons.HexNut), Triple("cap", "Screw cap", Icons.ScrewCap), Triple("gear", "Gear", Icons.Cog))

private val PART = listOf("both", "apart", "only")
private val MATES = mapOf("nut" to ("Nut" to Icons.HexNut), "cap" to ("Screw cap" to Icons.ScrewCap), "bolt" to ("Bolt" to Icons.Screw))

private val DRAWING = listOf(
    listOf(Tool("move", "Select", Icons.Pointer)),
    listOf(Tool("line", "Line", Icons.Line), Tool("rectangle", "Rectangle", Icons.Rectangle), Tool("circle", "Circle", Icons.Circle), Tool("arc", "Arc", Icons.Arc)),
    listOf(Tool("erase", "Take away", Icons.Trim)),
)

private val DRAWING_MORE = listOf(DRAWING[0], DRAWING[1], DRAWING[2] + Tool("corner", "Round", Icons.RoundEdge) + Tool("offset", "Beside", Icons.Copies))

private fun tools(s: UiState, d: CadState): List<List<Tool>> {
    if (d.pen != null) return if (d.pen.many) DRAWING_MORE else DRAWING
    fun t(x: Triple<String, String, ImageVector>, on: Boolean = true) = Tool(x.first, x.second, x.third, on)
    val edges = listOf(Tool("round", "Round", Icons.RoundEdge, d.parts > 0), Tool("bevel", "Bevel", Icons.BevelEdge, d.parts > 0), Tool("hollow", "Hollow", Icons.Hollow, d.parts > 0), Tool("thread", "Thread", Icons.ScrewThread, d.parts > 0), Tool("repeat", "Repeat", Icons.Pattern, d.parts > 0), Tool("mirror", "Mirror", Icons.Mirror, d.parts > 0))
    // the ways to begin come first and are always in sight
    return listOf(listOf(Tool("draw", "Draw", Icons.Sketch), Tool("open", "Open", Icons.Folder)), listOf(t(Triple("hole", "Hole", Icons.Hole), d.parts > 0)) + SHAPES.map { t(it) }, edges,
        listOf(Tool("combine", "Combine", Icons.Combine, d.parts > 1)) + (if (s.mode == Mode.Easy) MORE.take(2) else MORE).map { t(it) })
}

/** Designing a part, on the real design tool. "Print this" puts it on the plate, "Edit" there comes back. */
@Composable
fun CadPage(s: UiState, d: CadState, a: Actions) {
    if (d.leaf != null) return LeafPage(s, d, d.leaf, a)
    // the value whose keys are open, and what was typed so far
    var open by remember { mutableStateOf<String?>(null) }
    var typed by remember { mutableStateOf("") }
    var combining by remember { mutableStateOf(false) }
    LaunchedEffect(d.selected, d.name) { open = null }
    LaunchedEffect(d.armed) { if (d.armed != null) combining = false }
    // a value that was typed and not confirmed counts too
    val focus = LocalFocusManager.current; val scope = rememberCoroutineScope()
    fun typedFirst(then: () -> Unit) { focus.clearFocus(); scope.launch { repeat(4) { withFrameNanos { } }; then() } }
    fun openKeys(key: String) { open = if (open == key) null else key; typed = "" }
    Stage(
        s, a, tools(s, d),
        { free, _ -> SceneSpec(s.eye ?: Eye(P3(0f, 0f, 10f), 160f, -30f, 30f), free, plate = 0f to 0f, numbers = false, look = SceneLook.Design) },
        { if (d.pen != null) MainAction("Pull up", { typedFirst { a.design("act", "raise") } }, it.lessonTarget("main"), Icons.Pull, enabled = d.pen.canRaise) else MainAction("Print this", { typedFirst { a.design("print") } }, it.lessonTarget("main"), Icons.Onplate, enabled = d.parts > 0 && d.busy == null) },
        active = d.pen?.tool ?: d.armed, onTool = { if (d.pen != null) a.design("pen", it) else if (it == "draw") { combining = false; a.design("draw") } else if (it == "combine" && d.armed == null) combining = !combining else { combining = false; a.design(if (it == "open") "open" else "arm", it) } }, sheetPart = 0.36f,
        over = { spec, room ->
            val cam = spec.camera; val c = Bench.colors
            // arrows and sizes come for both sides of a shape; the side one looks at counts
            val handles = d.handles.filter { spec.sees(it.at, it.dir) }
            val marks = d.marks.groupBy { it.key }.values.map { l -> l.firstOrNull { m -> m.side?.let { spec.sees((m.fromA + m.fromB) * 0.5f, it) } != false } ?: l.first() }
            // lessons keep their card off the lines of an open drawing
            val places = bench.parts.LocalLessonPlaces.current
            val lines = d.pen?.curves?.takeIf { it.isNotEmpty() }?.flatMap { it.points }?.map(cam::at)?.let { l -> androidx.compose.ui.geometry.Rect(l.minOf { it.x }, l.minOf { it.y }, l.maxOf { it.x }, l.maxOf { it.y }) }
            androidx.compose.runtime.SideEffect { if (s.lesson == null || lines == null) places.at.remove("drawing") else if (places.at["drawing"] != lines) places.at["drawing"] = lines }
            SceneLines(cam) {
                d.pen?.let { p ->
                    for (x in p.areas) area(x.loops, if (x.on) c.sceneSelect.copy(alpha = 0.20f) else c.sceneSize.copy(alpha = 0.05f))
                    for (x in p.curves) curve(x.points, if (x.picked) c.sceneSelect else if (p.many && x.settled) c.good else c.sceneHandle, if (x.picked) 3f else 2.25f, x.help)
                    for (x in p.points) dot(x, size = 7f)
                    for (x in p.pickedPoints) dot(x, on = true, size = 10f)
                }
                for (l in d.loose) curve(l.points, c.sceneHandle, 1.5f, l.help)
                if (d.pen == null) for ((lo, hi) in d.places) box(lo - P3(1f, 1f, 1f), hi + P3(1f, 1f, 1f), c.bad)
                for (g in d.guides) line(g.first, g.second, c.sceneSelect, 1f, dash = true, halo = false)
                for (m in marks) size(m.a, m.b, m.fromA, m.fromB)
                for (h in handles) handle(h.at, h.dir, 26f * this.d.density / cam.scale(h.at).coerceAtLeast(1e-3f), on = open == h.id)
            }
            val tags = with(LocalDensity.current) { apart(marks.map { tagSpot(cam.at(it.a), cam.at(it.b), 84.dp.toPx()) }, 84.dp.toPx(), 32.dp.toPx()) }
            marks.forEachIndexed { i, m -> SizeTag(m.value, if (d.inches) "in" else "mm", m.name, { openKeys(m.key) }, Modifier.onScene(tags[i], room = spec.free).lessonTarget("size:${m.key}"), open == m.key, m.lead.ifEmpty { null }) }
            val taken = with(LocalDensity.current) { val (w, h) = 42.dp.toPx() to 16.dp.toPx(); tags.map { t -> val x = t.x.coerceIn(spec.free.left + w, maxOf(spec.free.left + w, spec.free.right - w)); androidx.compose.ui.geometry.Rect(x - w, t.y - h, x + w, t.y + h) } }
            Middle(d, a, spec, room, taken, open, typed, combining, { combining = false }, onKey = { k -> typed = press(typed, k) }, onSet = { key -> if (typed.isNotEmpty()) a.design("set", "$key=$typed"); open = null })
        },
        panel = { CadPanel(s, d, a) },
    )
}

/** In the middle of its line, or beside it when the line is too short to be seen around the tag. */
internal fun tagSpot(a: Offset, b: Offset, wide: Float): Offset {
    val l = (b - a).getDistance()
    return if (l > wide * 1.2f) (a + b) / 2f else b + (if (l > 1f) (b - a) / l else Offset(1f, 0f)) * (wide * 0.7f)
}

/** Tags of small things would lie on each other: the later ones move down until each can be read and hit. */
internal fun apart(at: List<Offset>, wide: Float, high: Float): List<Offset> {
    val out = ArrayList<Offset>(at.size)
    for (p in at) {
        var q = p
        // (half a pixel less than a tag is high: moved down by its height it would still touch the other one after rounding, for ever)
        while (true) { val o = out.firstOrNull { kotlin.math.abs(it.x - q.x) < wide && kotlin.math.abs(it.y - q.y) < high - 0.5f } ?: break; q = Offset(q.x, o.y + high) }
        out += q
    }
    return out
}

/** Values that are never below zero. On glass they get the keys for numbers, which on many keyboards have no minus; formulas are for
 *  Pro, and inches are typed as "1 1/2" too: those get all keys. */
private val DIGITS = setOf("diameter", "width", "depth", "height", "top", "inner", "thickness", "letters", "room", "pitch", "gap", "deep", "wall", "length", "head", "head_deep", "teeth", "module", "bore", "count", "rows")

/** The site of a page. The whole address is kept with the design. */
fun siteOf(page: String) = page.substringAfter("://").substringBefore('/').removePrefix("www.")

/** Is the side of the part that looks this way turned to the eye? */
private fun SceneSpec.sees(at: P3, out: P3) = (eye.from - at).dot(out) > 0f

private fun press(typed: String, key: String) = when (key) { "⌫" -> typed.dropLast(1); else -> if (typed.length < 60) typed + key else typed }

/** What lies over the picture: the bar of the selection, the keys, what to do next, what is going on. */
@Composable
private fun BoxScope.Middle(d: CadState, a: Actions, spec: SceneSpec, room: FreeRoom, tags: List<androidx.compose.ui.geometry.Rect>, open: String?, typed: String, combining: Boolean, onCombined: () -> Unit, onKey: (String) -> Unit, onSet: (String) -> Unit) {
    val now = d.values.firstOrNull { it.key == open }
    val spot = d.spot
    val say = d.busy?.let { it.text + if (it.percent >= 0) "  ${it.percent} %" else "" } ?: d.message ?: d.offer?.text ?: d.hint
    // the bar of the selection stays below what is said
    var said by remember { mutableIntStateOf(0) }
    val below = with(LocalDensity.current) { if (say == null) spec.free.top else maxOf(spec.free.top, (room.top + Gap.m + Gap.xs).toPx() + said) }
    if (now != null) {
        val at = d.marks.firstOrNull { it.key == now.key }?.let { spec.camera.at((it.a + it.b) * 0.5f) } ?: spec.free.center
        val roomy = room.width > 560.dp
        NumberPad(typed.ifEmpty { now.value }, now.unit, now.name, onKey, { onSet(now.key) }, if (roomy) Modifier.onScene(at + Offset(0f, 0f), if (at.x > spec.free.center.x) 1.15f else -0.15f, 0.5f, spec.free).lessonTarget("keys") else Modifier.onScene(spec.free.center, 0.5f, 0.5f, spec.free).lessonTarget("keys"), "was ${now.value}")
    } else if (d.armed == null && spot != null && d.selected != "none" && d.busy == null) {
        val names = mapOf("drawing" to Tool("drawing", "Open the drawing", Icons.Sketch), "copy" to Tool("copy", "Copy", Icons.Copies), "repeat" to Tool("repeat", "Repeat", Icons.Pattern), "mirror" to Tool("mirror", "Mirror", Icons.Mirror), "part" to Tool("part", "The whole part", Icons.Package), "remove" to Tool("remove", "Remove", Icons.Trash), "combine" to Tool("combine", "Combine", Icons.Combine), "flatten" to Tool("flatten", "Flat bottom", Icons.Layflat))
        val list = d.actions.mapNotNull { names[it] }.filter { it.id != "combine" || d.parts > 1 }
        SelectionBar(d.name, null, list, { if (it == "combine") a.design("combine", "join") else a.design("act", it) }, Modifier.onScene(spec.camera.at(spot) + Offset(0f, -90f), 0.5f, 1f, spec.free.copy(top = minOf(below, spec.free.bottom)), off = tags))
    }
    // between the tools and the panel, not in the middle of the window: in portrait the panel would cover it
    Box(Modifier.at(room.left, room.top).width(room.width)) {
        if (combining) Box(Modifier.align(Alignment.TopCenter).padding(top = Gap.m).floating(Bench.colors.edge, raised = true)) {
            Row(Modifier.padding(horizontal = Gap.m, vertical = Gap.s), Arrangement.spacedBy(Gap.s), Alignment.CenterVertically) {
                for ((id, name, icon) in listOf(Triple("join", "Join", Icons.Combine), Triple("cut", "Cut away", Icons.Subtract), Triple("common", "Keep the overlap", Icons.Touch))) Btn(name, { onCombined(); a.design("combine", id) }, icon = icon)
            }
        } else if (say != null) Row(
            Modifier.align(Alignment.TopCenter).padding(top = Gap.m, start = Gap.m, end = Gap.m).widthIn(max = 460.dp).onSizeChanged { said = it.height }.lessonTarget("hint").floating(Bench.colors.edge, raised = true).padding(start = Gap.l, end = Gap.s, top = Gap.s, bottom = Gap.s),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Txt(say, Modifier.weight(1f, false).padding(vertical = Gap.s, horizontal = 0.dp), Bench.type.strong)
            if (d.offer != null && d.busy == null) { Spacer(Modifier.width(Gap.m)); Btn(d.offer.label, { a.design("act", d.offer.act) }) }
            if (d.pen != null && !spec.camera.straightAt(d.pen.out)) { Spacer(Modifier.width(Gap.m)); Btn("Look straight at it", { a.design("straight") }) }
            if ("inches" in d.actions && d.busy == null) Btn("From inches", { a.design("act", "inches") })
            else if (d.busy?.canCancel == true) Btn("Cancel", { a.design("cancel_open") }, kind = BtnKind.Quiet) else if (d.armed != null) Btn("Cancel", { a.design("disarm") }, kind = BtnKind.Quiet)
        }
    }
}

private val SIZES = setOf("apart", "angle", "distance", "across", "up")

/** What fits to the things that are picked: rules, and sizes between them. */
@Composable
private fun Offers(p: bench.model.CadPen, a: Actions) {
    val (sizes, rules) = p.offers.partition { it.first in SIZES }
    for ((title, list) in listOf("Make it" to rules, "Add a size" to sizes)) if (list.isNotEmpty()) {
        Section(title, Modifier.padding(start = Gap.l, top = Gap.m, bottom = Gap.xs))
        FlowRow(Modifier.padding(horizontal = Gap.l), Arrangement.spacedBy(Gap.s), Arrangement.spacedBy(Gap.xs)) { for ((id, name) in list) Btn(name, { a.design("act", "rule:$id") }, Modifier.lessonTarget("rule:$id")) }
    }
}

/** What belongs to an open drawing: its sizes, what one can do with the line that is picked, and the ways out. */
@Composable
private fun ColumnScope.PenPanel(d: CadState, p: bench.model.CadPen, a: Actions, more: Boolean) {
    val c = Bench.colors
    PanelHead("Drawing", Modifier.line(c.line, Side.Bottom)) { Btn("Done", { a.design("act", "done") }, Modifier.lessonTarget("done"), icon = Icons.Check, kind = BtnKind.Quiet) }
    Column(Modifier.weight(1f).overKeys().verticalScroll(rememberScrollState())) {
        Spacer(Modifier.height(Gap.xs))
        // several things are picked for a rule: then the rules come first, and on a phone they are in sight
        val several = p.curves.count { it.picked } + p.pickedPoints.size > 1
        if (several) Offers(p, a)
        for (v in d.values) key(v.key) { Row(Modifier.fillMaxWidth().heightIn(min = Bench.row).padding(horizontal = Gap.l), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) { Txt(v.name, style = Bench.type.strong, lines = 1); v.formula?.let { Txt("= $it", style = Bench.type.code, color = c.ink3, lines = 1) } }
            NumberField(v.value, v.unit, v.name, { a.design("set", "${v.key}=$it"); true }, Modifier.lessonTarget("value:${v.name}"), free = true, always = true)
        } }
        if (d.values.isEmpty()) Txt(if (p.curves.isEmpty()) "Sizes appear here while you draw." else if (p.many) "Select a line for its size, or several things for a rule." else "Select a line to see its size.", Modifier.padding(horizontal = Gap.l, vertical = Gap.m), Bench.type.note, c.ink2)
        if (!several) Offers(p, a)
        if (p.rules.isNotEmpty()) {
            Section("What holds here", Modifier.padding(start = Gap.l, top = Gap.m, bottom = Gap.xs))
            for ((id, name) in p.rules) Row(Modifier.fillMaxWidth().heightIn(min = 40.dp).padding(start = Gap.l, end = Gap.xs), verticalAlignment = Alignment.CenterVertically) { Txt(name, Modifier.weight(1f), lines = 1); IconBtn(Icons.Close, "Take away: $name", { a.design("act", "unsay:$id") }, size = 36.dp, color = c.ink2) }
        }
        Hair(Modifier.padding(vertical = Gap.m))
        // how much is open, what green means, and what to do about it
        if (p.many && p.curves.isNotEmpty()) Column(Modifier.padding(horizontal = Gap.l).padding(bottom = Gap.m), Arrangement.spacedBy(2.dp)) {
            Txt(if (p.free == 0) "Everything is settled" else "Not fixed yet: ${p.free}", style = Bench.type.strong, color = if (p.free == 0) c.good else c.ink)
            Txt(if (p.free == 0) "No line can move by accident. Sizes can still be changed." else "Green lines are settled. For the others type a size, pick lines for a rule, or keep a corner in place.", style = Bench.type.note, color = c.ink2)
        }
        Column(Modifier.padding(horizontal = Gap.l), Arrangement.spacedBy(Gap.xs)) {
            Btn("Turn around a line", { a.design("act", "turn_around") }, Modifier.lessonTarget("turn_around"), icon = Icons.Turn, enabled = p.canTurn)
            if (p.picked) {
                if (more || p.help) Btn(if (p.help) "Make it an outline again" else "Only a help line", { a.design("act", "help") }, icon = Icons.Line, kind = BtnKind.Quiet)
                Btn(if (p.curves.count { it.picked } > 1) "Remove these lines" else "Remove this line", { a.design("act", "take") }, icon = Icons.Trash, kind = BtnKind.Quiet)
            }
        }
        if (p.curves.isNotEmpty()) SaveDrawing(a)
        Spacer(Modifier.height(Gap.m))
    }
}

/** A drawing is worth something without a part too: for a laser, for another program, for paper. */
/** A look inside: where the part is cut open, and how far. Only the picture changes. */
@Composable
private fun Inside(d: CadState, a: Actions) {
    val x = d.inside
    if (x == null) { Row(Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.xs)) { Btn("Look inside", { a.design("section", "on") }, Modifier.lessonTarget("inside"), icon = Icons.Hollow, kind = BtnKind.Quiet) }; return }
    Section("Look inside", Modifier.padding(start = Gap.l, top = Gap.l, bottom = Gap.xs))
    Column(Modifier.padding(horizontal = Gap.l).lessonTarget("inside"), Arrangement.spacedBy(Gap.s)) {
        Segments(WAYS.map { it.second }, WAYS.indexOfFirst { it.first == x.way }, { a.design("section", WAYS[it].first) }, Modifier.fillMaxWidth())
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) { Txt("Cut away", Modifier.weight(1f), Bench.type.strong, lines = 1); NumberField(x.value, if (d.inches) "in" else "mm", "Cut away", { a.design("section_typed", it); true }, free = d.inches) }
        val one = if (d.inches) 25.4f else 1f; val whole = (x.whole / one).toFloat().coerceAtLeast(0.01f)
        // about forty marks, whatever the size of the part
        val step = generateSequence(0.001f) { it * 10f }.flatMap { sequenceOf(it, it * 2f, it * 5f) }.first { whole / it <= 50f }
        var now by remember(x.deep) { mutableStateOf((x.deep / one).toFloat()) }
        Scale(now, Marks(0f, whole, step, 10) { v -> number(v, if (step >= 0.1f) 0 else if (step >= 0.01f) 1 else 2) }, { now = it; a.design("section_to", "${it * one}") }, "Cut away", snap = false)
        Row(horizontalArrangement = Arrangement.spacedBy(Gap.s)) { Btn("The other half", { a.design("section", "flip") }, icon = Icons.Mirror); Btn("Whole again", { a.design("section", "off") }, kind = BtnKind.Quiet) }
        if (d.selected == "face" && x.way != "face") Btn("Along this face", { a.design("section", "face") }, kind = BtnKind.Quiet)
    }
}
private val WAYS = listOf("front" to "Front", "side" to "Side", "top" to "Top")

@Composable
private fun SaveDrawing(a: Actions) {
    Section("Save the drawing", Modifier.padding(start = Gap.l, top = Gap.l, bottom = Gap.xs))
    Row(Modifier.padding(horizontal = Gap.l), Arrangement.spacedBy(Gap.s)) { for (kind in listOf("DXF", "SVG", "PDF")) Btn(kind, { a.design("save", kind.lowercase()) }) }
    Txt("The PDF has the real size when it is printed at 100 %.", Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.xs), Bench.type.note, Bench.colors.ink2)
}

/** the same colors as in the 3D view (core/src/CadView.cpp) */
private val ADDED = androidx.compose.ui.graphics.Color(0.20f, 0.56f, 0.90f)
private val REMOVED = androidx.compose.ui.graphics.Color(0.93f, 0.49f, 0.16f)
/** a volume in cubic centimeters or inches */
private fun room(mm3: Double, inches: Boolean) = bench.platform.sizeText(mm3, inches, 0, 4)

private fun length(mm: Float, inches: Boolean) = bench.platform.sizeText(mm.toDouble(), inches, 1, 1)

/** 23.4 cm³ or 0.8 cm³ */
private fun volume(d: CadState): String = room(d.volume, d.inches)

@Composable
private fun ColumnScope.CadPanel(s: UiState, d: CadState, a: Actions) {
    val c = Bench.colors
    if (d.pen != null) return PenPanel(d, d.pen, a, s.mode != Mode.Easy)
    // "New part" has its place up here: further down it would move away under a finger whenever something arrives
    val head = when { d.selected != "none" -> d.name; d.title.isNotEmpty() -> d.title; !d.empty -> "Untitled part"; d.busy != null -> "A file is on its way"; else -> "New part" }
    // the line under the name is colored while the part one sees is a first look
    PanelHead(head, Modifier.line(if (d.firstLook) c.signal else c.line, Side.Bottom).semantics { if (d.firstLook) stateDescription = "The exact part is being worked out" }) { if (!d.empty || d.busy != null) Btn("New part", { a.design("new") }, icon = Icons.Newfile, kind = BtnKind.Quiet) }
    Column(Modifier.weight(1f).overKeys().verticalScroll(rememberScrollState())) {
        Spacer(Modifier.height(Gap.xs))
        if (d.names.isNotEmpty()) {
            Section("Sizes", Modifier.padding(start = Gap.l, top = Gap.s, bottom = Gap.xs))
            for (n in d.names) Row(Modifier.fillMaxWidth().heightIn(min = Bench.row).padding(horizontal = Gap.l), verticalAlignment = Alignment.CenterVertically) {
                Txt(n.label, Modifier.weight(1f), Bench.type.strong, lines = 1)
                NumberField(n.value, n.unit, n.label, { a.design("name", "${n.name}=$it"); true }, Modifier.lessonTarget("name:${n.name}"), free = s.mode == Mode.Pro || n.unit == "in")
            }
            Hair(Modifier.padding(vertical = Gap.m))
        }
        key(d.which) {
            d.pick?.let { p -> Pick(p.name, p.options, p.now) { a.design("act", "pick:${p.options[it]}") } }
            d.text?.let { t -> Row(Modifier.fillMaxWidth().padding(horizontal = Gap.l, vertical = Gap.xs), verticalAlignment = Alignment.CenterVertically) { TextField(t, "Text", { a.design("text", it); true }, Modifier.weight(1f).lessonTarget("value:text"), live = true) } }
            // the head of a screw hole is only there for those who ask for it
            for (v in d.values.filter { (s.mode != Mode.Easy || it.value != "0" || !it.key.startsWith("head")) && (s.mode == Mode.Pro || it.value != "0" || it.key != "other") }) Row(Modifier.fillMaxWidth().heightIn(min = Bench.row).padding(horizontal = Gap.l), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) { Txt(v.name, style = Bench.type.strong, lines = 1); v.formula?.let { Txt("= $it", style = Bench.type.code, color = c.ink3, lines = 1) } }
                NumberField(v.value, v.unit, v.name, { a.design("set", "${v.key}=$it"); true }, Modifier.lessonTarget("value:${v.key}"), free = s.mode == Mode.Pro || v.unit == "in" || v.formula != null || v.key !in DIGITS)
            }
        }
        if (d.kind == "round" || d.kind == "bevel") {
            Section("The edge gets", Modifier.padding(start = Gap.l, top = Gap.m, bottom = Gap.xs))
            Box(Modifier.padding(horizontal = Gap.l)) { Segments(listOf("Round", "Bevel"), if (d.kind == "round") 0 else 1, { a.design("act", if (it == 0) "to_round" else "to_bevel") }, Modifier.fillMaxWidth(), listOf(Icons.RoundEdge, Icons.BevelEdge)) }
        }
        d.how?.let { how ->
            Section("This shape", Modifier.padding(start = Gap.l, top = Gap.m, bottom = Gap.xs))
            val ways = listOf("adds", "cuts", "new")
            // in a narrow panel the words need the room of the signs
            BoxWithConstraints(Modifier.padding(horizontal = Gap.l).lessonTarget("how")) { val signs = if (maxWidth > 345.dp) listOf(Icons.Combine, Icons.Subtract, Icons.Package) else null
                if (signs != null) Segments(listOf("Adds", "Cuts", "Separate"), ways.indexOf(how).coerceAtLeast(0), { a.design("how", ways[it]) }, Modifier.fillMaxWidth(), signs) else Segments(listOf("Adds", "Cuts", "Separate"), ways.indexOf(how).coerceAtLeast(0), { a.design("how", ways[it]) }, Modifier.fillMaxWidth()) }
        }
        d.again?.let { now ->
            val part = now in PART
            Section(if (part) "The mirrored half" else "More of it", Modifier.padding(start = Gap.l, top = Gap.m, bottom = Gap.xs))
            Box(Modifier.padding(horizontal = Gap.l).lessonTarget("again")) {
                if (part) Segments(listOf("Joined", "Separate", "Only it"), PART.indexOf(now), { a.design("act", "keep:${PART[it]}") }, Modifier.fillMaxWidth())
                else Segments(listOf("Row", "Grid", "Circle", "Mirror"), listOf("row", "grid", "round", "mirror").indexOf(if (now == "across") "mirror" else now), { a.design("act", "many:" + listOf("row", "grid", "round", "mirror")[it]) }, Modifier.fillMaxWidth())
            }
            if (now == "mirror" || now == "across") Row(Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.xs)) { Btn(if (now == "mirror") "Front to back instead" else "Left to right instead", { a.design("act", "across") }, Modifier.lessonTarget("act:across"), kind = BtnKind.Quiet) }
        }
        // only a part of the pin or hole: from which end
        if (d.kind == "thread" && d.values.any { it.key == "length" && it.value != "0" }) Row(Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.xs)) { Btn("From the other end", { a.design("act", "other_end") }, Modifier.lessonTarget("act:other_end"), kind = BtnKind.Quiet) }
        if (d.mates.isNotEmpty()) {
            Section("Make what fits", Modifier.padding(start = Gap.l, top = Gap.m, bottom = Gap.xs))
            Row(Modifier.padding(horizontal = Gap.l), Arrangement.spacedBy(Gap.s)) { for (m in d.mates) MATES[m]?.let { (name, icon) -> Btn(name, { a.design("act", "mate:$m") }, Modifier.lessonTarget("act:mate:$m"), icon = icon, enabled = d.busy == null) } }
        }
        for (l in d.filament) Txt(l, Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.xs), Bench.type.note, c.ink2)
        if (d.values.isNotEmpty()) Hair(Modifier.padding(vertical = Gap.m))
        if (d.parts > 0) {
            Section(if (d.parts == 1) "The whole part" else "All ${d.parts} parts", Modifier.padding(start = Gap.l, top = Gap.s, bottom = Gap.xs))
            Row(Modifier.fillMaxWidth().padding(horizontal = Gap.l), Arrangement.SpaceBetween) {
                d.size?.let { z -> Readout("Size", numbers(listOf(z.x, z.y, z.z).joinToString(" × ") { length(it, d.inches) } to if (d.inches) "in" else "mm")) }
                Readout("Volume", numbers(volume(d) to if (d.inches) "in³" else "cm³"))
            }
            Row(Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.s)) { Btn("Drawing on paper", { a.design("paper", s.material.type) }, Modifier.lessonTarget("paper"), icon = Icons.Drawing, kind = BtnKind.Quiet, enabled = d.busy == null) }
            Inside(d, a)
        }
        if (d.goesAlong.isNotEmpty()) Column(Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.l), Arrangement.spacedBy(2.dp)) {
            Section("From the plate", Modifier.padding(bottom = Gap.xs))
            for (l in d.goesAlong) Txt(l, style = Bench.type.note, color = c.ink2)
        }
        if (d.source.name.isNotEmpty()) {
            Section("Opened model", Modifier.padding(start = Gap.l, top = Gap.l, bottom = Gap.xs))
            Column(Modifier.padding(horizontal = Gap.l), Arrangement.spacedBy(2.dp)) {
                Txt(d.source.name, style = Bench.type.strong)
                if (d.source.page.isNotEmpty()) Txt("From ${siteOf(d.source.page)}", style = Bench.type.small, color = c.ink2)
                if (d.source.author.isNotEmpty()) Txt("By ${d.source.author}", style = Bench.type.small, color = c.ink2)
                if (d.source.license.isNotEmpty()) Txt("License: ${d.source.license}", style = Bench.type.small, color = c.ink2)
                d.source.allows?.let { Txt(it, style = Bench.type.note, color = c.ink2) }
                for (l in d.report) Txt(l, style = Bench.type.note, color = c.ink2)
                if (d.report.isNotEmpty()) Txt(if (d.largestDistance < 0.0005) "Preparing it did not move the surface." else "Preparing it moved the surface by ${number(d.largestDistance.toFloat(), 3)} mm at most.", style = Bench.type.note, color = c.ink2)
            }
        }
        // while a file is read they wait where they are: nothing may move away under a finger
        if (d.source.original && d.parts > 0) Row(Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.m)) { Btn(if (d.compared == null) "Show the changes" else "Hide the changes", { a.design("compare", if (d.compared == null) "on" else "off") }, icon = Icons.Compare, kind = BtnKind.Quiet, enabled = d.busy == null) }
        d.compared?.let { x ->
            Column(Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.xs, bottom = Gap.xs), Arrangement.spacedBy(Gap.xs)) {
                for ((color, what, much) in listOf(Triple(ADDED, "Added", x.added), Triple(REMOVED, "Taken away", x.removed))) Row(verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.size(12.dp).background(color, Corner.mark)); Spacer(Modifier.width(Gap.s)); Txt(what, Modifier.weight(1f), Bench.type.strong)
                    Num(room(much, d.inches), if (d.inches) "in³" else "cm³")
                }
                Txt("Before: ${length(x.size.x, d.inches)} × ${length(x.size.y, d.inches)} × ${length(x.size.z, d.inches)} ${if (d.inches) "in" else "mm"}, ${room(x.volume, d.inches)} ${if (d.inches) "in³" else "cm³"}", style = Bench.type.note, color = c.ink2)
            }
        }
        if (d.source.original) Row(Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.s)) { Btn("Back to the original", { a.design("original") }, icon = Icons.Reset, kind = BtnKind.Quiet, enabled = d.busy == null) }
        if (d.drawing && d.parts == 0) SaveDrawing(a)
        if (s.mode != Mode.Easy && d.steps.isNotEmpty()) {
            Section("Steps", Modifier.padding(start = Gap.l, top = Gap.l, bottom = Gap.xs))
            for ((i, x) in d.steps.withIndex()) Row(Modifier.fillMaxWidth().heightIn(min = 40.dp).padding(start = Gap.l, end = Gap.xs), verticalAlignment = Alignment.CenterVertically) {
                Txt("${i + 1}  ${x.name}", Modifier.weight(1f), Bench.type.body, if (x.leftOut) c.bad else c.ink, 1)
                Btn("Show", { a.design("select", "${x.id}") }, kind = BtnKind.Quiet)
            }
        }
        for (x in d.steps.filter { it.note != null }) Notice(if (x.leftOut) Tone.Bad else Tone.Warn, x.name, Modifier.padding(horizontal = Gap.m, vertical = Gap.xs), x.note, listOf(Fix("Show", icon = Icons.Eye) { a.design("select", "${x.id}") }))
        Spacer(Modifier.height(Gap.m))
    }
}
