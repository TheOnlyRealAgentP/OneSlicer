package bench.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import bench.icons.Ico
import bench.icons.Icons
import bench.model.Actions
import bench.model.Compare
import bench.model.CompareRow
import bench.model.UiState
import bench.parts.Btn
import bench.parts.MainAction
import bench.parts.MainBusy
import bench.parts.Notice
import bench.parts.Segments
import bench.parts.Tag
import bench.parts.Tone
import bench.parts.Txt
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Frame
import bench.theme.Gap
import bench.theme.Side
import bench.theme.line

private val KINDS = listOf("quality" to "Quality", "strength" to "Strength", "old_color" to "Old color", "own" to "My choice")

/** The same plate with several settings, sliced one after the other; the project stays as it is until one is taken. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun ComparePage(s: UiState, a: Actions) = PageFrame("Compare", a::back) { lanes ->
    val c = Bench.colors; val x = s.compare ?: Compare(); val wide = lanes.width >= 720.dp
    Column(Modifier.fillMaxSize().background(c.ground), horizontalAlignment = Alignment.CenterHorizontally) {
        Column(Modifier.fillMaxWidth().background(c.panel).line(c.line, Side.Bottom).padding(horizontal = Gap.l, vertical = Gap.m), Arrangement.spacedBy(Gap.s)) {
            val kinds = KINDS.filter { it.first != "old_color" || x.oldColor || x.kind == "old_color" }
            Segments(kinds.map { it.second }, kinds.indexOfFirst { it.first == x.kind }, { a.compare("kind", kinds[it].first) }, Modifier.widthIn(max = if (kinds.size > 3) 560.dp else 420.dp).fillMaxWidth())
            if (x.kind == "own") FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) { for ((id, n) in x.presets) Btn(n, { a.compare("pick", id) }, on = id in x.chosen, enabled = !x.running) }
        }
        Column(Modifier.weight(1f).widthIn(max = 1000.dp).fillMaxWidth().verticalScroll(rememberScrollState())) {
            x.wait?.let { Notice(Tone.Info, it, Modifier.padding(Gap.l)) }
            if (wide && x.rows.isNotEmpty()) Row(Modifier.fillMaxWidth().padding(start = Gap.l, end = Gap.l, top = Gap.m, bottom = 6.dp)) { Spacer(Modifier.weight(1f)); for (n in listOf("Time", "Filament", "Cost")) Txt(n, Modifier.width(132.dp), Bench.type.note, c.ink3, 1, TextAlign.End); Spacer(Modifier.width(156.dp)) }
            for (r in x.rows) key(r.id) { Line(r, x, wide, a) }
            if (x.kind == "own" && x.chosen.isEmpty()) Txt("Choose the presets to compare, up to six.", Modifier.padding(Gap.l), color = c.ink2)
            Txt(x.say, Modifier.padding(Gap.l), Bench.type.note, c.ink3)
        }
        Box(Modifier.fillMaxWidth().background(c.frame).line(c.line, Side.Top).padding(horizontal = Gap.m, vertical = Gap.s), Alignment.Center) {
            val some = x.rows.count { it.state != "done" }; val m = Modifier.widthIn(max = 420.dp).fillMaxWidth()
            if (x.running) MainBusy(x.rows.firstOrNull { it.state == "slicing" }?.let { "Slicing ${it.name}" } ?: "Slicing", x.rows.sumOf { if (it.state == "done" || it.state == "error") 100 else it.percent } / x.rows.size.coerceAtLeast(1), { a.compare("stop") }, m)
            else MainAction(if (some == 0 && x.rows.isNotEmpty()) "All compared" else "Compare", { a.compare("start") }, m, Icons.Compare, enabled = some > 0 && x.wait == null && x.rows.size > 1)
        }
    }
}

/** A number with what is different to now, and a mark when it is the least of all. */
@Composable
private fun Value(v: String, diff: String, best: Boolean, width: Dp?, name: String) {
    val c = Bench.colors
    Column((if (width != null) Modifier.width(width) else Modifier).semantics { contentDescription = "$name $v${if (diff.isEmpty()) "" else ", $diff"}${if (best) ", the least" else ""}" }, horizontalAlignment = if (width != null) Alignment.End else Alignment.Start) {
        Row(verticalAlignment = Alignment.CenterVertically) { if (best) { Ico(Icons.Check, size = 14.dp, color = c.good); Spacer(Modifier.width(4.dp)) }; Txt(v, style = Bench.type.strong, color = if (best) c.good else c.ink, lines = 1) }
        if (diff.isNotEmpty()) Txt(diff, style = Bench.type.note, color = c.ink3, lines = 1)
    }
}

@Composable
private fun Line(r: CompareRow, x: Compare, wide: Boolean, a: Actions) {
    val c = Bench.colors; val done = r.state == "done"
    @Composable fun name(m: Modifier) = Column(m) { Row(verticalAlignment = Alignment.CenterVertically) { Txt(r.name, Modifier.weight(1f, false), Bench.type.strong, lines = 2); if (r.now) Tag("now", Modifier.padding(start = 8.dp)) }; Txt(r.about, style = Bench.type.note, color = c.ink2, lines = 1) }
    @Composable fun take() { if (!r.now) Btn("Use this one", { a.compare("use", r.id) }, enabled = done) }
    @Composable fun instead(m: Modifier) = Column(m) {
        when (r.state) { "slicing" -> { Txt("Slicing, ${r.percent} %", style = Bench.type.note, color = c.ink2); Box(Modifier.padding(top = 6.dp).fillMaxWidth().height(4.dp).background(c.line, Corner.mark)) { Box(Modifier.fillMaxWidth(r.percent.coerceIn(1, 100) / 100f).fillMaxHeight().background(c.signal, Corner.mark)) } }
            "error" -> Row(verticalAlignment = Alignment.CenterVertically) { Ico(Icons.Warn, size = 16.dp, color = c.bad); Txt(r.text, Modifier.padding(start = 6.dp), Bench.type.note, c.ink2, 3) }
            else -> if (x.running) Txt("Waits", style = Bench.type.note, color = c.ink3) }
    }
    if (wide) Row(Modifier.fillMaxWidth().line(c.line, Side.Bottom).heightIn(min = 68.dp).padding(horizontal = Gap.l, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        name(Modifier.weight(1f))
        if (done) { Value(r.time, r.timeDiff, r.best.first, 132.dp, "Time"); Value(r.grams, r.gramsDiff, r.best.second, 132.dp, "Filament"); Value(r.cost, r.costDiff, r.best.third, 132.dp, "Cost") } else instead(Modifier.width(396.dp).padding(start = Gap.xl))
        Box(Modifier.width(156.dp), Alignment.CenterEnd) { take() }
    } else Column(Modifier.fillMaxWidth().line(c.line, Side.Bottom).padding(horizontal = Gap.l, vertical = Gap.m), Arrangement.spacedBy(Gap.s)) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) { name(Modifier.weight(1f).padding(end = Gap.m)); take() }
        if (done) Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(Gap.l)) { Box(Modifier.weight(1f)) { Value(r.time, r.timeDiff, r.best.first, null, "Time") }; Box(Modifier.weight(1f)) { Value(r.grams, r.gramsDiff, r.best.second, null, "Filament") }; Box(Modifier.weight(0.8f)) { Value(r.cost, r.costDiff, r.best.third, null, "Cost") } } else instead(Modifier.fillMaxWidth())
    }
}
