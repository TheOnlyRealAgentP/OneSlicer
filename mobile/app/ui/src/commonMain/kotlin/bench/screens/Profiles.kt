package bench.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.foundation.layout.size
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
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import bench.icons.Icons
import bench.model.Actions
import bench.model.Ask
import bench.model.Extra
import bench.model.Profile
import bench.model.ProfileLine
import bench.model.ProfileLine.State
import bench.model.Strength
import bench.model.UiState
import bench.parts.Btn
import bench.parts.BtnKind
import bench.parts.Check
import bench.parts.Draw
import bench.parts.Drawing
import bench.parts.Hair
import bench.icons.Ico
import bench.parts.IconBtn
import bench.parts.NumberField
import bench.parts.OpenRow
import bench.parts.PanelHead
import bench.parts.Section
import bench.parts.Tag
import bench.parts.Txt
import bench.parts.lessonTarget
import bench.parts.mark
import bench.parts.numbers
import bench.parts.press
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Gap
import bench.theme.Side
import bench.theme.line

/*
 * What the part has to stand (five strengths, one of them) and what it has to do beside that (extras, any number of them). Every word and every
 * number comes from lookkit/src/easy.rs: here it is only shown. Easy has cards, Intermediate one line that opens.
 */

@Composable
private fun StrengthDrawing(x: Strength, modifier: Modifier) = Drawing(Draw.Strength, x.walls.toFloat(), modifier, choice = x.pattern, second = x.infill.toFloat(), text = "${x.infill} %", frame = false)

private fun Profile.under(at: String) = notes.filter { it.first == at }.map { it.second }

@Composable
private fun Note(text: String, modifier: Modifier = Modifier) = Row(modifier.fillMaxWidth(), verticalAlignment = Alignment.Top) {
    Ico(Icons.Info, Modifier.padding(top = 1.dp), 16.dp, Bench.colors.ink3); Spacer(Modifier.width(Gap.s)); Txt(text, Modifier.weight(1f), Bench.type.note, Bench.colors.ink2)
}

// ---- Easy --------------------------------------------------------------------------------------------------------------

@Composable
private fun Head(name: String, note: String, tag: String?) = Row(Modifier.fillMaxWidth().padding(start = Gap.l, end = Gap.l, top = Gap.l, bottom = Gap.s), verticalAlignment = Alignment.CenterVertically) {
    Txt(name, style = Bench.type.strong); Spacer(Modifier.width(Gap.s)); Txt(note, Modifier.weight(1f), Bench.type.note, Bench.colors.ink3, 1); if (tag != null) Tag(tag, signal = true)
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun StrengthCard(x: Strength, enabled: Boolean, onPick: () -> Unit, modifier: Modifier) {
    val c = Bench.colors
    Column(modifier.press(onPick, label = listOf(x.name, x.line, x.known).filter { it.isNotEmpty() }.joinToString(". "), role = Role.RadioButton, enabled = enabled, selected = x.on, fill = if (x.on) c.mainSoft else c.field, edge = if (x.on) c.signal else c.line, edgeWidth = if (x.on) 1.5.dp else 1.dp).padding(1.5.dp)) {
        StrengthDrawing(x, Modifier.fillMaxWidth().height(76.dp))
        Column(Modifier.padding(start = 10.dp, end = 6.dp, top = 6.dp, bottom = 10.dp)) {
            Txt(x.name, style = Bench.type.strong, color = if (enabled) c.ink else c.inkOff, lines = 1)
            Txt(x.line, style = Bench.type.note, color = if (enabled) c.ink2 else c.inkOff, lines = 2)
            // time and grams in one line where there is room for both, else one below the other
            if (x.known.isNotEmpty()) FlowRow(Modifier.padding(top = 2.dp), Arrangement.spacedBy(7.dp)) { for (t in x.known.split(" · ")) Txt(numbers(t to ""), style = Bench.type.note, color = c.ink, lines = 1) }
        }
    }
}

/** The sixth place: what each of the five would take on this plate. */
@Composable
private fun CompareCard(enabled: Boolean, a: Actions, modifier: Modifier) {
    val c = Bench.colors
    Column(modifier.press({ a.compare("kind", "strength"); a.page(bench.model.Page.Compare) }, label = "Compare all five. Time, weight and cost", enabled = enabled, fill = c.panel, edge = c.line)) {
        Box(Modifier.fillMaxWidth().height(76.dp).padding(start = 10.dp, bottom = 6.dp), Alignment.BottomStart) { Ico(Icons.Compare, size = 24.dp, color = if (enabled) c.ink2 else c.inkOff) }
        Column(Modifier.padding(start = 10.dp, end = 6.dp, top = 6.dp, bottom = 10.dp)) {
            Txt("Compare", style = Bench.type.strong, color = if (enabled) c.ink else c.inkOff, lines = 1)
            Txt("Time, weight and cost", style = Bench.type.note, color = if (enabled) c.ink2 else c.inkOff, lines = 2)
        }
    }
}

/** The five strengths, all as large, so that the same piece of the part can be seen in each: in one row where there is room, else in two. */
@Composable
fun Strengths(s: UiState, a: Actions) {
    val p = s.profile; if (p.strengths.isEmpty()) return
    val on = p.off.isEmpty()
    Head("Strength", "What it has to withstand", if (p.changed) p.name else null)
    if (!on) Note(p.off, Modifier.padding(start = Gap.l, end = Gap.l, bottom = Gap.s))
    BoxWithConstraints(Modifier.fillMaxWidth().padding(horizontal = Gap.l).lessonTarget("strength").selectableGroup()) {
        val room = maxWidth; val across = if (room >= 620.dp) 6 else 3
        Column(verticalArrangement = Arrangement.spacedBy(Gap.s)) {
            for (r in (p.strengths + null).chunked(across)) Row(Modifier.fillMaxWidth().height(IntrinsicSize.Max), Arrangement.spacedBy(Gap.s)) {
                for (x in r) { val m = Modifier.weight(1f).fillMaxHeight(); if (x == null) CompareCard(on && s.items.isNotEmpty(), a, m) else StrengthCard(x, on, { a.strength(x.id) }, m) }
                repeat(across - r.size) { Spacer(Modifier.weight(1f)) }
            }
        }
    }
    for (n in p.under("strength")) Note(n, Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.s))
    Own(p, a, Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.s))
}

/** Parts that bring their own walls and infill: the strengths say nothing about them until one is chosen. */
@Composable
private fun Own(p: Profile, a: Actions, modifier: Modifier) {
    val x = p.own ?: return
    Note(x.text, modifier); if (x.button.isNotEmpty()) Row(modifier) { Btn(x.button, { a.strength(x.strength) }) }
}

@Composable
private fun ExtraRow(x: Extra, onPick: () -> Unit, modifier: Modifier = Modifier) {
    val c = Bench.colors; val able = x.off.isEmpty()
    Row(modifier.press(onPick, role = Role.Checkbox, enabled = able, selected = x.on, fill = if (x.on && able) c.mainSoft else c.field, edge = if (x.on && able) c.signal else c.line, edgeWidth = if (x.on && able) 1.5.dp else 1.dp).heightIn(min = 60.dp).padding(start = 6.dp, end = Gap.m, top = 6.dp, bottom = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Drawing(Draw.Extra, 0f, Modifier.size(58.dp, 44.dp), choice = EXTRA.indexOf(x.id), frame = false); Spacer(Modifier.width(Gap.s))
        Column(Modifier.weight(1f)) { Txt(x.name, style = Bench.type.strong, color = if (able) c.ink else c.inkOff, lines = 1); Txt(x.off.ifEmpty { if (x.on) x.note.ifEmpty { x.line } else x.line }, style = Bench.type.note, color = c.ink2, lines = 2) }
        Spacer(Modifier.width(Gap.s)); Check(x.on, enabled = able)
    }
}
private val EXTRA = listOf("smooth", "fit", "water", "quiet", "tall")

/** The extras: each is on or off for itself. */
@Composable
fun Extras(s: UiState, a: Actions) {
    val p = s.profile; if (p.extras.isEmpty()) return
    Head("Extras", "As many as you need", null)
    BoxWithConstraints(Modifier.fillMaxWidth().padding(horizontal = Gap.l).lessonTarget("extras")) {
        val across = if (maxWidth >= 860.dp) 3 else if (maxWidth >= 560.dp) 2 else 1
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            for (r in p.extras.chunked(across)) Row(Modifier.fillMaxWidth().height(IntrinsicSize.Max), Arrangement.spacedBy(6.dp)) { for (x in r) ExtraRow(x, { a.extra(x.id, !x.on) }, Modifier.weight(1f).fillMaxHeight()); repeat(across - r.size) { Spacer(Modifier.weight(1f)) } }
        }
    }
    for (n in p.under("extras")) Note(n, Modifier.padding(start = Gap.l, end = Gap.l, top = Gap.s))
}

/** Every setting that comes from the strength and the extras, as a list to read. */
@Composable
fun Changing(s: UiState, a: Actions) {
    val p = s.profile
    if (p.lines.isNotEmpty()) { Spacer(Modifier.height(Gap.s)); OpenRow("What changes", { a.ask(Ask.WhatChanges) }, Modifier.lessonTarget("changes"), p.count.ifEmpty { "Nothing: all of it is switched off" }) }
}

/** How supports come off: the ways as cards, in Easy below the switch for supports, in Intermediate above their settings. Nothing without supports. */
@Composable
fun Ways(s: UiState, a: Actions, bare: Boolean = false) {
    val p = s.profile; if (p.ways.isEmpty()) return
    val c = Bench.colors; val side = if (bare) Gap.m else Gap.l
    Row(Modifier.fillMaxWidth().padding(start = side, end = side, top = Gap.m, bottom = Gap.s), verticalAlignment = Alignment.CenterVertically) { Txt("How supports come off", Modifier.weight(1f), Bench.type.strong); if (p.waysChanged) Tag("changed", signal = true) }
    BoxWithConstraints(Modifier.fillMaxWidth().padding(horizontal = side).lessonTarget("come-off").selectableGroup()) {
        val rows = if (maxWidth >= 600.dp || p.ways.size < 4) listOf(p.ways) else p.ways.chunked(2)
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            for (r in rows) Row(Modifier.fillMaxWidth().height(IntrinsicSize.Max), Arrangement.spacedBy(6.dp)) {
                for (x in r) Column(Modifier.weight(1f).fillMaxHeight().press({ a.way(x.id) }, label = "${x.name}. ${x.line}", role = Role.RadioButton, selected = x.on, fill = if (x.on) c.mainSoft else c.field, edge = if (x.on) c.signal else c.line, edgeWidth = if (x.on) 1.5.dp else 1.dp).padding(1.5.dp)) {
                    WayDrawing(x.id, Modifier.fillMaxWidth().height(52.dp)); Txt(x.name, Modifier.padding(start = 9.dp, end = 5.dp, bottom = Gap.s), Bench.type.strong, lines = 2)
                }
            }
        }
    }
    p.ways.firstOrNull { it.on }?.let { Txt(it.line, Modifier.padding(start = side, end = side, top = 6.dp), Bench.type.note, c.ink2) }
    for (n in p.under("come")) Note(n, Modifier.padding(start = side, end = side, top = 6.dp))
    Spacer(Modifier.height(Gap.m))
}
@Composable
private fun WayDrawing(id: String, modifier: Modifier) = when (id) {
    "easy" -> Drawing(Draw.Tips, 1f, modifier, choice = 1, frame = false)
    "balanced" -> Drawing(Draw.Tips, 0f, modifier, choice = 0, frame = false)
    "smooth" -> Drawing(Draw.SupportFace, 3f, modifier, frame = false)
    else -> Drawing(Draw.SupportGap, 0f, modifier, frame = false)
}

/** "What changes" as a list to read: the preset's value and the new one, and what it comes from. */
@Composable
fun ColumnScope.WhatChanges(s: UiState, a: Actions) {
    val c = Bench.colors; val p = s.profile
    PanelHead("What changes", Modifier.line(c.line, Side.Bottom)) { IconBtn(Icons.Close, "Close", { a.ask(null) }, color = c.ink2) }
    Column(Modifier.weight(1f, false).verticalScroll(rememberScrollState())) {
        Txt(p.title + ". Everything else is as the maker's preset has it.", Modifier.padding(Gap.l), color = c.ink2)
        for (x in p.lines) Row(Modifier.fillMaxWidth().line(c.line, Side.Top).heightIn(min = 52.dp).padding(horizontal = Gap.l, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) { Txt(x.name, style = Bench.type.strong); Txt(from(x), style = Bench.type.note, color = c.ink2); if (x.own.isNotEmpty()) Txt(x.own, style = Bench.type.note, color = c.signalInk) }
            Spacer(Modifier.width(Gap.s))
            if (x.state == State.Off) Txt(numbers(x.was to x.unit), style = Bench.type.strong, color = c.ink3, lines = 1)
            else { Txt(numbers(x.was to x.unit), style = Bench.type.strong, color = c.ink3, lines = 1); Ico(Icons.Go, Modifier.padding(horizontal = 6.dp), 15.dp, c.ink3); Txt(numbers(x.now to x.unit), style = Bench.type.strong, color = c.signalInk, lines = 1) }
        }
        for (n in p.under("lines")) Note(n, Modifier.line(c.line, Side.Top).padding(Gap.l))
    }
    Foot { Btn("Close", { a.ask(null) }) }
}
private fun from(x: ProfileLine) = when (x.state) { State.On -> "From ${x.by}"; State.Off -> "${x.by} is switched off here"; State.Hand -> "Set by hand, ${x.by} has ${x.to}${if (x.unit.isEmpty() || x.unit == "%") x.unit else " " + x.unit}" }

/** a strength would take values away that somebody set by hand */
@Composable
fun ColumnScope.Replace(x: Ask.Replace, a: Actions) {
    val c = Bench.colors
    PanelHead("Values set by hand", Modifier.line(c.line, Side.Bottom)) { IconBtn(Icons.Close, "Close", { a.ask(null) }, color = c.ink2) }
    Column(Modifier.weight(1f, false).verticalScroll(rememberScrollState())) {
        Txt(x.say, Modifier.padding(Gap.l), color = c.ink2)
        for (v in x.values) Row(Modifier.fillMaxWidth().line(c.line, Side.Top).heightIn(min = 48.dp).padding(horizontal = Gap.l), verticalAlignment = Alignment.CenterVertically) {
            Txt(v.name, Modifier.weight(1f), Bench.type.strong)
            Txt(numbers(v.from to v.unit), style = Bench.type.strong, color = c.ink3, lines = 1); Ico(Icons.Go, Modifier.padding(horizontal = 6.dp), 15.dp, c.ink3); Txt(numbers(v.to to v.unit), style = Bench.type.strong, color = c.signalInk, lines = 1)
        }
    }
    Foot { Btn(if (x.values.size == 1) "Replace it" else "Replace them", { a.replace(x.act) }); Btn("Keep mine", { a.ask(null) }) }
}

// ---- Intermediate ------------------------------------------------------------------------------------------------------

/** One line above the groups; a touch opens the choice, and every setting that comes from it, in place. */
@Composable
fun ColumnScope.ProfileBar(s: UiState, a: Actions) {
    val c = Bench.colors; val p = s.profile; if (p.strengths.isEmpty()) return
    Row(
        Modifier.fillMaxWidth().background(if (p.open) c.raised else c.panel).then(if (p.open) Modifier else Modifier.line(c.line, Side.Bottom)).press({ a.profileOpen(!p.open) }, label = "Strength and extras: ${p.title}${if (p.count.isEmpty()) "" else ", " + p.count}", state = if (p.open) "open" else "closed", shape = RectangleShape)
            .mark(p.changed, c.signal, Side.Start, 3.dp).heightIn(min = 56.dp).padding(start = Gap.m, end = Gap.m, top = 6.dp, bottom = 6.dp).lessonTarget("strength"),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        StrengthDrawing(p.strength ?: p.strengths[minOf(1, p.strengths.size - 1)], Modifier.size(46.dp, 40.dp)); Spacer(Modifier.width(Gap.m))
        Column(Modifier.weight(1f)) { Txt(p.title, style = Bench.type.strong, lines = 1); Txt(p.count.ifEmpty { "What it has to withstand, and what else" }, style = Bench.type.note, color = c.ink2, lines = 1) }
        Spacer(Modifier.width(Gap.s)); Ico(if (p.open) Icons.Up else Icons.Down, size = 18.dp, color = c.ink3)
    }
    if (p.open) Column(Modifier.weight(1f).fillMaxWidth().background(c.raised).verticalScroll(rememberScrollState())) { Opened(p, a) }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Opened(p: Profile, a: Actions) {
    val c = Bench.colors; val on = p.off.isEmpty()
    BoxWithConstraints(Modifier.fillMaxWidth().padding(horizontal = Gap.m)) { val tight = maxWidth < 324.dp; Row(Modifier.fillMaxWidth().height(IntrinsicSize.Max).selectableGroup(), Arrangement.spacedBy(if (tight) 4.dp else 6.dp)) {
        for (x in p.strengths) Column(
            Modifier.weight(1f).fillMaxHeight().press({ a.strength(x.id) }, label = "${x.name}. ${x.line}", role = Role.RadioButton, enabled = on, selected = x.on, fill = if (x.on) c.mainSoft else c.field, edge = if (x.on) c.signal else c.line, edgeWidth = if (x.on) 1.5.dp else 1.dp).padding(bottom = 6.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) { StrengthDrawing(x, Modifier.fillMaxWidth().height(38.dp)); Txt(x.name, Modifier.padding(horizontal = if (tight) 0.dp else 2.dp), if (tight) Bench.type.small else Bench.type.note, if (!on) c.inkOff else if (x.on) c.ink else c.ink2, 2, align = androidx.compose.ui.text.style.TextAlign.Center) }
    } }
    p.strength?.let { x -> Txt(numbers(listOf(x.line, x.known).filter { it.isNotEmpty() }.joinToString(" · ") to ""), Modifier.padding(start = Gap.m, end = Gap.m, top = 6.dp), Bench.type.note, c.ink2) }
    for (n in p.under("strength") + listOf(p.off).filter { it.isNotEmpty() }) Note(n, Modifier.padding(start = Gap.m, end = Gap.m, top = 6.dp))
    Own(p, a, Modifier.padding(start = Gap.m, end = Gap.m, top = 6.dp))
    FlowRow(Modifier.fillMaxWidth().padding(start = Gap.m, end = Gap.m, top = Gap.m), Arrangement.spacedBy(6.dp), Arrangement.spacedBy(6.dp)) {
        for (x in p.extras) Row(
            Modifier.press({ a.extra(x.id, !x.on) }, label = "${x.name}. ${x.off.ifEmpty { x.line }}", role = Role.Checkbox, enabled = x.off.isEmpty(), selected = x.on, fill = if (x.on) c.mainSoft else c.field, edge = if (x.on) c.signal else c.edge, edgeWidth = if (x.on) 1.5.dp else 1.dp).heightIn(min = 40.dp).padding(start = 5.dp, end = 11.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) { Drawing(Draw.Extra, 0f, Modifier.size(36.dp, 28.dp), choice = EXTRA.indexOf(x.id), frame = false); Spacer(Modifier.width(5.dp)); Txt(x.name, style = Bench.type.strong, color = if (x.off.isEmpty()) c.ink else c.inkOff, lines = 1) }
    }
    for (n in p.under("extras") + p.extras.filter { it.on && it.note.isNotEmpty() }.map { "${it.name}: ${it.note}" }) Note(n, Modifier.padding(start = Gap.m, end = Gap.m, top = 6.dp))
    if (p.lines.isNotEmpty()) {
        Row(Modifier.fillMaxWidth().padding(start = Gap.m, end = Gap.m, top = Gap.l, bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) { Section("What changes", Modifier.weight(1f)); Txt(p.count, style = Bench.type.note, color = c.ink3) }
        for (x in p.lines) LiveLine(x, a)
    }
    for (n in p.under("lines")) Note(n, Modifier.padding(Gap.m))
    Spacer(Modifier.height(Gap.m)); Hair()
}

/** One setting that comes from the choice: its name leads to its place, its value can be typed, and the mark takes this one back to the preset. */
@Composable
private fun LiveLine(x: ProfileLine, a: Actions) {
    val c = Bench.colors; val off = x.state == State.Off; val name = x.plain.ifEmpty { x.name }
    var wrong by remember(x.now) { mutableStateOf<String?>(null) }
    Column(Modifier.fillMaxWidth().line(c.line, Side.Top).background(c.panel).mark(x.state == State.Hand, c.signal, Side.Start, 3.dp)) {
        Row(Modifier.fillMaxWidth().heightIn(min = 52.dp).padding(end = Gap.m), verticalAlignment = Alignment.CenterVertically) {
            Row(Modifier.press({ a.profileLine(x.key, x.of, if (off) "on" else "off") }, label = "$name: ${if (off) "as the preset has it" else "from ${x.by}"}", role = Role.Checkbox, selected = !off).size(44.dp), Arrangement.Center, Alignment.CenterVertically) { Check(!off) }
            Column(Modifier.weight(1f).press({ a.findSetting(x.key, x.group, x.of.isNotEmpty()) }, label = "$name: go to this setting", shape = Corner.mark).padding(vertical = 6.dp, horizontal = 2.dp)) {
                Txt(name, style = Bench.type.strong, color = if (off) c.ink3 else c.ink, lines = 2)
                Txt(when (x.state) { State.On -> x.by; State.Off -> "Off, ${x.by} has ${said(x.to, x.unit)}"; State.Hand -> "By hand, ${x.by} has ${said(x.to, x.unit)}" }, style = Bench.type.note, color = c.ink3, lines = 2)
            }
            Spacer(Modifier.width(Gap.s))
            if (!off) { Txt(x.was, style = Bench.type.note, color = c.ink3, lines = 1); Ico(Icons.Go, Modifier.padding(horizontal = 4.dp), 13.dp, c.ink3) }
            if (x.number && !x.now.contains('/')) NumberField(x.now, x.unit, name, { t -> wrong = a.profileLine(x.key, x.of, t); wrong == null }, changed = !off, width = if (x.unit.length > 2) 104.dp else 78.dp, asTyped = true)
            else Txt(x.now, style = Bench.type.strong, color = if (off) c.ink3 else c.signalInk, lines = 1)
        }
        val say = wrong ?: x.own
        if (say.isNotEmpty()) Txt(say, Modifier.padding(start = 46.dp, end = Gap.m, bottom = Gap.s), Bench.type.note, if (wrong != null) c.bad else c.ink2)
    }
}
private fun said(t: String, unit: String) = if (unit.isEmpty() || unit == "%") t + unit else "$t $unit"
