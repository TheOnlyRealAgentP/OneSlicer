package bench.screens

import bench.parts.overKeys
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import bench.parts.Switch
import androidx.compose.ui.semantics.Role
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import bench.icons.Ico
import bench.icons.Icons
import bench.model.Actions
import bench.model.Cost
import bench.model.CostField
import bench.model.CostItem
import bench.model.Mode
import bench.model.UiState
import bench.parts.Btn
import bench.parts.BtnKind
import bench.parts.Fix
import bench.parts.Hair
import bench.parts.Menu
import bench.parts.MenuItem
import bench.parts.Notice
import bench.parts.NumberField
import bench.parts.Pick
import bench.parts.Section
import bench.parts.Tone
import bench.parts.Txt
import bench.parts.press
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Frame
import bench.theme.Gap
import bench.theme.Side
import bench.theme.line

/** "What it costs": the total and where it goes; each number can be changed where it stands. */
@Composable
fun CostPage(s: UiState, a: Actions) = PageFrame("What it costs", a::back) { lanes ->
    val c = Bench.colors
    val cost = s.cost
    if (cost == null || cost.none != null) { bench.parts.Empty(Icons.Slice, "Not sliced yet", cost?.none ?: "Slice the plate first. Then its cost can be worked out.", Modifier.fillMaxSize()); return@PageFrame }
    val wide = lanes.width >= 840.dp && lanes.frame != Frame.Low
    if (wide) Row(Modifier.fillMaxSize()) {
        Column(Modifier.weight(1f).fillMaxHeight().background(c.ground).overKeys().verticalScroll(rememberScrollState()).padding(Gap.xl), Arrangement.spacedBy(Gap.l)) { Total(cost, a, true, s.slicing); More(cost, a) }
        Column(Modifier.weight(1.1f).fillMaxHeight().line(c.line, Side.Start).overKeys().verticalScroll(rememberScrollState())) { Items(s, cost, a) }
    } else Column(Modifier.fillMaxSize().overKeys().verticalScroll(rememberScrollState())) {
        Column(Modifier.fillMaxWidth().background(c.ground).line(c.line, Side.Bottom).padding(Gap.l), Arrangement.spacedBy(Gap.m)) { Total(cost, a, false, s.slicing) }
        Items(s, cost, a)
        Column(Modifier.padding(Gap.l), Arrangement.spacedBy(Gap.l)) { More(cost, a) }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ColumnScope.Total(cost: Cost, a: Actions, wide: Boolean, slicing: Int?) {
    val c = Bench.colors
    Column {
        Txt(cost.total, style = if (wide) Bench.type.large.copy(fontSize = Bench.type.large.fontSize * 1.35f, lineHeight = Bench.type.large.lineHeight * 1.35f) else Bench.type.large, lines = 1)
        Txt(cost.about, Modifier.padding(top = 2.dp), color = c.ink2, lines = 2)
        if (cost.missing.isNotEmpty()) Row(Modifier.padding(top = Gap.xs), verticalAlignment = Alignment.CenterVertically) { Ico(Icons.Warn, size = 18.dp, color = c.warn); Spacer(Modifier.width(6.dp)); Txt(cost.missing, style = Bench.type.body, color = c.ink) }
        cost.each?.let { Txt(it, Modifier.padding(top = Gap.xs), color = c.ink2) }
    }
    if (cost.bar.isNotEmpty()) Column(verticalArrangement = Arrangement.spacedBy(Gap.s)) {
        Row(Modifier.fillMaxWidth().height(if (wide) 22.dp else 18.dp), Arrangement.spacedBy(2.dp)) { for (b in cost.bar) Box(Modifier.weight(b.share.coerceAtLeast(0.6f)).fillMaxHeight().background(c.role(b.role), Corner.mark)) }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(Gap.l), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            for (b in cost.bar) Row(verticalAlignment = Alignment.CenterVertically) { Box(Modifier.size(10.dp).background(c.role(b.role), Corner.mark)); Spacer(Modifier.width(6.dp)); Txt("${b.name} ${b.percent}", style = Bench.type.note, color = c.ink2, lines = 1) }
        }
    }
    if (slicing != null) Notice(Tone.Info, "Slicing, $slicing %", text = "The numbers follow when it is done.")
    else if (cost.old.isNotEmpty()) Notice(Tone.Info, "These are older numbers", text = cost.old, fixes = listOf(Fix("Slice again", true, Icons.Slice) { a.fix("slice-cost") }))
    for ((slot, t) in cost.short) Notice(Tone.Warn, "Not enough on the spool", text = t, fixes = listOf(Fix("Change the spool", false, Icons.Spool) { a.shelf("choose", "$slot") }))
    for (w in cost.waste) Notice(Tone.Warn, if (w.id == "supports") "Many supports" else "Much is purged", text = w.text, fixes = listOf(Fix(w.button, false, if (w.id == "supports") Icons.Supports else Icons.Brush) { a.fix("cost-${w.id}") }))
}

/** What is not needed at first sight: each part, a selling price, ways to take it along. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ColumnScope.More(cost: Cost, a: Actions) {
    val c = Bench.colors
    if (cost.objects.isNotEmpty()) Column {
        Section("Each part", Modifier.padding(bottom = Gap.xs))
        for (o in cost.objects) Row(Modifier.fillMaxWidth().line(c.line, Side.Bottom).heightIn(min = 44.dp).padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) { Txt(if (o.count > 1) "${o.count} × ${o.name}" else o.name, style = Bench.type.strong, lines = 2); Txt(listOfNotNull(o.grams, o.each).joinToString(", "), style = Bench.type.note, color = c.ink2, lines = 1) }
            Txt(o.amount, style = Bench.type.strong, lines = 1)
        }
        Txt(cost.objectsNote, Modifier.padding(top = Gap.xs), Bench.type.note, c.ink3)
    }
    cost.profit?.let { p ->
        Column {
            Section("Selling it", Modifier.padding(bottom = Gap.xs))
            Field(p, a)
            if (cost.sell != null) Row(Modifier.fillMaxWidth().padding(top = Gap.xs), verticalAlignment = Alignment.CenterVertically) { Txt("Selling price", Modifier.weight(1f)); Txt(cost.sell, style = Bench.type.value, lines = 1) }
        }
    }
    FlowRow(horizontalArrangement = Arrangement.spacedBy(Gap.s), verticalArrangement = Arrangement.spacedBy(Gap.s)) {
        Btn("Compare settings", { a.page(bench.model.Page.Compare) }, icon = Icons.Compare)
        Btn("Save as a table (CSV)", { a.costSave("csv") }, icon = Icons.Download)
        Btn("Copy as text", { a.costSave("text") }, icon = Icons.Copies)
    }
    Txt("Worked out on this device. Nothing is sent and no prices are looked up.", style = Bench.type.note, color = c.ink3)
}

@Composable
private fun ColumnScope.Items(s: UiState, cost: Cost, a: Actions) {
    val c = Bench.colors
    var open by rememberSaveable { mutableStateOf<String?>(null) }
    var all by rememberSaveable { mutableStateOf(false) }
    val easy = s.mode == Mode.Easy && !all
    var type by remember { mutableStateOf(false) }   // the button in the row leads right into the first field
    for (i in cost.items) if (i.easy || !easy) ItemRow(i, open == i.id, type && open == i.id, { t -> type = t; open = if (open == i.id && !t) null else i.id }, a)
    if (easy && cost.items.any { !it.easy }) Row(Modifier.fillMaxWidth().press({ all = true }, label = "More: ${cost.more}", shape = RectangleShape).line(c.line, Side.Bottom).heightIn(min = 52.dp).padding(horizontal = Gap.l), verticalAlignment = Alignment.CenterVertically) {
        Txt("More", style = Bench.type.strong); Txt(cost.more, Modifier.weight(1f).padding(start = Gap.l), Bench.type.note, c.ink2, 2, TextAlign.End); Spacer(Modifier.width(Gap.s)); Ico(Icons.Down, size = 18.dp, color = c.ink3)
    }
    Row(Modifier.fillMaxWidth().padding(horizontal = Gap.l, vertical = Gap.m), verticalAlignment = Alignment.CenterVertically) {
        var menu by remember { mutableStateOf(false) }
        Txt("Currency", Modifier.weight(1f))
        Box { Pick(cost.currency, { menu = true }, Modifier.width(132.dp), "Currency"); Menu(menu, { menu = false }, cost.currencies.map { (id, n) -> MenuItem(n, on = id == cost.currency) { a.cost("currency", id) } }) }
    }
}

/** One part of the cost. Tapping it shows what is in it, and the numbers it is made of, to be changed right there. */
@Composable
private fun ItemRow(i: CostItem, open: Boolean, type: Boolean, onOpen: (type: Boolean) -> Unit, a: Actions) {
    val c = Bench.colors
    val off = i.from == "off"
    Column(Modifier.fillMaxWidth().background(if (open) c.raised else Color.Transparent).line(c.line, Side.Bottom)) {
        Row(Modifier.fillMaxWidth().press({ onOpen(false) }, label = "${i.name}: ${i.amount ?: if (off) "off" else "no price yet"}", state = if (open) "Open" else null, shape = RectangleShape).heightIn(min = 60.dp).padding(start = Gap.l, end = Gap.m, top = 8.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            // the square is the color of the bar; what color the filament has is a dot at its name
            Box(Modifier.width(26.dp), Alignment.CenterStart) { if (!off) Box(Modifier.size(14.dp).background(c.role(i.role), Corner.mark)) }
            Column(Modifier.weight(1f).padding(end = Gap.s)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    if (i.color != null) { Box(Modifier.size(12.dp).background(i.color, CircleShape).border(Bench.outline, c.edge, CircleShape)); Spacer(Modifier.width(6.dp)) }
                    Txt(i.name, style = Bench.type.strong, color = if (off) c.ink2 else c.ink, lines = 2)
                }
                Txt(i.how, style = Bench.type.note, color = c.ink2, lines = 3)
                if (i.source.isNotEmpty() && (i.from != "own" || i.spool != null)) Row(Modifier.padding(top = 2.dp), verticalAlignment = Alignment.CenterVertically) {
                    val (icon, ink) = if (i.from == "missing") Icons.Warn to c.warn else Icons.Info to c.ink3
                    Ico(icon, size = 14.dp, color = ink); Spacer(Modifier.width(4.dp)); Txt(i.source, style = Bench.type.note, color = if (i.from == "missing") c.warn else c.ink3, lines = 1)
                }
            }
            Txt(i.amount ?: if (off) "Off" else "–", style = if (i.amount != null) Bench.type.value else Bench.type.strong, color = if (i.amount != null) c.ink else c.ink3, lines = 1, align = TextAlign.End)
            Spacer(Modifier.width(6.dp)); Ico(if (open) Icons.Up else Icons.Down, size = 16.dp, color = c.ink3)
        }
        if (i.button.isNotEmpty() && !open) Btn(i.button, { onOpen(true) }, Modifier.padding(start = Gap.l + 26.dp, bottom = Gap.m), icon = Icons.Pencil)
        if (open) Column(Modifier.fillMaxWidth().padding(start = Gap.l + 26.dp, end = Gap.l, top = Gap.xs, bottom = Gap.m), Arrangement.spacedBy(Gap.s)) {
            for (l in i.lines) Row(Modifier.fillMaxWidth()) { Txt(l.getOrElse(0) { "" }, Modifier.weight(1f), Bench.type.note, c.ink2, 1); Txt(l.getOrElse(1) { "" }, Modifier.width(110.dp), Bench.type.note, c.ink2, 1, TextAlign.End); Txt(l.getOrElse(2) { "" }, Modifier.width(84.dp), Bench.type.note, c.ink, 1, TextAlign.End) }
            if (i.lines.isNotEmpty() && i.fields.isNotEmpty()) Hair()
            i.fields.forEachIndexed { k, f -> Field(f, a, type && k == 0) }
            i.all?.let { (id, label, on) -> Row(Modifier.fillMaxWidth().press({ a.cost(id, if (on) "0" else "1") }, label = label, role = Role.Switch, state = if (on) "On" else "Off").heightIn(min = 44.dp), verticalAlignment = Alignment.CenterVertically) { Txt(label, Modifier.weight(1f).padding(end = Gap.m)); Switch(on) } }
            if (i.note.isNotEmpty()) Txt(i.note, style = Bench.type.note, color = c.ink3)
            i.spool?.let { (id, label) -> Btn(label, { a.shelf("show", id) }, icon = Icons.Spool) }
        }
    }
}

/** A number with its question. What is wrong with it is said below; nothing in it means that it is not known. */
@Composable
private fun Field(f: CostField, a: Actions, type: Boolean = false) {
    val c = Bench.colors
    var wrong by remember(f.id, f.value) { mutableStateOf<String?>(null) }
    val focus = remember { FocusRequester() }
    if (type) LaunchedEffect(Unit) { runCatching { focus.requestFocus() } }
    Column {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f).padding(end = Gap.m)) { Txt(f.label, lines = 3); if (f.hint.isNotEmpty()) Txt(f.hint, style = Bench.type.note, color = c.ink3, lines = 2) }
            NumberField(f.value, f.unit, f.label, { t -> wrong = a.cost(f.id, t); wrong == null }, Modifier.focusRequester(focus), width = if (f.unit.length > 4) 168.dp else 128.dp, asTyped = true)
        }
        wrong?.let { Row(Modifier.padding(top = 2.dp), verticalAlignment = Alignment.CenterVertically) { Ico(Icons.Warn, size = 14.dp, color = c.bad); Spacer(Modifier.width(4.dp)); Txt(it, style = Bench.type.note, color = c.bad) } }
    }
}
