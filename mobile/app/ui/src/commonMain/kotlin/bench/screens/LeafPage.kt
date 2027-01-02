package bench.screens

import bench.parts.overKeys
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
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
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import bench.icons.Icons
import bench.model.Actions
import bench.model.CadLeaf
import bench.model.CadPaper
import bench.model.CadState
import bench.model.Mode
import bench.model.UiState
import bench.parts.Btn
import bench.parts.BtnKind
import bench.parts.Hair
import bench.parts.IconBtn
import bench.parts.MainAction
import bench.parts.Menu
import bench.parts.MenuItem
import bench.parts.PanelHead
import bench.parts.Section
import bench.parts.Segments
import bench.parts.SwitchRow
import bench.parts.TextField
import bench.parts.Tool
import bench.parts.Txt
import bench.parts.floating
import bench.parts.lessonTarget
import bench.theme.Bench
import bench.theme.Gap
import bench.theme.Side
import bench.scene.Eye
import bench.scene.P3
import bench.scene.SceneLook
import bench.scene.SceneSpec
import bench.theme.line

private val LOOK = listOf(listOf(Tool("fit", "Fit", Icons.Fit), Tool("closer", "Closer", Icons.Plus), Tool("farther", "Farther", Icons.Minus)))

/** The drawing of the part on paper. The sheet lies where the 3D view is; everything that can be chosen is beside it. */
@Composable
fun LeafPage(s: UiState, d: CadState, l: CadLeaf, a: Actions) {
    // how the sheet lies in the window: pixels for a millimeter (0: as large as fits), and where its upper left corner is
    var scale by remember { mutableFloatStateOf(0f) }
    var at by remember { mutableStateOf(Offset.Zero) }
    var asked by remember { mutableStateOf("") }
    LaunchedEffect(l.paper) { scale = 0f }
    Stage(
        s, a, LOOK, { free, _ -> SceneSpec(s.eye ?: Eye(P3(0f, 0f, 10f), 160f, -30f, 30f), free, plate = 0f to 0f, numbers = false, look = SceneLook.Design) },
        { MainAction("Save as PDF", { a.design("paper_save", "pdf") }, it.lessonTarget("main"), Icons.Save, enabled = l.ready && d.paper?.lines?.isNotEmpty() == true) },
        active = null, onTool = { asked = "$it ${(asked.substringAfter(' ', "0").toIntOrNull() ?: 0) + 1}" }, sheetPart = 0.4f,
        over = { _, room ->
            Box(Modifier.at(room.left, room.top).width(room.width).height(room.height).background(Bench.colors.ground).clipToBounds()) {
                PaperView(d.paper, scale, at, asked, s.mode != Mode.Easy, { k, o -> scale = k; at = o }) { x, y, r -> a.design("paper_touch", "$x $y $r") }
                Said(d, l, a, s.mode != Mode.Easy)
            }
        },
        panel = { LeafPanel(s, d, l, a) },
    )
}

/** What there is to say, over the sheet. */
@Composable
private fun BoxScope.Said(d: CadState, l: CadLeaf, a: Actions, many: Boolean) {
    val say = d.busy?.let { it.text + if (it.percent >= 0) "  ${it.percent} %" else "" } ?: d.message ?: l.said ?: if (many && l.sizes.isEmpty() && l.offers.isEmpty()) "Touch a line or a circle for its size, or two for the distance between them." else null
    if (say != null) Row(
        Modifier.align(Alignment.TopCenter).padding(top = Gap.m, start = Gap.m, end = Gap.m).widthIn(max = 460.dp).lessonTarget("hint").floating(Bench.colors.edge, raised = true).padding(start = Gap.l, end = Gap.s, top = Gap.s, bottom = Gap.s),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Txt(say, Modifier.weight(1f, false).padding(vertical = Gap.s), Bench.type.strong)
        if (d.busy?.canCancel == true) Btn("Cancel", { a.design("cancel_open") }, kind = BtnKind.Quiet) else Spacer(Modifier.width(Gap.s))
    }
}

/** The sheet itself: white paper, black lines, in the look of the file. Two fingers or the wheel bring it closer, one moves it. */
@Composable
private fun PaperView(p: CadPaper?, scale: Float, at: Offset, asked: String, touches: Boolean, onView: (Float, Offset) -> Unit, onTouch: (Float, Float, Float) -> Unit) {
    val c = Bench.colors; val d = LocalDensity.current
    var size by remember { mutableStateOf(Size.Zero) }
    val w = p?.width ?: 297f; val h = p?.height ?: 210f
    val margin = with(d) { 20.dp.toPx() }
    val fit = if (size.minDimension <= 2 * margin) 1f else minOf((size.width - 2 * margin) / w, (size.height - 2 * margin) / h)
    val k = if (scale <= 0f) fit else scale
    val o = if (scale <= 0f) Offset((size.width - w * k) / 2, (size.height - h * k) / 2) else at
    val now by rememberUpdatedState(Triple(k, o, fit)); val view by rememberUpdatedState(onView); val touch by rememberUpdatedState(onTouch); val may by rememberUpdatedState(touches)
    /** larger or smaller around a point that stays where it is, never lost out of the window */
    fun zoom(by: Float, around: Offset, moved: Offset = Offset.Zero) {
        if (size.minDimension <= 4 * margin) return
        val (k0, o0, f) = now
        val k1 = (k0 * by).coerceIn(f * 0.5f, f * 40f)
        val n = around - (around - o0) * (k1 / k0) + moved
        view(k1, Offset(n.x.coerceIn(margin * 2 - w * k1, size.width - margin * 2), n.y.coerceIn(margin * 2 - h * k1, size.height - margin * 2)))
    }
    LaunchedEffect(asked) { when (asked.substringBefore(' ')) { "fit" -> view(0f, Offset.Zero); "closer" -> zoom(1.5f, Offset(size.width / 2, size.height / 2)); "farther" -> zoom(1 / 1.5f, Offset(size.width / 2, size.height / 2)) } }
    val ink = Color(0xFF16181C); val measure = rememberTextMeasurer(256)
    // the lines of each pen as one path, in millimeters; the picture is only moved and scaled
    val paths = remember(p?.lines) { p?.lines.orEmpty().groupBy { Triple(it.pen, it.width, it.dash) }.map { (key, l) -> key to Path().apply { for (x in l) { moveTo(x.at[0], x.at[1]); var i = 2; while (i + 1 < x.at.size) { lineTo(x.at[i], x.at[i + 1]); i += 2 } } } } }
    val arrows = remember(p?.arrows) { Path().apply { for (x in p?.arrows.orEmpty()) if (x.size == 6) { moveTo(x[0], x[1]); lineTo(x[2], x[3]); lineTo(x[4], x[5]); close() } } }
    val picked = remember(p?.picked) { Path().apply { for (x in p?.picked.orEmpty()) if (x.size > 3) { moveTo(x[0], x[1]); var i = 2; while (i + 1 < x.size) { lineTo(x[i], x[i + 1]); i += 2 } } } }
    val font = Bench.type.body
    Canvas(Modifier.fillMaxSize().onSizeChanged { size = Size(it.width.toFloat(), it.height.toFloat()) }.semantics { contentDescription = "The sheet" }.pointerInput(w, h, d) {
        val slop = viewConfiguration.touchSlop
        awaitEachGesture {
            val first = awaitFirstDown(requireUnconsumed = false)
            var far = 0f; var two = false
            while (true) {
                val e = awaitPointerEvent()
                if (e.changes.none { it.pressed }) break
                if (e.changes.size > 1) two = true
                val pan = e.calculatePan(); far += pan.getDistance()
                if (two || far > slop) { zoom(e.calculateZoom(), e.calculateCentroid(useCurrent = false).takeIf { it != Offset.Unspecified } ?: first.position, pan); e.changes.forEach { if (it.positionChanged()) it.consume() } }
            }
            // a touch, not a movement: where it is on the paper, from the lower left corner
            if (!two && far <= slop && may) { val (k1, o1, _) = now; val q = (first.position - o1) / k1; touch(q.x, h - q.y, with(d) { 14.dp.toPx() } / k1) }
        }
    }.pointerInput(w, h, d) { awaitPointerEventScope { while (true) { val e = awaitPointerEvent(); if (e.type == PointerEventType.Scroll) { val x = e.changes.first(); zoom(if (x.scrollDelta.y < 0) 1.2f else 1 / 1.2f, x.position); x.consume() } } } }) {
        drawRect(Color.Black.copy(alpha = 0.35f), o + Offset(3.dp.toPx(), 3.dp.toPx()), Size(w * k, h * k))
        drawRect(Color.White, o, Size(w * k, h * k))
        // y goes up on the paper
        withTransform({ translate(o.x, o.y + h * k); scale(k, -k, Offset.Zero) }) {
            val thin = 1f / k
            for ((key, path) in paths) { val (_, wide, dash) = key; drawPath(path, ink, style = Stroke(maxOf(wide, thin), cap = StrokeCap.Round, join = StrokeJoin.Round, pathEffect = if (dash.isEmpty()) null else PathEffect.dashPathEffect(dash.toFloatArray()))) }
            drawPath(arrows, ink)
            if (p?.picked?.isNotEmpty() == true) drawPath(picked, PICKED, style = Stroke(maxOf(0.9f, 3 * thin), cap = StrokeCap.Round, join = StrokeJoin.Round))
        }
        for (x in p?.words.orEmpty()) {
            val high = x.height * k
            if (high < 1.5f) continue   // too small to be read: it would only cost time
            val place = Offset(o.x + x.x * k, o.y + (h - x.y) * k)
            val on = p?.size?.let { (it - Offset(x.x, x.y)).getDistance() < x.height * 1.5f } == true
            val t = measure.measure(x.text, font.copy(color = if (on) PICKED else if (x.small) Color(0xFF5B616B) else ink, fontSize = (high / 0.7f / density / fontScale).sp), maxLines = 1, softWrap = false)
            val left = when (x.hold) { 0 -> 0f; 1 -> t.size.width / 2f; else -> t.size.width.toFloat() }
            rotate(-x.turn, place) { drawText(t, topLeft = Offset(place.x - left, place.y - t.firstBaseline)) }
        }
    }
}
/** what is picked, on white paper */
private val PICKED = Color(0xFFC77700)

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ColumnScope.LeafPanel(s: UiState, d: CadState, l: CadLeaf, a: Actions) {
    val c = Bench.colors; val more = s.mode != Mode.Easy
    fun set(key: String, value: String) = a.design("paper_set", "$key=$value")
    fun set(key: String, on: Boolean) = set(key, if (on) "on" else "off")
    PanelHead("Drawing on paper", Modifier.line(c.line, Side.Bottom)) { Btn("Done", { a.design("paper_close") }, Modifier.lessonTarget("done"), icon = Icons.Check, kind = BtnKind.Quiet) }
    Column(Modifier.weight(1f).overKeys().verticalScroll(rememberScrollState())) {
        Row(Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.m), Arrangement.spacedBy(Gap.s), Alignment.CenterVertically) {
            Txt("Save as", Modifier.weight(1f), Bench.type.strong)
            Btn("PDF", { a.design("paper_save", "pdf") }, enabled = l.ready); Btn("DXF", { a.design("paper_save", "dxf") }, enabled = l.ready)
        }
        // what was touched comes first, it is what one is doing
        if (l.offers.isNotEmpty()) {
            Section("Add a size", Modifier.padding(start = Gap.l, top = Gap.m, bottom = Gap.xs))
            FlowRow(Modifier.padding(horizontal = Gap.l), Arrangement.spacedBy(Gap.s), Arrangement.spacedBy(Gap.xs)) { for ((id, name) in l.offers) Btn(name, { a.design("act", "size:$id") }, Modifier.lessonTarget("size:$id")) }
        }
        if (l.sizes.isNotEmpty() && more) {
            Section("Added sizes", Modifier.padding(start = Gap.l, top = Gap.m, bottom = Gap.xs))
            for (z in l.sizes) Row(Modifier.fillMaxWidth().heightIn(min = 40.dp).padding(start = Gap.l, end = Gap.xs), verticalAlignment = Alignment.CenterVertically) {
                Txt(if (z.lost) "Its line is gone" else z.text, Modifier.weight(1f), if (z.picked) Bench.type.strong else Bench.type.body, if (z.lost) c.bad else if (z.picked) c.signalInk else c.ink, 1)
                IconBtn(Icons.Close, "Remove this size", { a.design("act", "unsize:${z.id}") }, size = 36.dp, color = c.ink2)
            }
        }
        if (l.bodies.size > 1) Pick("Part", l.bodies.map { it.second }, l.bodies.indexOfFirst { it.first == l.body }) { set("body", "${l.bodies[it].first}") }
        Section("Paper", Modifier.padding(start = Gap.l, top = Gap.m, bottom = Gap.xs))
        Box(Modifier.padding(horizontal = Gap.l)) { Segments(PAPERS.map { it.second }, PAPERS.indexOfFirst { it.first == l.paper }, { set("paper", PAPERS[it].first) }, Modifier.fillMaxWidth(), even = false) }
        Section("Arrangement", Modifier.padding(start = Gap.l, top = Gap.m, bottom = Gap.xs))
        Box(Modifier.padding(horizontal = Gap.l)) { Segments(listOf("European", "American"), if (l.third) 1 else 0, { set("third", it == 1) }, Modifier.fillMaxWidth()) }
        Txt(if (l.third) "The view from above stands above, the right side to the right." else "The view from above stands below, the left side to the right.", Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.xs), Bench.type.note, c.ink2)
        if (more) {
            Section("Views", Modifier.padding(start = Gap.l, top = Gap.m, bottom = Gap.xs))
            for ((id, name) in SEATS) SwitchRow(name, id in l.seats, { set(id, it) }, enabled = id !in l.seats || l.seats.size > 1)
            Pick("Scale", listOf("As large as fits" + if (l.scale == "auto" && l.drawn.isNotEmpty()) ", ${l.drawn}" else "") + l.scales, if (l.scale == "auto") 0 else l.scales.indexOf(l.scale) + 1) { set("scale", if (it == 0) "auto" else l.scales[it - 1]) }
            SwitchRow("Hidden lines", l.hidden, { set("hidden", it) }, note = "Dashed, what lies behind")
            SwitchRow("Sizes of holes and pins", l.holes, { set("holes", it) })
            SwitchRow("Cut open", l.cut, { set("cut", it) }, note = "The front view shows the inside", enabled = "front" in l.seats)
            Section("Title block", Modifier.padding(start = Gap.l, top = Gap.m, bottom = Gap.xs))
            for ((key, name, value) in listOf(Triple("material", "Material", l.material), Triple("person", "Drawn by", l.person), Triple("note", "Note", l.note))) Row(Modifier.fillMaxWidth().heightIn(min = Bench.row).padding(horizontal = Gap.l), verticalAlignment = Alignment.CenterVertically) {
                Txt(name, Modifier.width(84.dp), Bench.type.strong, lines = 1)
                TextField(value, name, { set(key, it); true }, Modifier.weight(1f))
            }
        }
        Hair(Modifier.padding(vertical = Gap.m))
        Txt("Printed at 100 % the PDF has the scale it says. The sheet follows when the part changes.", Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.xs), Bench.type.note, c.ink2)
        if (!more) Txt("Intermediate has more: other views and scales, sizes by touch, a view cut open.", Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.xs), Bench.type.note, c.ink2)
        Spacer(Modifier.height(Gap.m))
    }
}
private val PAPERS = listOf("a4" to "A4", "a3" to "A3", "letter" to "Letter", "tabloid" to "Tabloid")
private val SEATS = listOf("front" to "Front", "side" to "Side", "top" to "From above", "slanted" to "Slanted")

/** A choice out of many, behind one button. */
@Composable
fun Pick(name: String, options: List<String>, now: Int, onPick: (Int) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Row(Modifier.fillMaxWidth().heightIn(min = Bench.row).padding(horizontal = Gap.l), verticalAlignment = Alignment.CenterVertically) {
        Txt(name, Modifier.weight(1f), Bench.type.strong, lines = 1)
        Box(Modifier.lessonTarget("pick")) { Btn(options.getOrElse(now) { "" }, { open = true }, end = Icons.Down); Menu(open, { open = false }, options.mapIndexed { i, o -> MenuItem(o, on = i == now) { onPick(i) } }) }
    }
}
