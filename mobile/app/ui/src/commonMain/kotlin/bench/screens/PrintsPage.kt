package bench.screens

import bench.parts.overKeys
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import bench.icons.Ico
import bench.icons.Icons
import bench.model.Actions
import bench.model.PrintMachine
import bench.model.PrintOpen
import bench.model.PrintRow
import bench.model.Prints
import bench.model.PrintsPart
import bench.model.UiState
import bench.parts.Btn
import bench.parts.BtnKind
import bench.parts.Fix
import bench.parts.FormField
import bench.parts.IconBtn
import bench.parts.Menu
import bench.parts.MenuItem
import bench.parts.Notice
import bench.parts.SearchField
import bench.parts.Section
import bench.parts.Segments
import bench.parts.Tone
import bench.parts.Txt
import bench.parts.mark
import bench.parts.press
import bench.platform.LocalPlatform
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Frame
import bench.theme.Gap
import bench.theme.Side
import bench.theme.line

/** "Prints": each print that was started or saved, how it went, and what comes of it: sums, and the hours of the printers. */
@Composable
fun PrintsPage(s: UiState, a: Actions) {
    val l = s.prints ?: Prints(); val open = l.open
    PageFrame("Prints", a::back, end = { PrintTools(l, a) }) { lanes ->
        val c = Bench.colors; val wide = lanes.width >= 840.dp && lanes.frame != Frame.Low
        if (wide) Row(Modifier.fillMaxSize()) {
            Main(l, a, true, Modifier.weight(1f).fillMaxHeight())
            if (l.part == PrintsPart.List) Box(Modifier.width(if (lanes.width >= 1200.dp) 440.dp else 392.dp).fillMaxHeight().background(c.panel).line(c.line, Side.Start)) {
                if (open != null) key(open.row.id) { Detail(open, a) } else if (l.total > 0) bench.parts.Empty(Icons.History, "No print is open", "Touch one in the list to say how it went, or to print it again.")
            }
        } else if (open != null && l.part == PrintsPart.List) key(open.row.id) { Detail(open, a) } else Main(l, a, false, Modifier.fillMaxSize())
    }
}

@Composable
private fun PrintTools(l: Prints, a: Actions) {
    var more by remember { mutableStateOf(false) }; var sure by remember { mutableStateOf(false) }
    IconBtn(Icons.Undo, l.undo?.let { "Take back: $it" } ?: "Take back", { a.shelf("undo") }, enabled = l.undo != null)
    Box { IconBtn(Icons.More, "More", { more = true; sure = false }); Menu(more, { more = false }, listOf(
        MenuItem("Save as a table (CSV)", Icons.Download, enabled = l.filters.any { it.count > 0 }) { a.shelf("prints_csv") }, MenuItem("Save a copy of spools and prints", Icons.Save) { a.shelf("backup") }, MenuItem("Add from a copy", Icons.Upload, enabled = !l.newer) { a.shelf("import") },
        MenuItem.LINE, MenuItem("My spools", Icons.Spool) { a.page(bench.model.Page.Spools) }, MenuItem.LINE, MenuItem("Delete all prints", Icons.Trash, enabled = !l.newer && l.filters.any { it.count > 0 }, danger = true) { a.shelf("prints_delete") })) }
}

@Composable
private fun Main(l: Prints, a: Actions, wide: Boolean, modifier: Modifier) {
    val c = Bench.colors
    Column(modifier.background(c.ground)) {
        if (l.newer) Notice(Tone.Warn, "Only to be looked at", Modifier.padding(Gap.m), "A newer version of the program has written this list. Update this one to change it.")
        l.say?.let { Notice(Tone.Info, it, Modifier.padding(start = Gap.m, end = Gap.m, top = Gap.m), onClose = { a.shelf("heard") }) }
        for ((id, what, since) in l.due) Notice(Tone.Warn, what, Modifier.padding(start = Gap.m, end = Gap.m, top = Gap.m), since, listOf(Fix("Done", icon = Icons.Check) { a.shelf("remind_done", id) }))
        Column(Modifier.fillMaxWidth().background(c.panel).line(c.line, Side.Bottom).padding(horizontal = Gap.l, vertical = Gap.m), Arrangement.spacedBy(Gap.s)) {
            if (wide && l.part == PrintsPart.List) Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(Gap.m), Alignment.CenterVertically) { Parts(l, a, Modifier.width(280.dp)); Search(l, a, Modifier.weight(1f)) }
            else { Parts(l, a, Modifier.widthIn(max = 420.dp).fillMaxWidth()); if (l.part == PrintsPart.List) Search(l, a, Modifier.fillMaxWidth()) }
            if (l.part == PrintsPart.List) Filters(l.filters, l.filter) { a.shelf("filter", text = it) }
            if (l.part == PrintsPart.Sums) Segments(listOf("Month", "Printer", "Material"), listOf("month", "printer", "material").indexOf(l.by), { a.shelf("by", text = listOf("month", "printer", "material")[it]) }, Modifier.widthIn(max = 420.dp).fillMaxWidth())
        }
        when (l.part) {
            PrintsPart.List -> if (l.rows.isEmpty()) bench.parts.Empty(Icons.History, if (l.filters.none { it.count > 0 }) "What was printed" else "Nothing found", l.none, Modifier.weight(1f))
                else LazyColumn(Modifier.weight(1f).overKeys().fillMaxWidth()) {
                    items(l.rows, { it.id }) { r -> val i = l.rows.indexOf(r); if (i == 0 || l.rows[i - 1].day != r.day) Section(r.day.replaceFirstChar { it.uppercase() }, Modifier.fillMaxWidth().padding(start = Gap.l, top = if (i == 0) Gap.m else Gap.l, bottom = Gap.xs)); Line(r, r.id == l.open?.row?.id, wide, a) }
                    if (l.total > l.rows.size) item { Btn("Show more (${l.total - l.rows.size})", { a.shelf("more") }, Modifier.padding(Gap.l), kind = BtnKind.Quiet) }
                }
            PrintsPart.Sums -> Sums(l, a, wide)
            PrintsPart.Printers -> Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(Gap.l), Arrangement.spacedBy(Gap.l)) { if (l.machines.isEmpty()) Txt("The hours of each printer stand here when something was printed.", color = c.ink2); for (row in l.machines.chunked(if (wide) 2 else 1)) Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(Gap.l)) { for (m in row) key(m.name) { Box(Modifier.weight(1f)) { Machine(m, l.ideas, a) } }; if (wide && row.size == 1) Spacer(Modifier.weight(1f)) } }
        }
    }
}
@Composable private fun Parts(l: Prints, a: Actions, modifier: Modifier) = Segments(listOf("List", "Totals", "Printers"), l.part.ordinal, { a.shelf("part", text = PrintsPart.entries[it].name) }, modifier)
@Composable private fun Search(l: Prints, a: Actions, modifier: Modifier) = SearchField(l.search, { a.shelf("search", text = it) }, "Name, printer, filament or note", modifier, onClear = { a.shelf("search") })

private fun icon(tone: String): ImageVector = when (tone) { "good" -> Icons.Good; "bad" -> Icons.Failed; "warn" -> Icons.Stop; "info" -> Icons.Play; else -> Icons.Help }
@Composable private fun ink(tone: String): Color = Bench.colors.let { when (tone) { "good" -> it.good; "bad" -> it.bad; "warn" -> it.warn; "info" -> it.info; else -> it.ink2 } }

/** The picture of the plate, as it was; without one the sign of a part. */
@Composable
private fun PrintPicture(r: PrintRow, size: Dp) {
    val c = Bench.colors; val from = LocalPlatform.current
    val picture by produceState<ImageBitmap?>(null, r.id, r.picture) { value = if (r.picture) from.printPicture(r.id) else null }
    Box(Modifier.size(size).background(c.sceneGround, Corner.control).border(Bench.outline, c.line, Corner.control), Alignment.Center) { picture?.let { Image(it, null, Modifier.fillMaxSize().padding(2.dp)) } ?: Ico(Icons.Onplate, size = size * 0.42f, color = c.ink3) }
}

@Composable
private fun Line(r: PrintRow, on: Boolean, wide: Boolean, a: Actions) {
    val c = Bench.colors
    Row(Modifier.fillMaxWidth().line(c.line, Side.Bottom).press({ a.shelf("open", r.id) }, label = "${r.title}, ${r.day}, ${r.about}, ${r.word}", selected = if (on) true else null, fill = if (on) c.mainSoft else Color.Transparent, shape = RectangleShape).mark(on, c.signal, Side.Start, 3.dp).heightIn(min = 72.dp).padding(horizontal = Gap.l, vertical = 9.dp), verticalAlignment = Alignment.CenterVertically) {
        PrintPicture(r, 52.dp); Spacer(Modifier.width(Gap.m))
        Column(Modifier.weight(1f)) {
            Txt(r.title, style = Bench.type.strong, lines = 2); Txt(r.about, style = Bench.type.note, color = c.ink2, lines = 2)
            Row(Modifier.padding(top = 3.dp), verticalAlignment = Alignment.CenterVertically) { for (x in r.colors.take(5)) { Box(Modifier.size(10.dp).background(x, CircleShape).border(Bench.outline, c.edge, CircleShape)); Spacer(Modifier.width(3.dp)) }; Txt(listOfNotNull(r.grams, r.cost, r.pieces.ifEmpty { null }).joinToString("  ·  "), Modifier.padding(start = 3.dp), Bench.type.note, c.ink3, 1) }
        }
        Spacer(Modifier.width(Gap.s))
        // nobody said it yet: one touch is enough
        if (r.tone == "ask") Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) { if (wide) Txt(r.word, Modifier.padding(end = 6.dp), Bench.type.note, c.ink2, 1); IconBtn(Icons.Good, "Mark as good", { a.shelf("state", r.id, "good") }, color = c.good); IconBtn(Icons.Failed, "Mark as failed", { a.shelf("state", r.id, "failed") }, color = c.bad) }
        else Column(horizontalAlignment = Alignment.End) { Row(verticalAlignment = Alignment.CenterVertically) { Ico(icon(r.tone), size = 16.dp, color = ink(r.tone)); Txt(r.word, Modifier.padding(start = 5.dp), Bench.type.strong, ink(r.tone), 1) }; r.reason?.let { if (wide) Txt(it, style = Bench.type.note, color = c.ink3, lines = 1) } }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Detail(x: PrintOpen, a: Actions) {
    val c = Bench.colors; val r = x.row; val id = r.id
    Column(Modifier.fillMaxSize().background(c.panel).overKeys().verticalScroll(rememberScrollState())) {
        Row(Modifier.fillMaxWidth().background(c.ground).line(c.line, Side.Bottom).padding(Gap.l), verticalAlignment = Alignment.CenterVertically) {
            PrintPicture(r, 104.dp); Spacer(Modifier.width(Gap.l))
            Column(Modifier.weight(1f)) { Txt(r.title, style = Bench.type.title, lines = 3); if (r.pieces.isNotEmpty()) Txt(r.pieces, Modifier.padding(top = 2.dp), color = c.ink2); Row(Modifier.padding(top = 6.dp), verticalAlignment = Alignment.CenterVertically) { Ico(icon(r.tone), size = 18.dp, color = ink(r.tone)); Txt(listOfNotNull(r.word, r.reason).joinToString(": "), Modifier.padding(start = 6.dp), Bench.type.strong, ink(r.tone), 2) } }
        }
        if (r.state != "printing") Column(Modifier.padding(Gap.l), Arrangement.spacedBy(Gap.s)) {
            Txt("How did it go?", style = Bench.type.strong)
            val states = listOf("good" to "Good", "failed" to "Failed", "stopped" to "Stopped", "unknown" to "Not rated")
            Segments(states.map { it.second }, states.indexOfFirst { it.first == r.state }, { a.shelf("state", id, states[it].first) }, Modifier.fillMaxWidth())
            if (r.state == "failed") FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) { for ((k, n) in x.reasons) Btn(n, { a.shelf("reason", id, k) }, on = k == x.reason) }
            if (r.state == "failed" || r.state == "stopped") {
                Txt("How much was printed? That share is taken off the spool as an estimate.", Modifier.padding(top = Gap.xs), Bench.type.note, c.ink2)
                val steps = listOf(10, 25, 50, 75, 100); Segments(steps.map { "$it %" }, steps.indexOfFirst { it == x.part }, { a.shelf("part_of", id, "${steps[it]}") }, Modifier.fillMaxWidth())
            } else if (r.state == "unknown") Txt("Its filament is taken off the spools when you say that it was printed.", style = Bench.type.note, color = c.ink3)
        }
        Section("Filament", Modifier.fillMaxWidth().line(c.line, Side.Top).padding(start = Gap.l, top = Gap.l, bottom = Gap.xs))
        for (u in x.used) Row(Modifier.fillMaxWidth().press({ a.shelf("print_choose", id, "${u.slot}") }, label = "${u.name}, ${u.grams}, ${u.from}", shape = RectangleShape).heightIn(min = 52.dp).padding(horizontal = Gap.l, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.size(16.dp).background(u.color, CircleShape).border(Bench.outline, c.edge, CircleShape)); Spacer(Modifier.width(Gap.m)); Column(Modifier.weight(1f)) { Txt(u.name, lines = 1); Txt(u.from, style = Bench.type.note, color = c.ink3, lines = 2) }; Txt(u.grams, style = Bench.type.strong, lines = 1); Ico(Icons.Right, Modifier.padding(start = 6.dp), size = 16.dp, color = c.ink3)
        }
        Section("What it was", Modifier.fillMaxWidth().line(c.line, Side.Top).padding(start = Gap.l, top = Gap.l, bottom = Gap.xs))
        for (f in x.facts) Row(Modifier.fillMaxWidth().padding(horizontal = Gap.l, vertical = 5.dp)) { Txt(f.getOrElse(0) { "" }, Modifier.width(118.dp), Bench.type.body, c.ink3, 1); Txt(f.getOrElse(1) { "" }, Modifier.weight(1f), lines = 4) }
        Column(Modifier.fillMaxWidth().padding(Gap.l), Arrangement.spacedBy(Gap.s)) {
            ShelfFieldRow(x.note, a)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(Gap.s), verticalArrangement = Arrangement.spacedBy(Gap.s)) { if (x.project) Btn("Print again", { a.shelf("again", id) }, icon = Icons.Refresh); Btn("Delete this print", { a.shelf("print_delete", id) }, icon = Icons.Trash, kind = BtnKind.Danger) }
            if (!x.project) Txt("The project was not saved, so it cannot be opened from here.", style = Bench.type.note, color = c.ink3)
        }
    }
}

@Composable
private fun ColumnScope.Sums(l: Prints, a: Actions, wide: Boolean) {
    val c = Bench.colors
    if (l.sums.isEmpty()) { bench.parts.Empty(Icons.History, "No totals yet", "They stand here when something was printed.", Modifier.weight(1f)); return }
    LazyColumn(Modifier.weight(1f).fillMaxWidth()) {
        if (wide) item { Row(Modifier.fillMaxWidth().line(c.line, Side.Bottom).padding(horizontal = Gap.l, vertical = 8.dp)) { Spacer(Modifier.weight(1f)); for (n in listOf("Hours", "Filament", "Cost")) Txt(n, Modifier.width(128.dp), Bench.type.note, c.ink3, 1, TextAlign.End) } }
        items(l.sums, { it.id }) { x ->
            Row(Modifier.fillMaxWidth().line(c.line, Side.Bottom).press({ a.shelf("filter", text = x.id) }, label = "${x.name}: ${x.about}, ${x.hours}, ${x.grams}, ${x.cost}", shape = RectangleShape).heightIn(min = 60.dp).padding(horizontal = Gap.l, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) { Txt(x.name, style = Bench.type.strong, lines = 1); Txt(x.about, style = Bench.type.note, color = c.ink2, lines = 1); if (!wide) Txt("${x.hours}  ·  ${x.grams}", style = Bench.type.note, color = c.ink3, lines = 1) }
                if (wide) for (v in listOf(x.hours, x.grams)) Txt(v, Modifier.width(128.dp), Bench.type.body, c.ink2, 1, TextAlign.End); Txt(x.cost, Modifier.width(if (wide) 128.dp else 96.dp), Bench.type.strong, lines = 1, align = TextAlign.End)
            }
        }
    }
}

/** The hours of a printer and of its nozzle, and what is to be done after so many of them. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Machine(m: PrintMachine, ideas: List<Pair<String, Int>>, a: Actions) {
    val c = Bench.colors; var add by remember { mutableStateOf(false) }; var text by remember { mutableStateOf("") }; var hours by remember { mutableStateOf("200") }
    Column(Modifier.widthIn(max = 720.dp).fillMaxWidth().background(c.panel, Corner.control).border(Bench.outline, c.line, Corner.control)) {
        Row(Modifier.fillMaxWidth().padding(Gap.l), verticalAlignment = Alignment.CenterVertically) { Ico(Icons.Printer, size = 26.dp); Spacer(Modifier.width(Gap.m)); Txt(m.name, Modifier.weight(1f), Bench.type.title, lines = 2); Txt(m.hours, style = Bench.type.value, lines = 1) }
        for ((size, t) in m.nozzles) Row(Modifier.fillMaxWidth().line(c.line, Side.Top).heightIn(min = 52.dp).padding(start = Gap.l, end = Gap.l), verticalAlignment = Alignment.CenterVertically) { Ico(Icons.Nozzle, size = 18.dp, color = c.ink3); Txt(t, Modifier.weight(1f).padding(start = Gap.m), lines = 2); Btn("Replaced", { a.shelf("nozzle_new", m.name, size) }, icon = Icons.Check) }
        for (r in m.reminders) Column(Modifier.fillMaxWidth().line(c.line, Side.Top).padding(start = Gap.l, end = Gap.xs, top = Gap.s, bottom = Gap.m)) {
            Row(verticalAlignment = Alignment.CenterVertically) { if (r.due) { Ico(Icons.Warn, size = 16.dp, color = c.warn); Spacer(Modifier.width(6.dp)) }; Column(Modifier.weight(1f)) { Txt(r.text, style = Bench.type.strong, lines = 2); Txt(r.about, style = Bench.type.note, color = if (r.due) c.warn else c.ink2, lines = 1) }; Btn("Done", { a.shelf("remind_done", r.id) }, icon = Icons.Check); IconBtn(Icons.Trash, "Delete this reminder", { a.shelf("remind_delete", r.id) }, color = c.ink2) }
            Box(Modifier.padding(top = Gap.s, end = Gap.m).fillMaxWidth().height(4.dp).background(c.line, Corner.mark)) { if (r.share > 0) Box(Modifier.fillMaxWidth(r.share / 100f).fillMaxHeight().background(if (r.due) c.warn else c.ink2, Corner.mark)) }
            Box(Modifier.padding(top = Gap.xs, end = Gap.m)) { ShelfFieldRow(r.hours, a) }
        }
        if (!add) Row(Modifier.fillMaxWidth().line(c.line, Side.Top).padding(Gap.xs)) { Btn("Add a reminder", { add = true; text = "" }, icon = Icons.Timer, kind = BtnKind.Quiet) }
        else Column(Modifier.fillMaxWidth().line(c.line, Side.Top).padding(Gap.l), Arrangement.spacedBy(Gap.s)) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) { for ((n, h) in ideas) Btn(n, { text = n; hours = "$h" }, on = n == text) }
            Row(horizontalArrangement = Arrangement.spacedBy(Gap.s), verticalAlignment = Alignment.CenterVertically) { FormField(text, "What is to be done", { text = it }, Modifier.weight(1f), hint = "What is to be done"); FormField(hours, "Every how many hours", { hours = it }, Modifier.width(104.dp), "h", true) }
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(Gap.s, Alignment.End)) { Btn("Not now", { add = false }, kind = BtnKind.Quiet); Btn("Remind me", { a.shelf("remind", m.name, "$hours $text"); add = false }, icon = Icons.Check, enabled = text.isNotBlank()) }
        }
    }
}
