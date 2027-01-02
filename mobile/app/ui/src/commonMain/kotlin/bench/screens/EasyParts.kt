package bench.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import bench.icons.Ico
import bench.icons.Icons
import bench.model.Actions
import bench.model.Ask
import bench.model.Easy
import bench.model.Finding
import bench.model.Has
import bench.model.ReadyBy
import bench.model.UiState
import bench.model.Use
import bench.parts.Btn
import bench.parts.BtnKind
import bench.parts.Hair
import bench.parts.IconBtn
import bench.parts.MainAction
import bench.parts.PanelHead
import bench.parts.Segments
import bench.parts.Tone
import bench.parts.Txt
import bench.parts.lessonTarget
import bench.parts.mark
import bench.parts.press
import bench.parts.toneColors
import bench.parts.toneIcon
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Gap
import bench.theme.Side
import bench.theme.line

/*
 * What Easy has beside quality and strength. Every word and every rule comes from lookkit (purpose.rs, ready.rs, more.rs, by.rs): here it is only shown.
 */

/** A line of Easy: an icon, a name, a sentence, and what can be done at its end. */
@Composable
internal fun EasyRow(icon: ImageVector, name: String, note: String, modifier: Modifier = Modifier, end: @Composable () -> Unit = {}) {
    val c = Bench.colors
    Row(modifier.fillMaxWidth().heightIn(min = 60.dp).padding(start = Gap.l, end = Gap.m, top = Gap.s, bottom = Gap.s), verticalAlignment = Alignment.CenterVertically) {
        Ico(icon, size = 22.dp, color = c.ink2); Spacer(Modifier.width(Gap.m))
        Column(Modifier.weight(1f)) { Txt(name, style = Bench.type.strong); if (note.isNotEmpty()) Txt(note, style = Bench.type.note, color = c.ink2) }
        Spacer(Modifier.width(Gap.s)); end()
    }
}

/** "What is it for?", or what was answered. A part that carries a load is asked where it is pulled. */
@Composable
fun UseRow(s: UiState, a: Actions) {
    val e = s.easy; if (e.uses.isEmpty()) return
    val c = Bench.colors; val on = e.use
    Row(
        Modifier.fillMaxWidth().press({ a.ask(Ask.WhatFor()) }, label = if (on == null) "What is it for?" else "It is for: ${on.name}. ${e.useLine}. Change", fill = if (on == null) Color.Transparent else c.mainSoft, shape = RectangleShape)
            .line(c.line, Side.Bottom).mark(on != null, c.signal, Side.Start, 3.dp).heightIn(min = 60.dp).padding(start = Gap.l, end = Gap.m, top = Gap.s, bottom = Gap.s).lessonTarget("use"),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Ico(on?.icon ?: Icons.Crosshair, size = 24.dp, color = c.ink); Spacer(Modifier.width(Gap.m))
        Column(Modifier.weight(1f)) { Txt(on?.name ?: "What is it for?", style = Bench.type.strong, lines = 1); Txt(if (on == null) "Picks strength, filament and way up for you" else e.useLine, style = Bench.type.note, color = c.ink2, lines = 2) }
        Spacer(Modifier.width(Gap.s)); if (on == null) Ico(Icons.Right, size = 18.dp, color = c.ink3) else Txt("Change", style = Bench.type.strong, color = c.signalInk, lines = 1)
    }
    if (on?.id == "load" && s.items.isNotEmpty()) Column(Modifier.fillMaxWidth().line(c.line, Side.Bottom).padding(start = Gap.l, end = Gap.l, top = Gap.m, bottom = Gap.m).lessonTarget("pull")) {
        Txt("Which way does it pull?", style = Bench.type.strong)
        Txt("A print is weakest where its layers are pulled apart.", Modifier.padding(bottom = Gap.s), Bench.type.note, c.ink2)
        val axes = listOf("x", "y", "z")
        Segments(listOf("Sideways", "To the front", "Up"), axes.indexOf(e.pulls), { a.easy("pull", axes[it]) }, Modifier.fillMaxWidth())
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun FindingRow(x: Finding, last: Boolean, a: Actions) {
    val c = Bench.colors
    Row(Modifier.fillMaxWidth().then(if (last) Modifier else Modifier.line(c.line, Side.Bottom)).padding(horizontal = Gap.m, vertical = 10.dp).lessonTarget("notice")) {
        Ico(toneIcon(x.tone), size = 20.dp, color = toneColors(x.tone).first, label = when (x.tone) { Tone.Bad -> "Problem"; Tone.Warn -> "Note"; else -> "Hint" }); Spacer(Modifier.width(10.dp))
        Column(Modifier.weight(1f)) {
            Txt(x.title, style = Bench.type.strong); Txt(x.text, style = Bench.type.note, color = c.ink2)
            if (x.fixes.isNotEmpty()) FlowRow(Modifier.padding(top = Gap.s), Arrangement.spacedBy(Gap.s), Arrangement.spacedBy(6.dp)) { for (f in x.fixes) Btn(f.text, { a.fix(f.id) }, kind = if (f.id.startsWith("leave:")) BtnKind.Quiet else BtnKind.Line) }
        }
    }
}

/** Is there anything in the way of the print? One line when not; else each thing with the button that puts it right. */
@Composable
fun ReadyBox(s: UiState, a: Actions) {
    val e = s.easy; if (e.title.isEmpty() && e.items.isEmpty()) return
    val c = Bench.colors
    Column(Modifier.fillMaxWidth().padding(start = Gap.l, end = Gap.l, top = Gap.m).background(c.field, Corner.control).border(Bench.outline, c.line, Corner.control).lessonTarget("ready")) {
        if (e.title.isNotEmpty()) Row(Modifier.fillMaxWidth().then(if (e.items.isEmpty()) Modifier else Modifier.line(c.line, Side.Bottom)).padding(horizontal = Gap.m, vertical = 10.dp)) {
            Ico(Icons.Good, size = 20.dp, color = c.good); Spacer(Modifier.width(10.dp))
            Column(Modifier.weight(1f)) { Txt(e.title, style = Bench.type.strong); Txt(e.line, style = Bench.type.note, color = c.ink2) }
        }
        e.items.forEachIndexed { i, x -> FindingRow(x, i == e.items.size - 1, a) }
    }
}

/** The fold: what most prints do not need. What this part needs, or what is on, stands outside of it ([part] draws each). */
@Composable
fun MoreForPart(s: UiState, a: Actions, part: @Composable (String) -> Unit) {
    val e = s.easy; val c = Bench.colors
    // a guided example leads to something in the fold: it opens
    val open = e.open || s.lesson != null; val out = if (s.lesson != null) emptySet() else e.out
    for (x in FOLDED) if (x in out) part(x)
    Row(
        Modifier.fillMaxWidth().padding(top = Gap.l).press({ a.easy("more") }, label = "More for this part: ${e.more}", state = if (open) "open" else "closed", shape = RectangleShape).line(c.line, Side.Top).mark(e.marked && !open, c.signal, Side.Start, 3.dp)
            .heightIn(min = 56.dp).padding(start = Gap.l, end = Gap.m, top = Gap.s, bottom = Gap.s).lessonTarget("more"),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Ico(Icons.Plus, size = 20.dp, color = c.ink2); Spacer(Modifier.width(Gap.m))
        Column(Modifier.weight(1f)) { Txt("More for this part", style = Bench.type.strong); Txt(e.more, style = Bench.type.note, color = if (e.marked) c.ink else c.ink2, lines = 2) }
        Ico(if (open) Icons.Up else Icons.Down, size = 18.dp, color = c.ink3)
    }
    if (!open) return
    if (s.items.isNotEmpty() && Has.Colors in s.has) { Hair(); EasyRow(Icons.Brush, "Colors", "Touch a section, or choose a height", Modifier.lessonTarget("colors")) { Btn("Color it", { a.colors("open") }) } }
    if (s.items.isNotEmpty()) { Hair(); Copies(e, a); Hair(); EasyRow(Icons.Timer, "Ready by", "Finds the finest quality that is done in time", Modifier.lessonTarget("by")) { Btn("Choose a time", { a.easy("by") }) } }
    if (e.seams.isNotEmpty()) { Hair(); Seam(s, a) }
    for (x in FOLDED) if (x !in out) { if (x != "extras") Hair(); part(x) }
    Hair(Modifier.padding(top = Gap.m))
    EasyRow(Icons.Bulb, "What went wrong?", "A print failed? Say what it looks like", Modifier.press({ a.easy("wrong") }, shape = RectangleShape)) { Ico(Icons.Right, size = 18.dp, color = c.ink3) }
}
private val FOLDED = listOf("extras", "supports", "hold")

@Composable
private fun Copies(e: Easy, a: Actions) = EasyRow(Icons.Copies, "Copies", e.copiesNote, Modifier.lessonTarget("copies")) {
    val c = Bench.colors
    Row(verticalAlignment = Alignment.CenterVertically) {
        if (e.fits > e.copies) Btn("Fill it", { a.easy("fill") }, kind = BtnKind.Quiet)
        Row(Modifier.border(Bench.outline, c.edge, Corner.control).background(c.field, Corner.control), verticalAlignment = Alignment.CenterVertically) {
            IconBtn(Icons.Minus, "One copy less", { a.easy("copies", "-1") }, enabled = e.copies > 1)
            Txt("${e.copies}", Modifier.width(30.dp), Bench.type.value, align = TextAlign.Center, lines = 1)
            IconBtn(Icons.Plus, "One copy more", { a.easy("copies", "1") })
        }
    }
}

/** Where each layer begins. The name above the choice: three words do not fit beside it. */
@Composable
private fun Seam(s: UiState, a: Actions) = Column(Modifier.fillMaxWidth().padding(bottom = Gap.m).lessonTarget("seam")) {
    val e = s.easy
    EasyRow(Icons.Seam, "Seam", e.seamNote)
    Segments(e.seams.map { it.second }, e.seams.indexOfFirst { it.third }, { a.easy("seam", e.seams[it].first) }, Modifier.fillMaxWidth().padding(horizontal = Gap.l))
}

// ---- over the page -----------------------------------------------------------------------------------------------------

@Composable
private fun UseCard(x: Use, on: Boolean, onPick: () -> Unit, modifier: Modifier) {
    val c = Bench.colors
    Row(modifier.press(onPick, label = "${x.name}. ${x.line}", role = Role.RadioButton, selected = on, fill = if (on) c.mainSoft else c.field, edge = if (on) c.signal else c.line, edgeWidth = if (on) 1.5.dp else 1.dp).heightIn(min = 64.dp).padding(10.dp)) {
        Ico(x.icon, Modifier.padding(top = 1.dp), 22.dp, if (on) c.signalInk else c.ink2); Spacer(Modifier.width(10.dp))
        Column(Modifier.weight(1f)) { Txt(x.name, style = Bench.type.strong); Txt(x.line, style = Bench.type.note, color = c.ink2) }
    }
}

/** The eight uses. What one of them would choose is said before it is taken. */
@Composable
fun ColumnScope.WhatFor(first: String?, s: UiState, a: Actions) {
    val c = Bench.colors; val e = s.easy
    var pick by remember { mutableStateOf(first ?: e.use?.id) }; val x = e.uses.firstOrNull { it.id == pick }
    PanelHead("What is it for?", Modifier.line(c.line, Side.Bottom)) { IconBtn(Icons.Close, "Close", { a.ask(null) }, color = c.ink2) }
    Column(Modifier.weight(1f, false).verticalScroll(rememberScrollState()).padding(Gap.l), Arrangement.spacedBy(Gap.s)) {
        for (r in e.uses.chunked(2)) Row(Modifier.fillMaxWidth().height(IntrinsicSize.Max).selectableGroup(), Arrangement.spacedBy(Gap.s)) { for (u in r) UseCard(u, u.id == pick, { pick = u.id }, Modifier.weight(1f).fillMaxHeight()); if (r.size == 1) Spacer(Modifier.weight(1f)) }
        Row(Modifier.fillMaxWidth().heightIn(min = 64.dp).padding(top = Gap.s)) {
            if (x != null) { Ico(if (x.poor) Icons.Warn else Icons.Info, Modifier.padding(top = 1.dp), 18.dp, if (x.poor) c.warn else c.ink3); Spacer(Modifier.width(Gap.s)) }
            Column(Modifier.weight(1f)) {
                Txt(if (x == null) "Choose one, and the strength, the extras and the filament follow it. Everything can be changed afterwards." else "With this: ${x.with}.", style = Bench.type.note, color = c.ink2)
                if (x != null && x.filament.isNotEmpty()) Txt(x.filament, style = Bench.type.note, color = c.ink2)
            }
        }
    }
    Foot {
        if (e.use != null) Btn("None of these", { a.ask(null); a.easy("for", "") }, kind = BtnKind.Quiet)
        MainAction("Take it", { a.ask(null); pick?.let { a.easy("for", it) } }, enabled = pick != null && pick != e.use?.id, height = 40.dp, modifier = Modifier.width(IntrinsicSize.Max))
    }
}

private fun clock(m: Int, h12: Boolean): String { val h = m / 60; val t = (m % 60).toString().padStart(2, '0'); return if (h12) "${if (h % 12 == 0) 12 else h % 12}:$t ${if (h < 12) "am" else "pm"}" else "$h:$t" }

/** The time it has to be ready, and the finest quality that is. Each is sliced for it; the project stays as it is until one is taken. */
@Composable
fun ColumnScope.ReadyByAsk(x: ReadyBy, a: Actions) {
    val c = Bench.colors
    PanelHead("Ready by", Modifier.line(c.line, Side.Bottom)) { IconBtn(Icons.Close, "Close", { a.easy("by-stop"); a.ask(null) }, color = c.ink2) }
    Column(Modifier.weight(1f, false).verticalScroll(rememberScrollState()).padding(Gap.l), Arrangement.spacedBy(Gap.m)) {
        Txt("When do you need it? Every quality is sliced, and the finest that is done in time is offered.", style = Bench.type.body, color = c.ink2)
        Row(Modifier.fillMaxWidth(), Arrangement.Center, Alignment.CenterVertically) {
            IconBtn(Icons.Minus, "Half an hour earlier", { a.easy("by-at", "${(x.by + 1410) % 1440}") }, enabled = !x.running)
            Txt(clock(x.by, x.h12), Modifier.width(140.dp), Bench.type.title.copy(fontWeight = FontWeight.Medium), align = TextAlign.Center, lines = 1)
            IconBtn(Icons.Plus, "Half an hour later", { a.easy("by-at", "${(x.by + 30) % 1440}") }, enabled = !x.running)
        }
        if (x.rows.any { it.state != "waiting" }) Column(Modifier.fillMaxWidth().border(Bench.outline, c.line, Corner.control)) {
            x.rows.forEachIndexed { i, r -> Row(Modifier.fillMaxWidth().then(if (i > 0) Modifier.line(c.line, Side.Top) else Modifier).heightIn(min = 44.dp).padding(horizontal = Gap.m), verticalAlignment = Alignment.CenterVertically) {
                Txt(r.name, Modifier.weight(1f), Bench.type.strong)
                when (r.state) { "done" -> { Txt("done at ${r.at}", style = Bench.type.note, color = if (r.fits) c.ink else c.ink3); Spacer(Modifier.width(Gap.s)); Ico(if (r.fits) Icons.Check else Icons.Minus, size = 18.dp, color = if (r.fits) c.good else c.ink3, label = if (r.fits) "In time" else "Too late") }
                    "slicing" -> Txt("${r.percent} %", style = Bench.type.note, color = c.ink2); "error" -> Txt("could not be sliced", style = Bench.type.note, color = c.ink3); else -> Txt("–", style = Bench.type.note, color = c.ink3) }
            } }
        }
        if (x.say.isNotEmpty()) Column { Txt(x.say, style = Bench.type.strong); if (x.note.isNotEmpty()) Txt(x.note, style = Bench.type.note, color = c.ink2) }
    }
    Foot {
        if (x.running) Btn("Stop", { a.easy("by-stop") }) else if (x.take.isEmpty()) MainAction("Find it", { a.easy("by-go") }, Modifier.width(IntrinsicSize.Max), height = 40.dp)
        if (x.take.isNotEmpty()) MainAction("Take ${x.name}", { a.easy("by-take", x.take) }, Modifier.width(IntrinsicSize.Max), height = 40.dp)
    }
}
