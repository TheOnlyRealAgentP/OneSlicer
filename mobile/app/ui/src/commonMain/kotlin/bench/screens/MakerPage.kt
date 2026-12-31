package bench.screens

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.drag
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import bench.icons.Icons
import bench.model.Actions
import bench.model.MakeField
import bench.model.MakePicture
import bench.model.MakeState
import bench.model.Mode
import bench.model.UiState
import bench.parts.Btn
import bench.parts.BtnKind
import bench.parts.MainAction
import bench.parts.Marks
import bench.parts.NumberField
import bench.parts.PanelHead
import bench.parts.Scale
import bench.parts.Section
import bench.parts.Segments
import bench.parts.SwitchRow
import bench.parts.TextField
import bench.parts.Tool
import bench.parts.Txt
import bench.parts.floating
import bench.parts.lessonTarget
import bench.parts.overKeys
import bench.parts.press
import bench.scene.Eye
import bench.scene.P3
import bench.scene.SceneLook
import bench.scene.SceneSpec
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Gap
import bench.theme.Side
import bench.theme.line
import kotlin.math.abs

private val PICTURE = listOf(listOf(Tool("picture", "Picture", Icons.Camera)), listOf(Tool("left", "Turn left", Icons.Undo), Tool("right", "Turn right", Icons.Redo), Tool("mirror", "Mirror", Icons.Mirror)))
private val LOOK = listOf(Tool("fit", "Fit", Icons.Fit))
/** colors that filaments are sold in */
private val COLORS = listOf("#FFFFFF", "#101010", "#8A8F98", "#D02020", "#F08020", "#F5C518", "#2E9E4F", "#1F6FD0", "#7A3FB0", "#8B5A2B", "#E88BB0", "#D8C8A0")

/** A maker: what it makes stands in the 3D view and follows every change; "Print this" puts it on the plate. */
@Composable
fun MakerPage(s: UiState, m: MakeState, a: Actions) {
    Stage(
        s, a, (if (m.takesPicture) (if (m.picture != null) PICTURE else PICTURE.take(1)) else emptyList()) + listOf(if (m.light != null) LOOK + Tool("light", "Backlight", Icons.Bulb) else LOOK),
        { free, _ -> SceneSpec(s.eye ?: Eye(P3(0f, 0f, 10f), 160f, -30f, 30f), free, plate = 0f to 0f, numbers = false, look = SceneLook.Design) },
        { MainAction("Print this", { a.make("print") }, it.lessonTarget("main"), Icons.Onplate, enabled = m.ready && m.working == null) },
        active = if (m.light == true) "light" else null, onTool = { a.make(it) }, sheetPart = 0.5f,
        over = { _, room ->
            Box(Modifier.at(room.left, room.top).width(room.width)) {
                val say = m.working ?: m.wrong
                if (m.takesPicture && m.picture == null) Column(Modifier.align(Alignment.TopCenter).padding(top = Gap.xl).widthIn(max = 420.dp).floating(Bench.colors.edge, raised = true).padding(Gap.l), Arrangement.spacedBy(Gap.m), Alignment.CenterHorizontally) {
                    Txt(m.line, style = Bench.type.strong)
                    Btn("Choose a picture", { a.make("picture") }, icon = Icons.Camera)
                    Txt("JPG, PNG or WebP. It stays on this device.", style = Bench.type.note, color = Bench.colors.ink2)
                    Btn("Try it with a sample picture", { a.make("sample") }, kind = BtnKind.Quiet)
                } else if (say != null) Row(Modifier.align(Alignment.TopCenter).padding(top = Gap.m, start = Gap.m, end = Gap.m).widthIn(max = 460.dp).floating(Bench.colors.edge, raised = true).padding(horizontal = Gap.l, vertical = Gap.m)) { Txt(say, style = Bench.type.strong) }
            }
        },
        panel = { MakerPanel(s, m, a) },
    )
}

@Composable
private fun ColumnScope.MakerPanel(s: UiState, m: MakeState, a: Actions) {
    val c = Bench.colors
    PanelHead(m.name, Modifier.line(c.line, Side.Bottom)) { Btn("Close", { a.make("close") }, icon = Icons.Close, kind = BtnKind.Quiet) }
    Column(Modifier.weight(1f).overKeys().verticalScroll(rememberScrollState())) {
        m.picture?.let { p -> Box(Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.m)) { Crop(p) { a.make("crop", it) } } }
        if (m.secrets) Txt("What you type is only in the code itself. It is not kept, and it is in no log.", Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.m), Bench.type.note, c.ink2)
        var section = ""
        for (f in m.fields) {
            if (f.more && s.mode == Mode.Easy) continue
            if (f.section != section) { section = f.section; Section(f.section, Modifier.padding(start = Gap.l, top = Gap.m, bottom = Gap.xs)) }
            key(m.id, f.key) { Field(f) { a.make("set", "${f.key}=$it") } }
        }
        Section("What you get", Modifier.padding(start = Gap.l, top = Gap.m, bottom = Gap.xs))
        Txt(listOfNotNull(m.size, m.grams?.let { "about ${if (it < 10) (it * 10).toInt() / 10.0 else it.toInt()} g" }).joinToString(", ").ifEmpty { "Nothing yet" }, Modifier.padding(horizontal = Gap.l), Bench.type.strong)
        for (n in m.notes) Txt(n, Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.xs), Bench.type.note, c.ink2)
        Spacer(Modifier.size(Gap.l))
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Field(f: MakeField, set: (String) -> Unit) {
    val c = Bench.colors
    val beside = Modifier.fillMaxWidth().heightIn(min = Bench.row).padding(horizontal = Gap.l)
    @Composable fun Name(modifier: Modifier = Modifier) = Column(modifier) { Txt(f.name, style = Bench.type.strong); f.note?.let { Txt(it, style = Bench.type.note, color = c.ink2) } }
    when (f.kind) {
        "size", "count" -> Row(beside, verticalAlignment = Alignment.CenterVertically) { Name(Modifier.weight(1f).padding(vertical = 4.dp).padding(end = Gap.m)); NumberField(f.value, f.unit, f.name, { set(it); true }, free = f.unit == "in") }
        "slider" -> {
            val from = f.min.toFloatOrNull() ?: 0f; val to = f.max.toFloatOrNull() ?: 100f
            var now by remember(f.value) { mutableStateOf(f.value.toFloatOrNull() ?: from) }
            Column(Modifier.padding(horizontal = Gap.l, vertical = 6.dp)) {
                Row { Name(Modifier.weight(1f)); Txt("${now.toInt()} ${f.unit}", style = Bench.type.strong) }
                Scale(now, Marks(from, to, (to - from) / 40f, 10) { "${it.toInt()}" }, { now = it; set(it.toInt().toString()) }, f.name, Modifier.padding(top = 4.dp))
            }
        }
        "choice" -> Column(Modifier.padding(horizontal = Gap.l, vertical = 6.dp)) {
            // one heading for a single choice is enough
            if (f.name != f.section) Name(Modifier.padding(bottom = 4.dp)) else f.note?.let { Txt(it, Modifier.padding(bottom = 4.dp), Bench.type.note, c.ink2) }
            val at = f.options.indexOfFirst { it.first == f.value }
            val rows = if (f.options.sumOf { it.second.length } > 34) f.options.chunked((f.options.size + 1) / 2) else listOf(f.options)
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) { for ((k, row) in rows.withIndex()) Segments(row.map { it.second }, if (at / row.size.coerceAtLeast(1) == k || rows.size == 1) at - k * rows[0].size else -1, { set(row[it].first) }, Modifier.fillMaxWidth(), even = false) }
        }
        "switch" -> SwitchRow(f.name, f.on, { set(if (it) "on" else "off") }, note = f.note)
        "text" -> Column(Modifier.padding(horizontal = Gap.l, vertical = 6.dp)) { Name(Modifier.padding(bottom = 4.dp)); TextField(f.value, f.name, { set(it); true }, Modifier.fillMaxWidth(), live = true, own = f.secret) }
        "color" -> Column(Modifier.padding(horizontal = Gap.l, vertical = 6.dp)) {
            Name(Modifier.padding(bottom = 4.dp))
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                for (x in (if (f.value in COLORS) COLORS else COLORS + f.value)) {
                    val on = x == f.value
                    Box(Modifier.size(40.dp).press({ set(x) }, role = Role.RadioButton, selected = on).semantics { contentDescription = "${f.name}: $x" }, Alignment.Center) {
                        Box(Modifier.size(if (on) 34.dp else 28.dp).background(Color(("FF" + x.drop(1)).toLong(16)), Corner.mark).border(if (on) 3.dp else 1.dp, if (on) c.signal else c.edge, Corner.mark))
                    }
                }
            }
        }
    }
}

/** The picture with the part that is used: its corners and sides are dragged, or the whole frame. */
@Composable
private fun Crop(p: MakePicture, onCrop: (String) -> Unit) {
    val c = Bench.colors
    var now by remember(p.crop) { mutableStateOf(p.crop) }
    val done by rememberUpdatedState(onCrop)
    // a very tall picture would push everything else out of sight
    val ratio = (p.w.toFloat() / p.h.coerceAtLeast(1)).coerceIn(0.2f, 8f)
    Box(Modifier.fillMaxWidth(), Alignment.Center) {
        Canvas(Modifier.widthIn(max = (260 * ratio).dp).fillMaxWidth().aspectRatio(ratio).background(c.field).semantics { contentDescription = "The picture, and the part of it that is used" }.pointerInput(p.w, p.h) {
            awaitEachGesture {
                val d = awaitFirstDown(); d.consume()
                val w = size.width.toFloat(); val h = size.height.toFloat(); val near = 28.dp.toPx()
                val (l, t, r, b) = now
                val x = d.position.x; val y = d.position.y
                // what was taken: sides by their number, or all of it; a corner is two sides
                val sides = buildSet {
                    if (y > t * h - near && y < b * h + near) { if (abs(x - l * w) < near && abs(x - l * w) <= abs(x - r * w)) add(0) else if (abs(x - r * w) < near) add(2) }
                    if (x > l * w - near && x < r * w + near) { if (abs(y - t * h) < near && abs(y - t * h) <= abs(y - b * h)) add(1) else if (abs(y - b * h) < near) add(3) }
                }
                val inside = x in l * w..r * w && y in t * h..b * h
                if (sides.isEmpty() && !inside) return@awaitEachGesture
                val from = now
                drag(d.id) { e ->
                    e.consume()
                    val dx = (e.position.x - x) / w; val dy = (e.position.y - y) / h
                    val n = from.toMutableList()
                    if (sides.isEmpty()) { val mx = dx.coerceIn(-from[0], 1f - from[2]); val my = dy.coerceIn(-from[1], 1f - from[3]); n[0] += mx; n[2] += mx; n[1] += my; n[3] += my }
                    else for (k in sides) when (k) { 0 -> n[0] = (from[0] + dx).coerceIn(0f, from[2] - 0.05f); 2 -> n[2] = (from[2] + dx).coerceIn(from[0] + 0.05f, 1f); 1 -> n[1] = (from[1] + dy).coerceIn(0f, from[3] - 0.05f); 3 -> n[3] = (from[3] + dy).coerceIn(from[1] + 0.05f, 1f) }
                    now = n
                }
                if (now != from) done(now.joinToString(" "))
            }
        }) {
            p.image?.let { drawImage(it, dstOffset = IntOffset.Zero, dstSize = IntSize(size.width.toInt(), size.height.toInt())) }
            val (l, t, r, b) = now; val w = size.width; val h = size.height; val dim = Color.Black.copy(alpha = 0.55f)
            drawRect(dim, Offset.Zero, Size(w, t * h)); drawRect(dim, Offset(0f, b * h), Size(w, h - b * h)); drawRect(dim, Offset(0f, t * h), Size(l * w, (b - t) * h)); drawRect(dim, Offset(r * w, t * h), Size(w - r * w, (b - t) * h))
            val pen = 1.5.dp.toPx(); val arm = 14.dp.toPx()
            drawRect(Color.White, Offset(l * w, t * h), Size((r - l) * w, (b - t) * h), style = Stroke(pen))
            for ((x, y, sx) in listOf(Triple(l * w, t * h, 1f), Triple(r * w, t * h, -1f), Triple(l * w, b * h, 1f), Triple(r * w, b * h, -1f))) { val sy = if (y == t * h) 1f else -1f
                drawLine(c.signal, Offset(x, y), Offset(x + sx * arm, y), pen * 2.4f); drawLine(c.signal, Offset(x, y), Offset(x, y + sy * arm), pen * 2.4f) }
        }
    }
}
