package bench.screens

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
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
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import bench.icons.Ico
import bench.icons.Icons
import bench.model.Actions
import bench.model.ShelfField
import bench.model.ShelfFilter
import bench.model.SpoolForm
import bench.model.SpoolOpen
import bench.model.SpoolRow
import bench.model.Spools
import bench.model.UiState
import bench.parts.Btn
import bench.parts.BtnKind
import bench.parts.Fix
import bench.parts.FormField
import bench.parts.IconBtn
import bench.parts.MainAction
import bench.parts.Menu
import bench.parts.MenuItem
import bench.parts.Notice
import bench.parts.NumberField
import bench.parts.PanelHead
import bench.parts.Pick
import bench.parts.SearchField
import bench.parts.Section
import bench.parts.Segments
import bench.parts.Swatch
import bench.parts.SwitchRow
import bench.parts.TextField
import bench.parts.Tone
import bench.parts.Txt
import bench.parts.floating
import bench.parts.mark
import bench.parts.press
import bench.parts.solid
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Frame
import bench.theme.Gap
import bench.theme.Side
import bench.theme.line
import kotlin.math.sqrt

/** "My spools": what is at home, how much is left of it, and where it hangs. */
@Composable
fun SpoolsPage(s: UiState, a: Actions) {
    val l = s.spools ?: Spools(); val open = l.open
    PageFrame("My spools", a::back, end = { SpoolTools(l, a) }) { lanes ->
        val c = Bench.colors
        val wide = lanes.width >= 840.dp && lanes.frame != Frame.Low
        if (wide) Row(Modifier.fillMaxSize()) {
            SpoolList(l, a, true, Modifier.weight(1f).fillMaxHeight())
            Box(Modifier.width(if (lanes.width >= 1200.dp) 440.dp else 392.dp).fillMaxHeight().background(c.panel).line(c.line, Side.Start)) {
                if (open != null) key(open.row.id) { SpoolDetail(l, open, a, false) } else if (l.total > 0) bench.parts.Empty(Icons.Spool, "No spool is open", "Touch one in the list to see and change it.")
            }
        } else if (open != null) key(open.row.id) { SpoolDetail(l, open, a, true) } else SpoolList(l, a, false, Modifier.fillMaxSize())
    }
    // over the whole page, also over its strip
    if (l.form != null || l.limits != null) Window(open = true) { lanes, bars -> Box(Modifier.fillMaxSize()) {
        val c = Bench.colors; val close = { a.shelf(if (l.form != null) "form-close" else "limits-close") }; bench.parts.Veil(close, Modifier.fillMaxSize())
        Column((if (lanes.frame == Frame.Phone) Modifier.align(Alignment.BottomCenter).fillMaxWidth().background(c.panel, Corner.sheet).line(c.line, Side.Top).padding(bottom = bars.bottom) else Modifier.align(Alignment.Center).padding(top = bars.top + Gap.s, bottom = bars.bottom + Gap.s).widthIn(max = 460.dp).fillMaxWidth().floating(c.edge)).solid().heightIn(max = if (lanes.frame == Frame.Phone) lanes.height * 0.88f else lanes.height - Gap.l).semantics { paneTitle = if (l.form != null) "Add a spool" else "Running low" }) {
            l.form?.let { f -> key(f.title, f.slot) { AddForm(l, f, a, close) } } ?: l.limits?.let { Limits(it, a, close) }
        }
    } }
}

@Composable
private fun SpoolTools(l: Spools, a: Actions) {
    var more by remember { mutableStateOf(false) }
    IconBtn(Icons.Undo, l.undo?.let { "Take back: $it" } ?: "Take back", { a.shelf("undo") }, enabled = l.undo != null)
    Box { IconBtn(Icons.More, "More", { more = true }); Menu(more, { more = false }, listOf(
        MenuItem("Save as a table (CSV)", Icons.Download, enabled = l.rows.isNotEmpty() || l.filters.isNotEmpty()) { a.shelf("csv") }, MenuItem("Add from a table or a copy", Icons.Upload, enabled = !l.newer) { a.shelf("import") }, MenuItem("Save a copy of spools and prints", Icons.Save) { a.shelf("backup") },
        MenuItem("When it runs low", Icons.Gauge, enabled = !l.newer) { a.shelf("limits") }, MenuItem("Spoolman", Icons.Wifi, enabled = !l.newer) { a.shelf("spoolman") },
        MenuItem.LINE, MenuItem("Prints", Icons.History) { a.page(bench.model.Page.Prints) }, MenuItem("What it costs", Icons.Coins) { a.page(bench.model.Page.Cost) })) }
    Btn("Add", { a.shelf("new", l.chosen.firstOrNull()?.slot?.toString().orEmpty()) }, Modifier.padding(start = Gap.xs, end = Gap.s), icon = Icons.Plus, enabled = !l.newer)
}

@Composable
private fun SpoolList(l: Spools, a: Actions, wide: Boolean, modifier: Modifier) {
    val c = Bench.colors
    Column(modifier.background(c.ground)) {
        if (l.newer) Notice(Tone.Warn, "Only to be looked at", Modifier.padding(Gap.m), "A newer version of the program has written this list. Update this one to change it.")
        l.say?.let { Notice(Tone.Info, it, Modifier.padding(start = Gap.m, end = Gap.m, top = Gap.m), onClose = { a.shelf("heard") }) }
        if (l.filters.any { it.count > 0 }) Column(Modifier.fillMaxWidth().background(c.panel).line(c.line, Side.Bottom).padding(horizontal = Gap.l, vertical = Gap.m), Arrangement.spacedBy(Gap.s)) {
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(Gap.s), Alignment.CenterVertically) {
                SearchField(l.search, { a.shelf("search", text = it) }, "Brand, color, number or note", Modifier.weight(1f), onClear = { a.shelf("search") })
                var sort by remember { mutableStateOf(false) }; val names = listOf("number" to "Newest first", "name" to "By name", "left" to "Least left first")
                Box { if (wide) Pick(names.firstOrNull { it.first == l.sort }?.second ?: names[0].second, { sort = true }, Modifier.width(172.dp), "Order") else IconBtn(Icons.Seq, "Order", { sort = true }); Menu(sort, { sort = false }, names.map { (id, n) -> MenuItem(n, on = id == l.sort) { a.shelf("sort", text = id) } }) }
            }
            Filters(l.filters, l.filter) { a.shelf("filter", text = it) }
        }
        val none = l.filters.none { it.count > 0 }
        if (l.rows.isEmpty()) bench.parts.Empty(Icons.Spool, if (none) "What filament is at home?" else "Nothing found", l.none, Modifier.weight(1f)) { if (none && !l.newer) { val here = l.chosen.firstOrNull(); Btn(if (here != null) "Add the loaded filament" else "Add a spool", { a.shelf("new", here?.slot?.toString().orEmpty(), "here") }, icon = Icons.Plus); if (here != null) Txt(here.name, Modifier.padding(top = Gap.xs), Bench.type.note, c.ink3, 1) } }
        else LazyColumn(Modifier.weight(1f).fillMaxWidth()) {
            items(l.rows, { it.id }) { SpoolLine(it, it.id == l.open?.row?.id, wide) { a.shelf("open", it.id) } }
            if (l.total > l.rows.size) item { Btn("Show more (${l.total - l.rows.size})", { a.shelf("more") }, Modifier.padding(Gap.l), kind = BtnKind.Quiet) }
        }
        if (l.sum.isNotEmpty()) Row(Modifier.fillMaxWidth().background(c.panel).line(c.line, Side.Top).heightIn(min = 44.dp).padding(horizontal = Gap.l), verticalAlignment = Alignment.CenterVertically) {
            Txt(l.sum, Modifier.weight(1f), Bench.type.note, c.ink2, 2)
        }
    }
}

/** Filters in one row that can be pushed aside; the chosen one is marked by its edge, not by its color alone. */
@Composable
internal fun Filters(l: List<ShelfFilter>, now: String, onPick: (String) -> Unit) {
    val c = Bench.colors
    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), Arrangement.spacedBy(6.dp)) {
        for (f in l) { val on = f.id == now
            Row(Modifier.press({ onPick(f.id) }, label = "${f.name}: ${f.count}", selected = on, fill = if (on) c.mainSoft else Color.Transparent, edge = if (on) c.signal else c.line).heightIn(min = 36.dp).padding(horizontal = 11.dp), verticalAlignment = Alignment.CenterVertically) {
                if (f.id == "low") { Ico(Icons.Warn, size = 15.dp, color = c.warn); Spacer(Modifier.width(5.dp)) }
                Txt(f.name, style = Bench.type.note, color = c.ink, lines = 1); Txt("${f.count}", Modifier.padding(start = 6.dp), Bench.type.note, c.ink3, 1)
            } }
    }
}

@Composable
private fun SpoolLine(x: SpoolRow, on: Boolean, wide: Boolean, onOpen: () -> Unit) {
    val c = Bench.colors
    Row(Modifier.fillMaxWidth().line(c.line, Side.Bottom).press(onOpen, label = "Spool ${x.number}, ${x.title}, ${x.about}, ${x.left}${if (x.low) ", running low" else ""}", selected = if (on) true else null, fill = if (on) c.mainSoft else Color.Transparent, shape = RectangleShape).mark(on, c.signal, Side.Start, 3.dp)
        .heightIn(min = 64.dp).padding(horizontal = Gap.l, vertical = 9.dp), verticalAlignment = Alignment.CenterVertically) {
        SpoolDisc(x.color, x.share / 100f, 40.dp); Spacer(Modifier.width(Gap.m))
        Column(Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) { SpoolNumber(x.number); Spacer(Modifier.width(7.dp)); Txt(x.title, style = Bench.type.strong, color = if (x.gone) c.ink2 else c.ink, lines = 1) }
            Txt(listOfNotNull(x.about, x.place, x.note.ifEmpty { null }).joinToString("  ·  "), Modifier.padding(top = 1.dp), Bench.type.note, c.ink2, 1)
        }
        Spacer(Modifier.width(Gap.m))
        Column(Modifier.width(if (wide) 210.dp else 104.dp), horizontalAlignment = Alignment.End) {
            Row(verticalAlignment = Alignment.Bottom) {
                if (wide && x.low) { Ico(Icons.Warn, Modifier.padding(bottom = 2.dp), size = 15.dp, color = c.warn); Txt("Running low", Modifier.padding(start = 4.dp, end = 10.dp, bottom = 1.dp), Bench.type.note, c.warn, 1) }
                else if (x.low) Ico(Icons.Warn, Modifier.padding(end = 5.dp, bottom = 2.dp), size = 15.dp, color = c.warn, label = "Running low")
                Txt(if (x.gone) "Used up" else x.left, style = Bench.type.strong, color = if (x.gone) c.ink3 else c.ink, lines = 1); if (wide && !x.gone) Txt(" ${x.of}", style = Bench.type.note, color = c.ink3, lines = 1)
            }
            Spacer(Modifier.height(6.dp)); LeftBar(x, Modifier.fillMaxWidth(), 4.dp)
        }
    }
}

/** The number on the label of the spool. */
@Composable
internal fun SpoolNumber(n: Int) { val c = Bench.colors; Box(Modifier.border(1.dp, c.edge, Corner.mark).padding(horizontal = 5.dp)) { Txt("$n", style = Bench.type.small, color = c.ink2, lines = 1) } }

@Composable
private fun LeftBar(x: SpoolRow, modifier: Modifier, height: Dp) { val c = Bench.colors; Box(modifier.height(height).background(c.line, Corner.mark)) { if (x.share > 0) Box(Modifier.fillMaxWidth(x.share / 100f).fillMaxHeight().background(if (x.gone) c.ink3 else if (x.low) c.warn else c.ink2, Corner.mark)) } }

/** A spool from the side: the flange, the hub, and between them as much filament as is left. */
@Composable
fun SpoolDisc(color: Color, share: Float, size: Dp, modifier: Modifier = Modifier) {
    val c = Bench.colors
    Canvas(modifier.size(size)) {
        val o = Offset(this.size.width / 2, this.size.height / 2); val thin = 1.dp.toPx(); val r = this.size.width / 2 - thin; val hub = r * 0.3f
        drawCircle(c.field, r, o); drawCircle(c.edge, r, o, style = Stroke(thin))
        // the area of the ring is what is left, as on a real one; the last grams keep enough of it to see the color
        val out = r * 0.9f; val least = r * 0.56f; val full = sqrt(least * least + share.coerceIn(0f, 1f) * (out * out - least * least))
        if (share > 0.004f) { drawCircle(color, full, o); drawCircle(c.edge, full, o, style = Stroke(thin)) }
        drawCircle(c.panel, hub, o); drawCircle(c.edge, hub, o, style = Stroke(thin))
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SpoolDetail(l: Spools, x: SpoolOpen, a: Actions, alone: Boolean) {
    val c = Bench.colors; val r = x.row; val id = r.id
    Column(Modifier.fillMaxSize().background(c.panel).verticalScroll(rememberScrollState())) {
        Column(Modifier.fillMaxWidth().background(c.ground).line(c.line, Side.Bottom).padding(Gap.l), Arrangement.spacedBy(Gap.m)) {
            if (alone) l.say?.let { Notice(Tone.Info, it, onClose = { a.shelf("heard") }) }
            Row(verticalAlignment = Alignment.CenterVertically) {
                SpoolDisc(r.color, r.share / 100f, 84.dp); Spacer(Modifier.width(Gap.l))
                Column(Modifier.weight(1f)) {
                    Row(verticalAlignment = Alignment.CenterVertically) { SpoolNumber(r.number); Spacer(Modifier.width(8.dp)); Txt(r.title, style = Bench.type.title, lines = 2) }
                    Txt(r.about, Modifier.padding(top = 1.dp), color = c.ink2, lines = 1)
                    // with pounds beside the kilograms both may be too long for one line
                    androidx.compose.foundation.layout.FlowRow(Modifier.padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) { Txt(if (r.gone) "Used up" else r.left, style = Bench.type.large, lines = 1); Txt(r.of, Modifier.align(Alignment.Bottom).padding(bottom = 3.dp), color = c.ink3, lines = 1) }
                }
            }
            LeftBar(r, Modifier.fillMaxWidth(), 8.dp)
            if (r.low || x.others.isNotEmpty()) Row(verticalAlignment = Alignment.CenterVertically) { if (r.low) { Ico(Icons.Warn, size = 16.dp, color = c.warn); Txt("Running low. ", Modifier.padding(start = 5.dp), Bench.type.note, c.warn) }; Txt(x.others, style = Bench.type.note, color = c.ink2) }
        }
        if (r.gone) Column(Modifier.padding(Gap.l)) { Notice(Tone.Info, "This spool is used up", text = "It stays here for the prints that were made with it.", fixes = listOf(Fix("There is still some on it", icon = Icons.Undo) { a.shelf("gone", id, "0") })) }
        else Column(Modifier.padding(Gap.l), Arrangement.spacedBy(Gap.s)) {
            if (l.chosen.isNotEmpty()) {
                var where by remember { mutableStateOf(false) }; val now = l.chosen.firstOrNull { it.spool == id }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f).padding(end = Gap.m)) { Txt("Loaded in"); Txt(l.printer, style = Bench.type.note, color = c.ink3, lines = 1) }
                    Box(Modifier.width(208.dp)) { Pick(now?.let { "Filament ${it.slot}" } ?: if (r.place != null) "Another printer" else "Not loaded", { where = true }, Modifier.fillMaxWidth(), "Loaded in"); Menu(where, { where = false }, l.chosen.map { p -> MenuItem("${p.slot}  ${p.name}", on = p.slot == now?.slot) { a.shelf("hang", id, "${p.slot}") } } + listOf(MenuItem.LINE, MenuItem("Not loaded", on = r.place == null) { a.shelf("hang", id, "0") })) }
                }
            }
            x.price?.let { ShelfFieldRow(it, a) }
            ShelfFieldRow(x.weigh, a)
            x.usual?.let { (text, list) -> Column { Txt(text, style = Bench.type.note, color = c.ink2); FlowRow(Modifier.padding(top = Gap.xs), horizontalArrangement = Arrangement.spacedBy(Gap.s)) { for ((g, n) in list) Btn(n, { a.shelfSet("$id:usual", g) }) } } }
            FlowRow(Modifier.padding(top = Gap.xs), horizontalArrangement = Arrangement.spacedBy(Gap.s), verticalArrangement = Arrangement.spacedBy(Gap.s)) {
                var copies by remember { mutableStateOf(false) }
                Btn("Dried today", { a.shelf("today", id, "dried") }, icon = Icons.Thermo); Btn("Opened today", { a.shelf("today", id, "opened") }, icon = Icons.Package)
                Box { Btn("Add more like this", { copies = true }, icon = Icons.Copies, end = Icons.Down); Menu(copies, { copies = false }, (1..5).map { n -> MenuItem(if (n == 1) "One more" else "$n more") { a.shelf("copy", id, "$n") } }) }
                Btn("Used up", { a.shelf("gone", id, "1") }, icon = Icons.Check)
                if (l.labels) Btn("Print a label", { a.shelf("label", id) }, icon = Icons.Text)
            }
            x.from?.let { Txt(it, Modifier.padding(top = Gap.xs), Bench.type.note, c.ink3) }
        }
        for ((name, fields) in x.fields) { Section(name, Modifier.fillMaxWidth().line(c.line, Side.Top).padding(start = Gap.l, top = Gap.l, bottom = Gap.xs)); Column(Modifier.padding(start = Gap.l, end = Gap.l, bottom = Gap.l), Arrangement.spacedBy(Gap.s)) { for (f in fields) ShelfFieldRow(f, a, r.color) } }
        if (x.prints.isNotEmpty()) { Section("Printed with it", Modifier.fillMaxWidth().line(c.line, Side.Top).padding(start = Gap.l, top = Gap.l, bottom = Gap.xs)); Column(Modifier.padding(horizontal = Gap.l)) { for (p in x.prints) Row(Modifier.fillMaxWidth().line(c.line, Side.Bottom).heightIn(min = 40.dp), verticalAlignment = Alignment.CenterVertically) { Txt(p.getOrElse(0) { "" }, Modifier.weight(1f), lines = 1); Txt(p.getOrElse(1) { "" }, Modifier.padding(horizontal = Gap.m), Bench.type.note, c.ink3, 1); Txt(p.getOrElse(2) { "" }, style = Bench.type.strong, lines = 1) } } }
        Btn("Delete this spool", { a.shelf("delete", id) }, Modifier.padding(Gap.l), icon = Icons.Trash, kind = BtnKind.Danger)
    }
}

private val USUAL = listOf("#FFFFFF" to "White", "#101010" to "Black", "#808080" to "Gray", "#D32F2F" to "Red", "#F57C00" to "Orange", "#FBC02D" to "Yellow", "#388E3C" to "Green", "#1976D2" to "Blue", "#7B1FA2" to "Purple", "#EC407A" to "Pink", "#6D4C41" to "Brown", "#D7CCB0" to "Beige")

/** A value with its question; what is wrong with it is said below. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun ShelfFieldRow(f: ShelfField, a: Actions, color: Color = Color.Unspecified) {
    val c = Bench.colors
    var wrong by remember(f.id, f.value) { mutableStateOf<String?>(null) }
    val put = { t: String -> wrong = a.shelfSet(f.id, t); wrong == null }
    val side = f.kind == "number" || f.kind == "day" || f.kind == "color"
    Column {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f).padding(end = Gap.m)) { Txt(f.label, lines = 2); if (f.hint.isNotEmpty()) Txt(f.hint, style = Bench.type.note, color = c.ink3, lines = 2) }
            when (f.kind) {
                "number" -> NumberField(f.value, f.unit, f.label, put, width = 136.dp, asTyped = true, keep = true)
                "day" -> { if (f.value.isEmpty()) Btn("Today", { put("today") }, kind = BtnKind.Quiet); TextField(f.value, f.label, put, Modifier.width(128.dp), hint = "Not yet", keep = true) }
                "color" -> { Swatch(color, size = 28.dp); Spacer(Modifier.width(Gap.s)); TextField(f.value, f.label, put, Modifier.width(100.dp), keep = true) }
                else -> TextField(f.value, f.label, put, Modifier.width(208.dp), hint = "–", keep = true)
            }
        }
        if (f.kind == "color") UsualColors(f.value, Modifier.padding(top = Gap.s)) { put(it) }
        wrong?.let { Row(Modifier.padding(top = 2.dp), verticalAlignment = Alignment.CenterVertically) { Ico(Icons.Warn, size = 14.dp, color = c.bad); Spacer(Modifier.width(4.dp)); Txt(it, style = Bench.type.note, color = c.bad) } }
    }
}

/** A dozen colors filament often has, to be touched instead of typed. */
@Composable
private fun UsualColors(now: String, modifier: Modifier = Modifier, size: Dp = 28.dp, onPick: (String) -> Unit) {
    val c = Bench.colors
    androidx.compose.foundation.layout.BoxWithConstraints(modifier.fillMaxWidth()) {
        val cols = if (maxWidth >= 390.dp) 12 else 6
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) { for (row in USUAL.chunked(cols)) Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(6.dp)) { for ((h, n) in row) { val on = h.equals(now, true); Box(Modifier.weight(1f).press({ onPick(h) }, label = n, selected = if (on) true else null, edge = if (on) c.signal else c.edge, edgeWidth = if (on) 2.dp else 1.dp, fill = hex(h), shape = Corner.mark).height(size)) } } }
    }
}
private fun hex(h: String): Color = h.removePrefix("#").take(6).toLongOrNull(16)?.takeIf { h.removePrefix("#").length >= 6 }?.let { Color(0xFF000000 or it) } ?: Color(0xFF808080)

/** A new spool in three answers: color, price, weight. All else is known from the filament, or can wait. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ColumnScope.AddForm(l: Spools, f: SpoolForm, a: Actions, onClose: () -> Unit) {
    val c = Bench.colors
    var color by remember { mutableStateOf(f.color) }; var price by remember { mutableStateOf(f.price.value) }; var full by remember { mutableStateOf(f.full.value) }; var count by remember { mutableStateOf(1) }; var hang by remember { mutableStateOf(f.hangs) }; var wrong by remember { mutableStateOf<Pair<String, String>?>(null) }
    @Composable fun said(field: String) = wrong?.takeIf { it.first == field }?.let { Row(Modifier.padding(top = 2.dp), verticalAlignment = Alignment.CenterVertically) { Ico(Icons.Warn, size = 14.dp, color = c.bad); Spacer(Modifier.width(4.dp)); Txt(it.second, style = Bench.type.note, color = c.bad) } }
    PanelHead("Add a spool", Modifier.line(c.line, Side.Bottom)) { IconBtn(Icons.Close, "Close", onClose, color = c.ink2) }
    Column(Modifier.weight(1f, false).verticalScroll(rememberScrollState()).padding(Gap.l), Arrangement.spacedBy(Gap.m)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            SpoolDisc(hex(color), 1f, 52.dp); Spacer(Modifier.width(Gap.m))
            var which by remember { mutableStateOf(false) }
            Box(Modifier.weight(1f)) { Pick(f.title, { which = true }, Modifier.fillMaxWidth(), "Filament", note = if (f.slot > 0) "Filament ${f.slot} of the project" else "Its name can be entered later"); Menu(which, { which = false }, l.chosen.map { x -> MenuItem("${x.slot}  ${x.name}", on = x.slot == f.slot) { a.shelf("new", "${x.slot}") } } + listOf(MenuItem.LINE, MenuItem("Another filament", Icons.Pencil, on = f.slot == 0) { a.shelf("new") })) }
        }
        Column { Row(verticalAlignment = Alignment.CenterVertically) { Txt("Color", Modifier.weight(1f)); FormField(color, "Color", { color = it; wrong = null }, Modifier.width(112.dp), wrong = wrong?.first == "color") }; UsualColors(color, Modifier.padding(top = Gap.xs), 32.dp) { color = it; wrong = null }; said("color") }
        Column { Row(verticalAlignment = Alignment.CenterVertically) { Column(Modifier.weight(1f).padding(end = Gap.m)) { Txt(f.price.label); if (f.price.hint.isNotEmpty()) Txt(f.price.hint, style = Bench.type.note, color = c.ink3, lines = 2) }; FormField(price, f.price.label, { price = it; wrong = null }, Modifier.width(132.dp), f.price.unit, true, wrong?.first == "price") }; said("price") }
        Column { Row(verticalAlignment = Alignment.CenterVertically) { Txt(f.full.label, Modifier.weight(1f)); FormField(full, f.full.label, { full = it; wrong = null }, Modifier.width(132.dp), f.full.unit, true, wrong?.first == "full") }
            FlowRow(Modifier.padding(top = Gap.xs), horizontalArrangement = Arrangement.spacedBy(6.dp)) { for ((v, n) in f.weights) Btn(n, { full = v; wrong = null }, on = v == full) }; said("full") }
        Row(verticalAlignment = Alignment.CenterVertically) { Txt("How many of these", Modifier.weight(1f)); Segments(listOf("1", "2", "3", "4", "5"), count - 1, { count = it + 1 }, Modifier.width(220.dp)) }
        if (f.slot > 0) Box(Modifier.border(1.dp, c.line, Corner.control)) { SwitchRow(if (count > 1) "One of them is loaded in filament ${f.slot} now" else "It is loaded in filament ${f.slot} now", hang, { hang = it }, check = true) }
    }
    Row(Modifier.fillMaxWidth().line(c.line, Side.Top).padding(Gap.m), Arrangement.spacedBy(Gap.s, Alignment.End), Alignment.CenterVertically) {
        Btn("Not now", onClose, kind = BtnKind.Quiet); MainAction(if (count == 1) "Add it" else "Add $count of these", { wrong = a.spoolAdd(color, price, full, count, hang && f.slot > 0) }, Modifier.widthIn(min = 190.dp), Icons.Plus)
    }
}

/** Below which weight a filament runs low: one number for all, another one where it is wanted. */
@Composable
private fun ColumnScope.Limits(l: List<ShelfField>, a: Actions, onClose: () -> Unit) {
    val c = Bench.colors
    PanelHead("When it runs low", Modifier.line(c.line, Side.Bottom)) { IconBtn(Icons.Close, "Close", onClose, color = c.ink2) }
    Column(Modifier.weight(1f, false).verticalScroll(rememberScrollState()).padding(Gap.l), Arrangement.spacedBy(Gap.s)) {
        Txt("Less than this is marked as running low. An empty field takes the number for every material.", style = Bench.type.note, color = c.ink2)
        for (f in l) ShelfFieldRow(f, a)
    }
    Row(Modifier.fillMaxWidth().line(c.line, Side.Top).padding(Gap.m), Arrangement.End) { Btn("Done", onClose, icon = Icons.Check) }
}
