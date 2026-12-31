package org.orcaport.mobile.printers

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import org.orcaport.mobile.ui.tr

/** What a model that came in is for. [site]: where it was downloaded; [edit]: null where it can't be changed; [always]: do it with every one from now on. */
@Composable
fun AfterDownload(name: String, site: String, plate: (always: Boolean) -> Unit, print: (always: Boolean) -> Unit, edit: ((always: Boolean) -> Unit)?, close: () -> Unit) {
    val always = androidx.compose.runtime.remember { androidx.compose.runtime.mutableStateOf(false) }
    AlertDialog(close, title = { Text(tr("Your model is here")) }, text = {
        Column(Modifier.verticalScroll(rememberScrollState()), Arrangement.spacedBy(12.dp)) {
            Text(name, maxLines = 2, overflow = TextOverflow.Ellipsis)
            if (site.isNotEmpty()) Text(tr("From") + " " + site, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Button({ print(always.value) }, Modifier.fillMaxWidth().heightIn(min = 56.dp)) { Text(tr("Get ready to print")) }
            Text(tr("Arranges and slices it, then shows what is left to do."), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            if (edit != null) {
                OutlinedButton({ edit(always.value) }, Modifier.fillMaxWidth().heightIn(min = 56.dp)) { Text(tr("Edit it first")) }
                Text(tr("Pull a side, change a hole, add a text. Then print it."), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            OutlinedButton({ plate(always.value) }, Modifier.fillMaxWidth().heightIn(min = 56.dp)) { Text(tr("Put on the plate")) }
            Text(tr("Adds it to what is there, and you do the rest."), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).clickable { always.value = !always.value }, verticalAlignment = Alignment.CenterVertically) { Checkbox(always.value, { always.value = it }); Text(tr("Always do this. You can change it at the top of the Models page.")) }
        }
    }, confirmButton = {}, dismissButton = { TextButton(close, Modifier.heightIn(min = 48.dp)) { Text(tr("Cancel")) } })
}

/** The one-tap print: how far it is, what to know, and the panel with "Print". */
@Composable
fun QuickPrintDialog(q: QuickPrint, p: Printers, toPlate: () -> Unit, toPrinters: () -> Unit, toFile: () -> Unit) {
    fun leave(then: () -> Unit) { q.close(); then() }
    Dialog({ q.close() }, DialogProperties(usePlatformDefaultWidth = false, dismissOnClickOutside = false)) {
        Surface(Modifier.padding(16.dp).widthIn(max = 640.dp).fillMaxWidth(), MaterialTheme.shapes.extraLarge, MaterialTheme.colorScheme.surface) {
            Column(Modifier.verticalScroll(rememberScrollState()).padding(24.dp), Arrangement.spacedBy(12.dp)) {
                Text(tr(when (q.step) { QuickPrint.Step.Ready -> p.sending?.takeIf { it.state == "done" }?.let { if (it.started) "It is being printed" else "It is on the printer" } ?: "Ready to print"; QuickPrint.Step.Stopped -> "Not ready to print"; QuickPrint.Step.Choosing -> "Which parts do you want to print?"; else -> "Getting ready to print" }),
                    Modifier.semantics { liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.headlineSmall)
                Text(q.name, maxLines = 1, overflow = TextOverflow.Ellipsis, color = MaterialTheme.colorScheme.onSurfaceVariant)
                when (q.step) {
                    QuickPrint.Step.Opening -> Busy("Putting it on the plate")
                    QuickPrint.Step.Slicing -> Busy("Slicing")
                    QuickPrint.Step.Choosing -> Parts(q)
                    else -> {}
                }
                for (n in q.notes) Column {
                    Text(n.optString("text"), color = when (n.optString("tone")) { "stop" -> MaterialTheme.colorScheme.error; "warn" -> MaterialTheme.colorScheme.tertiary; else -> MaterialTheme.colorScheme.onSurface }, style = MaterialTheme.typography.titleSmall)
                    n.optString("hint").takeIf { it.isNotEmpty() }?.let { Text(it, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium) }
                    if (n.optString("fix") == "supports" && q.step == QuickPrint.Step.Ready && p.sending?.running != true) OutlinedButton({ q.fix("supports") }, Modifier.heightIn(min = 48.dp)) { Text(tr("Add supports and slice again")) }
                }
                if (q.step == QuickPrint.Step.Ready) Ready(q, p, { leave(toPrinters) }, { leave(toFile) })
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (q.onPlate && (q.step == QuickPrint.Step.Ready || q.step == QuickPrint.Step.Stopped)) TextButton({ leave(toPlate) }, Modifier.heightIn(min = 48.dp)) { Text(tr("Show it on the plate")) }
                    if (q.step != QuickPrint.Step.Choosing) TextButton({ q.close() }, Modifier.heightIn(min = 48.dp)) { Text(tr(if (q.step == QuickPrint.Step.Ready || q.step == QuickPrint.Step.Stopped) "Close" else "Cancel")) }
                }
            }
        }
    }
}

@Composable
private fun Busy(what: String) { Text(tr(what)); LinearProgressIndicator(Modifier.fillMaxWidth().height(8.dp)) }

@Composable
private fun Parts(q: QuickPrint) {
    val on = q.parts.count { it.on }
    Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).clickable { val all = on < q.parts.size; q.parts.forEach { it.on = all } }, verticalAlignment = Alignment.CenterVertically) {
        TriStateCheckbox(if (on == 0) androidx.compose.ui.state.ToggleableState.Off else if (on == q.parts.size) androidx.compose.ui.state.ToggleableState.On else androidx.compose.ui.state.ToggleableState.Indeterminate, null, Modifier.padding(12.dp))
        Text(tr("All of them") + " (${q.parts.size})", style = MaterialTheme.typography.titleSmall)
    }
    HorizontalDivider()
    for (part in q.parts) Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).clickable { part.on = !part.on }, verticalAlignment = Alignment.CenterVertically) {
        Checkbox(part.on, null, Modifier.padding(12.dp))
        Text(part.name.substringAfterLast('/'), Modifier.weight(1f), maxLines = 2, overflow = TextOverflow.Ellipsis)
    }
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Button({ q.choose() }, Modifier.heightIn(min = 48.dp), enabled = on > 0) { Text(tr("Get ready to print")) }
        TextButton({ q.close() }, Modifier.heightIn(min = 48.dp)) { Text(tr("Cancel")) }
    }
}

@Composable
private fun Ready(q: QuickPrint, p: Printers, toPrinters: () -> Unit, toFile: () -> Unit) {
    val id = p.current
    if (id == null) {
        Text(q.size, style = MaterialTheme.typography.titleSmall)
        Text(tr("No printer is connected yet."))
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(toPrinters, Modifier.heightIn(min = 48.dp)) { Text(tr("Connect a printer")) }
            OutlinedButton(toFile, Modifier.heightIn(min = 48.dp)) { Text(tr("Save the print file")) }
        }
        return
    }
    if (p.saved.size > 1 && p.sending?.running != true) FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        for (one in p.saved) { val it = one.optString("id"); FilterChip(it == id, { if (it != id) { p.current = it; p.sending = null; p.prepare() } }, { Text(title(p, one)) }, Modifier.heightIn(min = 48.dp)) }
    }
    p.link(id).optJSONObject("error")?.takeIf { p.link(id).optString("state") != "online" }?.let { Trouble(it) }
    Plate(p, id, title(p, p.saved.first { it.optString("id") == id })) { val started = p.sending?.started == true; p.sending = null; if (started) toPrinters() else q.close() }
}
