package bench.screens

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import bench.icons.Ico
import bench.icons.Icons
import bench.model.UnitRows
import bench.parts.Fix
import bench.parts.Notice
import bench.parts.OpenRow
import bench.parts.Tone
import bench.theme.Bench
import bench.theme.Gap

/** The filament unit where printer and filament are chosen: what the printer has, and what can be done with it. The same rows in every look. */
@Composable
fun UnitPart(u: UnitRows, act: (String) -> Unit, modifier: Modifier = Modifier) = Column(modifier.fillMaxWidth()) {
    val c = Bench.colors
    if (u.ask != null) Notice(Tone.Info, u.ask, Modifier.padding(horizontal = Gap.m, vertical = Gap.xs), fixes = listOf(Fix(if (u.ask.endsWith("have?")) "Choose" else "Use them", main = true) { act("use") }, Fix("Not now") { act("later") }))
    if (u.changed.isNotEmpty()) Notice(Tone.Warn, "Other spools hang in the printer now", Modifier.padding(horizontal = Gap.m, vertical = Gap.xs), u.changed.joinToString("\n"), listOf(Fix("Take them over again") { act("take") }))
    OpenRow("Filament unit", { if (!u.builtIn) act("unit") }, note = when { u.say == null -> "Choose what feeds your printer"; u.say.isEmpty() -> "None, one spool on the holder"; else -> u.say }, icon = { Ico(Icons.Spool, Modifier.size(20.dp), color = c.ink2) }, min = 56.dp)
    if (u.take) OpenRow("Take over what is loaded", { act("take") }, note = "The printer tells its filaments and colors", icon = { Ico(Icons.Printer, Modifier.size(20.dp), color = c.ink2) }, min = 56.dp)
    if (u.order) OpenRow(if (u.tools) "Filaments and tools" else "Filaments and slots", { act("order") }, note = u.why, icon = { Ico(Icons.Move, Modifier.size(20.dp), color = c.ink2) }, min = 56.dp)
}
