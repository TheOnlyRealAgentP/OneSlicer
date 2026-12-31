package bench.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.dp
import bench.icons.Ico
import bench.icons.Icons
import bench.model.Actions
import bench.model.DesignState
import bench.model.Mode
import bench.model.UiState
import bench.model.number
import bench.parts.Btn
import bench.parts.BtnKind
import bench.parts.Hair
import bench.parts.HistoryList
import bench.parts.IconBtn
import bench.parts.MainAction
import bench.parts.ModeSwitch
import bench.parts.NumberField
import bench.parts.NumberPad
import bench.parts.PanelHead
import bench.parts.Push
import bench.parts.SceneInk
import bench.parts.SceneLines
import bench.parts.Section
import bench.parts.Segments
import bench.parts.SelectionBar
import bench.parts.SizeTag
import bench.parts.Tag
import bench.parts.Tone
import bench.parts.Tool
import bench.parts.Txt
import bench.parts.floating
import bench.parts.lessonTarget
import bench.parts.numbers
import bench.parts.onScene
import bench.scene.Eye
import bench.scene.P3
import bench.scene.SceneLook
import bench.scene.ScenePart
import bench.scene.SceneSpec
import bench.theme.Bench
import bench.theme.Frame
import bench.theme.Gap
import bench.theme.LocalLanes
import bench.theme.Side
import bench.theme.line

private fun designTools(s: UiState): List<List<Tool>> {
    fun t(id: String, name: String, icon: ImageVector) = Tool(id, name, icon)
    val d = s.design
    return when {
        d?.sketch == true -> listOf(
            listOf(t("line", "Line", Icons.Sketch), t("rect", "Rectangle", Icons.Stop), t("circle", "Circle", Icons.Ball), t("arc", "Arc", Icons.Round)),
            listOf(t("trim", "Trim", Icons.Cut), t("offset", "Offset", Icons.Wall), t("mirror", "Mirror", Icons.Mirror)),
            listOf(t("dimension", "Dimension", Icons.Measure), t("parallel", "Parallel", Icons.Parallel), t("square", "Square to", Icons.Square), t("equal", "Equal", Icons.Equal), t("touch", "Same center", Icons.Touch), t("tangent", "Tangent", Icons.Tangent), t("symmetry", "Symmetric", Icons.Symmetry)))
        s.mode == Mode.Easy -> listOf(
            listOf(t("box", "Box", Icons.Box), t("cylinder", "Cylinder", Icons.Cylinder), t("sphere", "Sphere", Icons.Ball), t("cone", "Cone", Icons.Cone), t("tube", "Tube", Icons.Tube), t("wedge", "Wedge", Icons.Wedge), t("text", "Text", Icons.Text)),
            listOf(t("hole", "Hole", Icons.Hole), t("round", "Round", Icons.Round)), listOf(t("parts", "Parts", Icons.Package)))
        s.mode == Mode.Intermediate -> listOf(
            listOf(t("sketch", "Sketch", Icons.Sketch), t("pull", "Pull", Icons.Pull), t("box", "Shape", Icons.Box)), listOf(t("hole", "Hole", Icons.Hole), t("round", "Round", Icons.Round), t("chamfer", "Chamfer", Icons.Chamfer), t("text", "Text", Icons.Text)),
            listOf(t("pattern", "Pattern", Icons.Pattern), t("mirror", "Mirror", Icons.Mirror), t("combine", "Combine", Icons.Combine)), listOf(t("measure", "Measure", Icons.Measure)))
        else -> listOf(
            listOf(t("sketch", "Sketch", Icons.Sketch), t("pull", "Extrude", Icons.Pull), t("revolve", "Revolve", Icons.Turn), t("box", "Shape", Icons.Box)),
            listOf(t("hole", "Hole", Icons.Hole), t("round", "Fillet", Icons.Round), t("chamfer", "Chamfer", Icons.Chamfer), t("thread", "Thread", Icons.Thread)),
            listOf(t("pattern", "Pattern", Icons.Pattern), t("mirror", "Mirror", Icons.Mirror), t("combine", "Combine", Icons.Combine), t("cut", "Split", Icons.Cut)), listOf(t("measure", "Measure", Icons.Measure), t("sheet", "Drawing", Icons.Drawing)))
    }
}

/** Designing a part. It stands on the same stage as the path: "Print this" puts it on the plate, "Edit" there comes back. */
@Composable
fun DesignPage(s: UiState, a: Actions) {
    val d = s.design ?: return
    Stage(
        s, a, designTools(s),
        { free, _ -> SceneSpec(s.eye ?: if (d.sketch) Eye(P3(0f, 0f, 8f), 215f, -14f, 56f) else Eye(P3(0f, 0f, 14f), 245f, -28f, 30f), free, listOf(ScenePart(d.shape, 0f, 0f)), 0f to 0f, false, look = SceneLook.Design) },
        { MainAction(if (d.sketch) "Finish the sketch" else "Print this", { if (d.sketch) a.design("finish") else a.answer("print") }, it.lessonTarget("main"), if (d.sketch) Icons.Check else Icons.Onplate, if (d.sketch) numbers("${d.free}" to if (d.free == 1) "size is missing" else "sizes are missing", quiet = Bench.colors.onMain).takeIf { d.free > 0 } else null) },
        active = d.tool, onTool = { a.design("tool", it) }, sheetPart = if (s.mode == Mode.Pro) 0.40f else 0.36f,
        over = { spec, room -> if (d.sketch) SketchMarks(d, a, spec) else ShapeMarks(s, d, a, spec, room) },
        panel = { if (s.mode == Mode.Pro) HistoryPanel(s, d, a) else ShapePanel(s, d, a) },
    )
}

// ---- shapes: Easy and Intermediate -------------------------------------------------------------------------------------------

private const val BX = 14f   // the round boss: middle, radius, height
private const val BR = 15f
private const val BZ = 28f

/** The boss is selected: its sizes stand on it, the handles pull it, thin lines show what it is lined up with. */
@Composable
private fun BoxScope.ShapeMarks(s: UiState, d: DesignState, a: Actions, spec: SceneSpec, room: FreeRoom) {
    val cam = spec.camera; val c = Bench.colors
    SceneLines(cam) {
        centerLines()
        ring(P3(BX, 0f, BZ), BR); ring(P3(BX, 0f, 12f), BR, width = 1.5f)
        // it sits in the middle of the plate's depth: the guide says so
        line(P3(-46f, 0f, 12.1f), P3(46f, 0f, 12.1f), c.sceneSelect, 1f, true, false)
        size(P3(BX, -31f, 12f), P3(40f, -31f, 12f), P3(BX, 0f, 12f), P3(40f, -25f, 12f))
        handle(P3(BX, 0f, BZ + 1f), P3(0f, 0f, 1f), 11f, on = d.sizeOpen == "Height")
        handle(P3(BX - BR - 0.6f, 0f, BZ), P3(-1f, 0f, 0f), 9f)
        size(P3(50f, 0f, 0f), P3(50f, 0f, BZ), P3(40f, 0f, 0f), P3(BX + BR, 0f, BZ))
    }
    SizeTag(number(BZ, 1), "mm", "Height", { a.design("size", "Height") }, Modifier.onScene(cam.at(50f, 0f, BZ * 0.5f), 0.25f, 0.5f).lessonTarget("height"), d.sizeOpen == "Height")
    SizeTag(number(BR * 2, 1), "mm", "Diameter", { a.design("size", "Diameter") }, Modifier.onScene(cam.at(BX - BR - 15f, 0f, BZ), 1f, 0.5f), d.sizeOpen == "Diameter", "Ø")
    SizeTag(number(40f - BX, 1), "mm", "Distance to the edge", { a.design("size", "Distance") }, Modifier.onScene(cam.at((BX + 40f) / 2, -31f, 12f)))
    val top = cam.at(BX, 0f, BZ + 12f)
    if (d.sizeOpen == null) SelectionBar("Cylinder", null, listOf(Tool("hole", "Make it a hole", Icons.Hole), Tool("round", "Round edges (fillet)", Icons.Round), Tool("copy", "Copy", Icons.Copies), Tool("trash", "Remove", Icons.Trash)), { a.design(it) }, Modifier.onScene(top + Offset(0f, -30f), 0.5f, 1f))
    else {
        val roomy = room.width > 560.dp
        NumberPad(d.typed, "mm", d.sizeOpen, { a.design("key", it) }, { a.design("set") }, if (roomy) Modifier.onScene(cam.at(-46f, 0f, BZ), 1f, 0.5f) else Modifier.align(Alignment.Center), "was ${number(BZ, 1)}")
    }
}

/** Center marks of round holes, as on a drawing. */
private fun SceneInk.centerLines() {
    val ink = c.sceneSize.copy(alpha = 0.85f)
    for (x in listOf(-33f, 33f)) for (y in listOf(-18f, 18f)) { line(P3(x - 5f, y, 12.05f), P3(x + 5f, y, 12.05f), ink, 1f, halo = false); line(P3(x, y - 5f, 12.05f), P3(x, y + 5f, 12.05f), ink, 1f, halo = false) }
}

@Composable
private fun ColumnScope.ShapePanel(s: UiState, d: DesignState, a: Actions) {
    val c = Bench.colors
    PanelHead("Cylinder", Modifier.line(c.line, Side.Bottom)) { IconBtn(Icons.History, "Steps so far", { a.design("history") }) }
    Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
        Spacer(Modifier.height(Gap.xs))
        for ((n, v) in listOf("Diameter" to BR * 2, "Height" to BZ, "From the right edge" to 40f - BX, "From the front edge" to 25f)) ValueRow(n, number(v, 1), "mm", a)
        Hair(Modifier.padding(vertical = Gap.xs))
        Section("This shape", Modifier.padding(start = Gap.l, top = Gap.s, bottom = Gap.xs))
        Box(Modifier.padding(horizontal = Gap.l)) { Segments(listOf("Adds", "Cuts"), 0, { a.design("cuts", "$it") }, Modifier.fillMaxWidth(), listOf(Icons.Combine, Icons.Subtract)) }
        Section("The whole part", Modifier.padding(start = Gap.l, top = Gap.l, bottom = Gap.xs))
        Row(Modifier.fillMaxWidth().padding(horizontal = Gap.l), Arrangement.SpaceBetween) { bench.parts.Readout("Size", numbers("80 × 50 × 28" to "mm")); bench.parts.Readout("Weight", numbers("61.4" to "g")) }
        Row(Modifier.padding(horizontal = Gap.l, vertical = Gap.s), Arrangement.spacedBy(Gap.s)) { Btn("Drawing of this part", { a.design("sheet") }, icon = Icons.Drawing) }
        Spacer(Modifier.height(Gap.m))
    }
}

@Composable
private fun ValueRow(name: String, value: String, unit: String, a: Actions, changed: Boolean = false, note: String? = null) =
    Row(Modifier.fillMaxWidth().heightIn(min = Bench.row).padding(horizontal = Gap.l), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) { Txt(name, style = Bench.type.strong, lines = 1); if (note != null) Txt(note, style = Bench.type.code, color = Bench.colors.ink3, lines = 1) }
        NumberField(value, unit, name, { a.design("value", "$name=$it"); true }, changed = changed)
    }

// ---- sketch and history: Pro ---------------------------------------------------------------------------------------------------

/** A sketch on the upper face. White lines are fixed by sizes and rules, blue ones can still move, yellow is selected. */
@Composable
private fun BoxScope.SketchMarks(d: DesignState, a: Actions, spec: SceneSpec) {
    val cam = spec.camera; val c = Bench.colors; val z = 12.1f
    SceneLines(cam) {
        shape(listOf(P3(-40f, -25f, z), P3(40f, -25f, z), P3(40f, 25f, z), P3(-40f, 25f, z)), c.sceneModifier.copy(alpha = 0.10f))
        // center lines of the face
        line(P3(-46f, 0f, z), P3(46f, 0f, z), c.sceneSize.copy(alpha = 0.6f), 1f, true, false); line(P3(0f, -30f, z), P3(0f, 30f, z), c.sceneSize.copy(alpha = 0.6f), 1f, true, false)
        ring(P3(BX, 0f, z), BR, color = c.sceneHandle, width = 2f)
        ring(P3(BX, 0f, z), 8f, color = c.sceneSelect, width = 2.25f)
        // a slot that still lacks a size
        val y1 = 4f; val y0 = -4f; val x0 = -28f; val x1 = -14f
        line(P3(x0, y0, z), P3(x1, y0, z), c.info, 2f); line(P3(x0, y1, z), P3(x1, y1, z), c.info, 2f); ring(P3(x1, 0f, z), 4f, from = -90f, to = 90f, color = c.info); ring(P3(x0, 0f, z), 4f, from = 90f, to = 270f, color = c.info)
        for (p in listOf(P3(x0, 0f, z), P3(x1, 0f, z))) dot(p, false, 7f)
        dot(P3(BX, 0f, z), true, 8f)
        // sizes
        size(P3(0f, -32f, z), P3(BX, -32f, z), P3(0f, -25f, z), P3(BX, 0f, z))
        size(P3(x0, 14f, z), P3(x1, 14f, z), P3(x0, 0f, z), P3(x1, 0f, z))
        line(P3(BX + 8f * 0.77f, 8f * 0.64f, z), P3(BX + 23f, 19f, z), c.sceneSelect, 1.25f)
        line(P3(BX + 15f * 0.77f, -15f * 0.64f, z), P3(BX + 23f, -19f, z), c.sceneSize, 1.25f)
    }
    SizeTag("16.0", "", "Diameter of the hole", { a.design("size", "d4") }, Modifier.onScene(cam.at(BX + 23f, 19f, z), 0f, 0.6f).lessonTarget("height"), true, "Ø")
    SizeTag("30.0", "", "Diameter of the boss", { a.design("size", "d3") }, Modifier.onScene(cam.at(BX + 23f, -19f, z), 0f, 0.4f), false, "Ø")
    SizeTag("14.0", "", "From the middle", { a.design("size", "d5") }, Modifier.onScene(cam.at(BX / 2, -32f, z), 0.5f, 0.2f))
    SizeTag("14.0", "", "Length of the slot", { a.design("size", "d6") }, Modifier.onScene(cam.at(-21f, 14f, z), 0.5f, 0.8f))
    // the rules that hold, small, where they hold
    for ((icon, name, p) in listOf(Triple(Icons.Touch, "Same center", P3(BX - 4f, 4.5f, z)), Triple(Icons.Level, "Level", P3(-21f, -7f, z)), Triple(Icons.Tangent, "Tangent", P3(-33f, 5f, z))))
        Box(Modifier.onScene(cam.at(p)).background(c.panel, bench.theme.Corner.mark).padding(2.dp)) { Ico(icon, size = 14.dp, color = c.ink2, label = name) }
}

@Composable
private fun ColumnScope.HistoryPanel(s: UiState, d: DesignState, a: Actions) {
    val c = Bench.colors
    val lanes = LocalLanes.current
    PanelHead("History", Modifier.line(c.line, Side.Bottom)) { IconBtn(Icons.Folder, "New folder", { a.design("folder") }); IconBtn(Icons.Search, "Find a step", { a.page(bench.model.Page.Command) }) }
    Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
        HistoryList(d.history, d.selected, { a.design("step", it) }, Modifier.lessonTarget("history"), d.marker, if (lanes.sheet) 48.dp else 40.dp)
        Hair(Modifier.padding(top = Gap.s))
        Row(Modifier.fillMaxWidth().padding(start = Gap.l, end = Gap.xs), verticalAlignment = Alignment.CenterVertically) { Section("Values of Sketch 2", Modifier.weight(1f)); Btn("All values", { a.design("values") }, kind = BtnKind.Quiet) }
        ValueRow("d3", "30", "mm", a, note = "= Bearing + 14"); ValueRow("d4", "16", "mm", a, note = "Bearing"); ValueRow("d5", "14", "mm", a); ValueRow("d6", "14", "mm", a)
        if (d.free > 0) bench.parts.Notice(Tone.Info, "The slot can still move", Modifier.padding(Gap.m), "One size is missing: its distance to the left edge.", listOf(bench.parts.Fix("Add it", icon = Icons.Measure) { a.design("tool", "dimension") }))
        Spacer(Modifier.height(Gap.m))
    }
}
