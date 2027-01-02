package bench.screens

import bench.model.Units
import bench.parts.OpenRow
import bench.parts.MenuItem
import bench.parts.Menu
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.runtime.remember
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.getValue
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import bench.icons.Ico
import bench.icons.Icons
import bench.model.Actions
import bench.model.Has
import bench.model.Item
import bench.model.Mode
import bench.model.Page
import bench.model.PieceKind
import bench.model.Step
import bench.model.UiState
import bench.model.number
import bench.parts.Btn
import bench.parts.BtnKind
import bench.parts.Fix
import bench.parts.Hair
import bench.parts.IconBtn
import bench.parts.MainAction
import bench.parts.MainBusy
import bench.parts.Notice
import bench.parts.Num
import bench.parts.NumberField
import bench.parts.PanelHead
import bench.parts.SceneLines
import bench.parts.Section
import bench.parts.SelectionBar
import bench.parts.SizeTag
import bench.parts.StepField
import bench.parts.Swatch
import bench.parts.SwitchRow
import bench.parts.Tag
import bench.parts.Title
import bench.parts.Tone
import bench.parts.Tool
import bench.parts.Txt
import bench.parts.lessonTarget
import bench.parts.mark
import bench.parts.numbers
import bench.parts.onScene
import bench.parts.press
import bench.parts.timeParts
import bench.platform.LocalPlatform
import bench.scene.Eye
import bench.scene.P3
import bench.scene.ScenePart
import bench.scene.SceneSpec
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Frame
import bench.theme.Gap
import bench.theme.LocalLanes
import bench.theme.Side
import bench.theme.line

/** The size of something in the order width, depth, height. */
/** 105 × 52.5 × 26: a tenth of a millimeter only where there is one, none from a meter up. */
fun sizeText(p: P3): String {
    fun t(v: Float) = Units.short(v, if (v >= 999.95f) 0 else 1)
    return "${t(p.x)} × ${t(p.y)} × ${t(p.z)}"
}

/** Few tools in Easy, all of them in Pro, always in the same order. */
fun toolsFor(s: UiState): List<List<Tool>> {
    val on = s.selected != null
    fun t(id: String, name: String, icon: ImageVector, need: Boolean = true) = Tool(id, name, icon, on || !need)
    val add = listOf(t("add", "Add", Icons.Plus, false))
    val move = t("move", "Move", Icons.Move)
    val place = listOf(t("turn", "Turn", Icons.Turn), t("size", "Size", Icons.Size), t("layflat", "Lay flat", Icons.Layflat), t("copies", "Copies", Icons.Copies))
    val arrange = t("arrange", "Arrange", Icons.Arrange, false)
    val text = t("text", "Text", Icons.Text)
    val change = listOf(t("cut", "Cut", Icons.Cut), t("paintsupports", "Supports", Icons.Supports), t("paintseam", "Seam", Icons.Seam))
    val tip = t("tip", "Tip over", Icons.Steps); val colors = if (Has.Colors in s.has) listOf(t("colors", "Colors", Icons.Brush, false)) else emptyList()
    val mirror = t("mirror", "Mirror", Icons.Mirror)
    val split = t("split", "Split", Icons.Split)
    return when (s.mode) {
        Mode.Easy -> listOf(add, listOf(place[0], tip) + place.drop(1), colors + arrange)
        Mode.Intermediate -> listOf(add, listOf(move) + place + mirror, change + colors + text + split, listOf(arrange))
        Mode.Pro -> listOf(
            add, listOf(move) + place + mirror, change + colors + listOf(t("paintcolor", "Color", Icons.Brush), t("heights", "Layers", Icons.Layers), t("measure", "Measure", Icons.Measure)),
            listOf(t("modifier", "Modifier", Icons.Modifier), t("combine", "Combine", Icons.Combine), t("split", "Split", Icons.Split), text, t("fuzzy", "Fuzzy", Icons.Fuzzy), t("paintironing", "Ironing", Icons.Surface), t("assemble", "Assemble", Icons.Package), arrange))
    }
}

/** The models of the plate as the 3D view draws them. */
fun sceneParts(s: UiState): List<ScenePart> = s.items.filter { it.shown }.flatMap { i -> (listOf(i.x to i.y) + i.more).map { ScenePart(i.shape, it.first, it.second, 0f, i.turn, i.color, i.selected && s.step == Step.Model, i.blocked, i.supports) } }

/** The eye a page starts with: the whole plate, seen from the front left. */
fun plateEye(s: UiState, dist: Float = 640f, target: P3 = P3(s.printer.size.x / 2, s.printer.size.y / 2 - 4f, 16f), azimuth: Float = -28f, elevation: Float = 31f) = s.eye ?: Eye(target, dist, azimuth, elevation)

/** Small windows show the part itself, not the whole plate. */
fun partEye(s: UiState): Eye { val i = s.selected ?: s.items.firstOrNull() ?: return plateEye(s); return s.eye ?: Eye(P3(i.x + 6f, i.y, i.size.z * 0.42f), 400f, -28f, 26f) }

/** What the new screens do not have yet is one press away. */
fun classicFoot(s: UiState) = if (Has.Classic in s.has) listOf(Tool("classic", "More tools", Icons.Gear)) else emptyList()

/** The one main action of the path, whatever step one is on. */
@Composable
fun MainFor(s: UiState, a: Actions, modifier: Modifier) {
    // what the finished file says keeps nobody from looking at it or from slicing again
    val bad = s.notices.any { it.tone == Tone.Bad && !it.ofFile } || s.easy.items.any { it.tone == Tone.Bad && !it.id.startsWith("file:") }
    val m = modifier.lessonTarget("main")
    val ready = s.sliced != null && !s.stale && !s.opened
    when {
        s.slicing != null -> MainBusy("Slicing", s.slicing, a::stop, m)
        s.step == Step.Print && s.running != null -> MainAction(if (s.running.paused) "Continue" else "Pause", a::main, m, if (s.running.paused) Icons.Play else Icons.Pause)
        s.step == Step.Print && !s.connected -> when {
            s.sendsTo != null -> MainAction("Send to ${s.sendsTo}", a::main, m, Icons.Upload, enabled = ready)
            s.ownPrinter != null -> MainAction("Print", a::main, m, Icons.Printer, numbers(s.ownPrinter to "").takeIf { s.ownPrinter.length <= 14 }, enabled = ready)
            else -> MainAction("Save print file", a::main, m, Icons.Save, enabled = ready)
        }
        s.step == Step.Print -> MainAction("Start print", a::main, m, Icons.Play, s.sliced?.let { numbers(*timeParts(it.minutes), quiet = Bench.colors.onMain) }, enabled = s.sliced != null && s.printer.ready == bench.model.Ready.Ready)
        s.step == Step.Preview && ready -> MainAction("Print", a::main, m, Icons.Printer, numbers(s.printer.name to "").takeIf { s.printer.name.length <= 14 })
        s.items.isEmpty() -> MainAction("Open a file", a::open, m, Icons.Folder)
        s.sliced != null && ready && !bad -> MainAction("Preview", a::main, m, Icons.Preview, numbers(*timeParts(s.sliced.minutes), quiet = Bench.colors.onMain))
        else -> MainAction("Slice plate", a::main, m, Icons.Slice, enabled = !bad, end = if (bad) numbers("1" to "problem", quiet = Bench.colors.inkOff) else null)
    }
}

@Composable
fun ModelStep(s: UiState, a: Actions) {
    if (s.items.isEmpty()) return Begin(s, a)
    val sel = s.selected
    Stage(
        s, a, toolsFor(s), { free, _ -> SceneSpec(plateEye(s), free, sceneParts(s), s.printer.size.x to s.printer.size.y, corner = s.corner, count = s.count) }, { MainFor(s, a, it) }, foot = classicFoot(s),
        sheetPart = if (s.notices.isNotEmpty()) 0.46f else 0.34f,
        over = { spec, _ -> if (sel != null) SelectedMarks(s, a, sel, spec) },
        panel = { PlatePanel(s, a) },
    )
}

/** What lies on the selected model: its sizes, the tool in use, and the small bar with what one does most. */
@Composable
fun BoxScope.SelectedMarks(s: UiState, a: Actions, sel: Item, spec: SceneSpec) {
    val cam = spec.camera
    val z = sel.size
    val lo = s.box?.first ?: P3(sel.x + sel.lo.x, sel.y + sel.lo.y, 0f); val hi = s.box?.second ?: (lo + z)
    val c = Bench.colors
    val own = LocalPlatform.current.scene.handles   // the 3D view has handles of its own for the open tool
    // sizes on a part that is small on the screen would hide it: then the bar says them
    val little = cam.around(lo, hi).width < with(LocalDensity.current) { 170.dp.toPx() }
    if (little && s.tool != "turn" || own && s.tool != null && s.tool != "size") { }
    else if (s.tool == "turn") {
        val mid = P3((lo.x + hi.x) / 2, (lo.y + hi.y) / 2, 0.5f); val r = maxOf(z.x, z.y) * 0.68f; val now = (sel.turn - 90f) * 0.0174533f
        SceneLines(cam) { ring(mid, r); degrees(mid, r); line(mid, on(mid, r, -1.5708f, 'z'), c.sceneSize, 1.25f, true); line(mid, on(mid, r, now, 'z'), c.sceneSelect, 2f); dot(on(mid, r, now, 'z'), true, 13f) }
        SizeTag(number(sel.turn, 0), "°", "Turned around Z", { a.tool("turn") }, Modifier.onScene(cam.at(mid.x, mid.y - r, 0f) + Offset(0f, 40f), room = spec.free), true)
    } else {
        val out = 9f
        SceneLines(cam) {
            size(P3(lo.x, lo.y - out, 0f), P3(hi.x, lo.y - out, 0f), P3(lo.x, lo.y, 0f), P3(hi.x, lo.y, 0f))
            size(P3(hi.x + out, lo.y, 0f), P3(hi.x + out, hi.y, 0f), P3(hi.x, lo.y, 0f), P3(hi.x, hi.y, 0f))
            size(P3(lo.x - out, lo.y, 0f), P3(lo.x - out, lo.y, hi.z), P3(lo.x, lo.y, 0f), P3(lo.x, lo.y, hi.z))
        }
        SizeTag(Units.show(z.x), Units.name, "Width", { a.tool("size") }, Modifier.onScene(cam.at((lo.x + hi.x) / 2, lo.y - out, 0f), room = spec.free))
        SizeTag(Units.show(z.y), Units.name, "Depth", { a.tool("size") }, Modifier.onScene(cam.at(hi.x + out, (lo.y + hi.y) / 2, 0f), room = spec.free))
        SizeTag(Units.show(z.z), Units.name, "Height", { a.tool("size") }, Modifier.onScene(cam.at(lo.x - out, lo.y, hi.z * 0.55f), 0.9f, 0.5f, room = spec.free))
    }
    val box = cam.around(lo, hi)
    val edit = Tool("edit", "Edit this part", Icons.Pencil); val trash = Tool("trash", "Remove", Icons.Trash)
    val actions = if (s.mode == Mode.Easy) listOf(edit, trash).filter { it !== edit || Has.Design in s.has } else listOf(edit, Tool("copy", "Copy", Icons.Copies), Tool("hide", "Hide", Icons.Eye), trash).filter { it !== edit || Has.Design in s.has }
    if (own && s.tool != null) return
    SelectionBar(if (s.items.count { it.selected } > 1) "${s.items.count { it.selected }} parts" else sel.name, if (little) "${sizeText(z)} ${Units.name}" else null, actions, { a.item(sel.id, it) }, Modifier.onScene(Offset(box.center.x, (box.top + cam.at((lo.x + hi.x) / 2, (lo.y + hi.y) / 2, hi.z).y) / 2 - box.height * 0.03f), 0.5f, 1f, room = spec.free).lessonTarget("selection"))
}

// ---- the panel: what lies on the plate ---------------------------------------------------------------------------------

@Composable
fun ColumnScope.PlatePanel(s: UiState, a: Actions) {
    val c = Bench.colors
    val n = s.items.sumOf { it.copies }
    PanelHead("On the plate", Modifier.line(c.line, Side.Bottom), "$n ${if (n == 1) "part" else "parts"}") {
        PlatePick(s, a)
        IconBtn(Icons.Plus, "Add a model", a::open)
    }
    Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
        Notices(s, a)
        if (s.tool in listOf("turn", "size", "move", "copies", "layflat", "mirror")) { ToolValues(s, a); Hair(Modifier.padding(top = Gap.m)) }
        for (i in s.items) ItemRow(s, a, i)
        if (s.mode == Mode.Easy) { if (s.easy.uses.isEmpty()) Checks(s) else ReadyBox(s, a) } else if (s.tool == null) { Section("Placement", Modifier.padding(start = Gap.l, top = Gap.l, bottom = Gap.xs)); ToolValues(s, a) }
        OwnSettings(s, a)
        Spacer(Modifier.height(Gap.m))
    }
}

/** Which plate is worked on. With one plate only Pro speaks of it. */
@Composable
fun PlatePick(s: UiState, a: Actions) {
    if (s.mode != Mode.Pro && s.plates < 2) return
    var open by remember { mutableStateOf(false) }
    Box {
        Btn("Plate ${s.plate + 1} of ${s.plates}", { open = true }, kind = BtnKind.Quiet, end = Icons.Down)
        Menu(open, { open = false }, List(s.plates) { k -> MenuItem("Plate ${k + 1}", on = k == s.plate) { a.plate(k) } } + listOfNotNull(MenuItem.LINE, MenuItem("Add a plate", Icons.Plus) { a.tool("plate+") }, if (s.plates > 1) MenuItem("Remove this plate", Icons.Trash) { a.tool("plate-") } else null))
    }
}

/** The parts, and for the chosen one the way to values of its own. */
@Composable
fun PartRows(s: UiState, a: Actions) {
    for (i in s.items) ItemRow(s, a, i)
    OwnSettings(s, a)
}

@Composable
private fun OwnSettings(s: UiState, a: Actions) {
    val x = s.selected ?: return
    if (s.mode == Mode.Pro && s.tool == null && s.scopes.isNotEmpty()) OpenRow("Own settings", { a.scope(x.parts.firstOrNull { it.selected }?.let { "${x.id}/${it.id}" } ?: x.id) }, Modifier, if (x.ownSettings == 0) "Printed like everything else" else "${x.ownSettings} values differ from the rest", { Ico(Icons.Gear, color = Bench.colors.ink2) }, min = 52.dp)
}

/** One notice with its ways out. */
@Composable
fun NoticeLine(x: bench.model.NoticeInfo, a: Actions, modifier: Modifier = Modifier.padding(horizontal = Gap.m).padding(top = Gap.m)) = Notice(x.tone, x.title, modifier.lessonTarget("notice"), x.text, x.fixes.map { f -> Fix(f.text, f.main, f.icon) { a.fix(f.id) } }, onShow = x.show?.let { { a.fix(it) } })

/** What the engine or the printer has to say about the job, with the way out. */
@Composable
fun Notices(s: UiState, a: Actions) {
    for (x in s.notices) NoticeLine(x, a)
    if (s.notices.isNotEmpty()) Spacer(Modifier.height(Gap.m))
}

@Composable
private fun ItemRow(s: UiState, a: Actions, i: Item) {
    val c = Bench.colors
    val tree = s.mode == Mode.Pro
    Column(Modifier.fillMaxWidth().line(c.line, Side.Bottom)) {
        Row(
            Modifier.fillMaxWidth().press({ a.select(i.id) }, selected = i.selected, fill = if (i.selected) c.mainSoft else Color.Transparent, shape = RectangleShape).mark(i.selected, c.signal, Side.Start, 3.dp)
                .heightIn(min = if (tree) 48.dp else 56.dp).padding(start = Gap.l, end = Gap.xs),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f).padding(vertical = 6.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Txt(i.name, Modifier.weight(1f, fill = false), Bench.type.strong, if (i.shown) c.ink else c.ink3, 1)
                    if (i.problem != null) { Spacer(Modifier.width(6.dp)); Ico(Icons.Warn, size = 16.dp, color = c.warn, label = i.problem) }
                }
                Txt(numbers(sizeText(i.size) to Units.name), style = Bench.type.note, color = c.ink2, lines = 1)
            }
            if (i.ownSettings > 0) { Tag("${i.ownSettings} own", signal = true); Spacer(Modifier.width(Gap.s)) }
            if (i.copies > 1) { Num("${i.copies}", "×", style = Bench.type.strong); Spacer(Modifier.width(Gap.s)) }
            if (s.mode != Mode.Easy) { Swatch(i.color ?: s.material.color, size = 18.dp); IconBtn(if (i.shown) Icons.Eye else Icons.Hidden, if (i.shown) "Hide ${i.name}" else "Show ${i.name}", { a.item(i.id, "hide") }, color = c.ink3); if (tree && Has.Classic in s.has) MoreOf(i.name) { x, y -> a.item(i.id, "menu ${x.toInt()} ${y.toInt()}") } }
            else IconBtn(Icons.Trash, "Remove ${i.name}", { a.item(i.id, "trash") }, color = c.ink3)
        }
        if (tree) for (p in i.parts) Row(
            Modifier.fillMaxWidth().press({ a.select(i.id, p.id) }, selected = p.selected, fill = if (p.selected) c.mainSoft else Color.Transparent, shape = RectangleShape).mark(p.selected, c.signal, Side.Start, 3.dp).heightIn(min = 48.dp).padding(start = 34.dp, end = Gap.l),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            val (icon, tint) = when (p.kind) { PieceKind.Solid -> Icons.Box to c.ink2; PieceKind.Modifier -> Icons.Modifier to c.sceneModifier; PieceKind.Negative -> Icons.Subtract to c.ink3; PieceKind.SupportsHere -> Icons.Supports to c.sceneSupportMark; PieceKind.NoSupports -> Icons.Supports to c.bad; PieceKind.Text -> Icons.Text to c.ink2 }
            Ico(icon, size = 18.dp, color = tint); Spacer(Modifier.width(10.dp))
            Txt(p.name, Modifier.weight(1f), Bench.type.body, lines = 1)
            if (p.ownSettings > 0) Tag("${p.ownSettings} own", signal = true)
        }
    }
}

/** Everything else one can do with a part: the menu opens at the button. */
@Composable
private fun MoreOf(name: String, open: (Float, Float) -> Unit) {
    var at by remember { mutableStateOf(androidx.compose.ui.geometry.Offset.Zero) }
    IconBtn(Icons.More, "More for $name", { open(at.x, at.y) }, Modifier.onGloballyPositioned { at = it.localToRoot(androidx.compose.ui.geometry.Offset(0f, it.size.height.toFloat())) }, color = Bench.colors.ink3)
}

/** Easy: is it fit to print? Three questions, answered in a line each. */
@Composable
fun Checks(s: UiState) {
    if (s.checks.isEmpty()) return
    val c = Bench.colors
    Section("Checked", Modifier.padding(start = Gap.l, top = Gap.l, bottom = Gap.xs))
    for ((good, name, note) in s.checks) Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(horizontal = Gap.l), verticalAlignment = Alignment.CenterVertically) {
        Ico(if (good) Icons.Check else Icons.Warn, size = 20.dp, color = if (good) c.good else c.warn, label = if (good) "Good" else "Note"); Spacer(Modifier.width(Gap.m))
        Column { Txt(name, style = Bench.type.strong); Txt(note, style = Bench.type.note, color = c.ink2) }
    }
}

/** Numbers of the open tool, or of the placement as a whole. */
@Composable
fun ToolValues(s: UiState, a: Actions) {
    val i = s.selected ?: return
    val c = Bench.colors
    @Composable fun row(name: String, unit: String, v: List<String>) = Row(Modifier.fillMaxWidth().padding(horizontal = Gap.l), Arrangement.spacedBy(6.dp), Alignment.CenterVertically) {
        Txt(name, Modifier.width(42.dp), Bench.type.note, c.ink2, 1)
        v.forEachIndexed { k, x -> NumberField(x, unit, "$name ${"XYZ"[k]}", { t -> (if (unit == Units.name) Units.read(t) else t.toDoubleOrNull())?.let { a.item(i.id, "$name ${"XYZ"[k]} $it"); true } ?: false }, Modifier.weight(1f), if (unit == Units.name) { up -> val now = listOf(if (name == "Size") i.size.x else i.x, if (name == "Size") i.size.y else i.y, if (name == "Size") i.size.z else i.z)[k]; a.item(i.id, "$name ${"XYZ"[k]} ${Units.next(now.toDouble(), 1.0, up)}") } else null, width = null, free = unit == "in") }
    }
    Row(Modifier.fillMaxWidth().padding(horizontal = Gap.l).padding(top = Gap.xs), Arrangement.spacedBy(6.dp), Alignment.CenterVertically) { if (s.tool == "copies" || s.tool == "layflat" || s.tool == "mirror") return@Row; UnitKey(a, Modifier.width(42.dp)); for (x in listOf("X" to c.axisX, "Y" to c.axisY, "Z" to c.axisZ)) Txt(x.first, Modifier.weight(1f), Bench.type.small, c.ink3, 1, TextAlign.Center) }
    if (s.tool == null || s.tool == "move") row("Place", Units.name, listOf(Units.show(i.x), Units.show(i.y), Units.show(i.z)))
    if (s.tool == null || s.tool == "size") row("Size", Units.name, listOf(Units.show(i.size.x), Units.show(i.size.y), Units.show(i.size.z)))
    if (s.tool == "size") row("Scale", "%", listOf(number(i.scale.x, 1), number(i.scale.y, 1), number(i.scale.z, 1)))
    if (s.tool == null || s.tool == "turn") row("Turn", "°", listOf(number(i.tilt.first, 0), number(i.tilt.second, 0), number(i.turn, 0)))
    if (s.tool == "size") SwitchRow("Keep the proportions", s.keepProportions, { a.option("uniform", it) })
    if (s.tool == "copies") Row(Modifier.fillMaxWidth().padding(horizontal = Gap.l), verticalAlignment = Alignment.CenterVertically) { Txt("Copies on the plate", Modifier.weight(1f), Bench.type.strong); StepField("${i.copies}", "", "Copies", { up -> a.item(i.id, if (up) "copy" else "fewer") }, { true }, width = 150.dp) }
    if (s.tool == "layflat") Txt("Tap the face that is to lie on the plate.", Modifier.padding(horizontal = Gap.l), color = c.ink2)
    if (s.tool == "mirror") Column(Modifier.padding(horizontal = Gap.l, vertical = Gap.xs), verticalArrangement = Arrangement.spacedBy(Gap.s)) { for ((axis, name) in listOf("x" to "Left and right (X)", "y" to "Front and back (Y)", "z" to "Top and bottom (Z)")) Btn(name, { a.item(i.id, "mirror $axis") }, Modifier.fillMaxWidth()) }
    if (s.tool == "turn") Row(Modifier.padding(horizontal = Gap.l, vertical = Gap.xs), Arrangement.spacedBy(Gap.s)) { Btn("−45°", { a.item(i.id, "turn -45") }); Btn("+45°", { a.item(i.id, "turn 45") }); Btn("Lay flat", { a.tool("layflat") }, icon = Icons.Layflat) }
}

/** where sizes are typed: the unit itself is the key that changes it */
@Composable
private fun UnitKey(a: Actions, modifier: Modifier) = Box(modifier.press({ a.option("inches", !Units.inches) }, label = if (Units.inches) "Sizes in inches. Change to mm" else "Sizes in mm. Change to inches", fill = Bench.colors.field, edge = Bench.colors.edge).height(36.dp), Alignment.Center) {
    Txt(Units.name, style = Bench.type.strong, lines = 1)
}

// ---- nothing on the plate yet ------------------------------------------------------------------------------------------

/** Three ways to begin. Nothing else competes with them. */
@Composable
private fun Begin(s: UiState, a: Actions) = Stage(
    s, a, emptyList(), { free, _ -> SceneSpec(plateEye(s, 690f), free, emptyList(), s.printer.size.x to s.printer.size.y, corner = s.corner, count = s.count) }, { MainFor(s, a, it) }, panel = null,
    over = { _, room -> Box(Modifier.at(room.left, room.top).width(room.width).height(room.height).padding(Gap.m), Alignment.Center) { BeginCard(s, a) } },
)

@Composable
private fun BeginCard(s: UiState, a: Actions) {
    val lanes = LocalLanes.current
    val c = Bench.colors
    val wide = lanes.frame == Frame.Wide || lanes.frame == Frame.Low
    val low = lanes.frame == Frame.Low
    Column(Modifier.widthIn(max = 760.dp).verticalScroll(rememberScrollState())) {
        if (!low) { Title("What do you want to print?", style = Bench.type.read); Spacer(Modifier.height(Gap.l)) }
        class Way(val icon: ImageVector, val name: String, val note: String, val act: () -> Unit)
        val ways = listOfNotNull(Way(Icons.Folder, "Open a file", "STL, 3MF, STEP, OBJ", a::open), s.shelf?.let { (objects, guides) -> Way(Icons.Learn, "Useful objects and examples", "$objects to print or change, $guides guides", { a.fix("examples-objects") }) }, Way(Icons.Globe, "Find a model", "Five model sites", { a.page(Page.Sites) }), Way(Icons.Sketch, "Design a part", "Shapes, sketches, drawings", { a.page(Page.Design) })).filter { (it.name != "Design a part" || Has.Design in s.has) && (it.name != "Find a model" || Has.Sites in s.has) }
        if (wide) Row(Modifier.fillMaxWidth().height(androidx.compose.foundation.layout.IntrinsicSize.Max), Arrangement.spacedBy(Gap.m)) {
            for (w in ways) Column(Modifier.weight(1f).fillMaxHeight().press(w.act, fill = c.panel, edge = c.edge).heightIn(min = if (low) 112.dp else 136.dp).padding(Gap.l), Arrangement.SpaceBetween) {
                Ico(w.icon, size = 28.dp); Column(Modifier.padding(top = Gap.l)) { Txt(w.name, style = Bench.type.title); Txt(w.note, Modifier.padding(top = 2.dp), Bench.type.note, c.ink2) }
            }
        } else Column(verticalArrangement = Arrangement.spacedBy(Gap.s)) {
            for (w in ways) Row(Modifier.fillMaxWidth().press(w.act, fill = c.panel, edge = c.edge).heightIn(min = 72.dp).padding(Gap.l), verticalAlignment = Alignment.CenterVertically) {
                Ico(w.icon, size = 28.dp); Spacer(Modifier.width(Gap.l)); Column { Txt(w.name, style = Bench.type.title); Txt(w.note, style = Bench.type.note, color = c.ink2) }
            }
        }
        if (s.recents.isNotEmpty() && !low) {
            Section("Recent", Modifier.padding(top = Gap.xl, bottom = Gap.s))
            Column(Modifier.border(Bench.outline, c.line, Corner.control)) {
                s.recents.take(if (wide) 4 else 3).forEachIndexed { k, r ->
                    Row(Modifier.fillMaxWidth().then(if (k > 0) Modifier.line(c.line, Side.Top) else Modifier).press({ a.open() }, fill = c.panel, shape = RectangleShape).heightIn(min = 48.dp).padding(horizontal = Gap.l), verticalAlignment = Alignment.CenterVertically) {
                        Txt(r.name, Modifier.weight(1f), Bench.type.strong, lines = 1); if (wide) Txt(r.detail, Modifier.weight(1f), Bench.type.note, c.ink2, 1); Txt(r.whenText, style = Bench.type.note, color = c.ink3, lines = 1)
                    }
                }
            }
        }
    }
}
