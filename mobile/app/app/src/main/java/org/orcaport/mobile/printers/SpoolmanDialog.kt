package org.orcaport.mobile.printers

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import org.orcaport.mobile.ui.tr
import java.text.DateFormat
import java.util.Date

/** Where the person's Spoolman is. Opened from "My spools". */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SpoolmanDialog(s: Spoolman, p: Printers) {
    LaunchedEffect(Unit) { p.open() }
    var address by remember { mutableStateOf("") }
    val close = { s.shown = false }
    val main = Modifier.heightIn(min = 48.dp)
    AlertDialog(close, {
        if (s.on) Button({ s.sync() }, main, enabled = !s.busy) { Text(tr("Read again")) } else Button({ s.set(address = address.trim()) }, main, enabled = !s.busy && address.isNotBlank()) { Text(tr("Connect")) }
    }, dismissButton = { TextButton(close, main) { Text(tr("Close")) } }, title = { Text("Spoolman") }, text = {
        Column(Modifier.verticalScroll(rememberScrollState()), Arrangement.spacedBy(12.dp)) {
            if (s.on) {
                Text(s.where(p), style = MaterialTheme.typography.titleSmall)
                if (s.read > 0) Text(tr("Last read at %s.").replace("%s", DateFormat.getTimeInstance(DateFormat.SHORT).format(Date(s.read))), color = MaterialTheme.colorScheme.onSurfaceVariant)
                Text(tr(TELLS))
            } else {
                Text(tr("Spoolman is a free program for the spools of all your programs and printers. If one runs in your network, your spools can come from there."))
                OutlinedTextField(address, { address = it.take(200) }, Modifier.fillMaxWidth(), label = { Text(tr("Address")) }, placeholder = { Text("192.168.1.10:7912") }, singleLine = true, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, autoCorrectEnabled = false))
                Text(tr("As it stands in the browser when Spoolman is open. Only addresses in your own network are asked, and nothing is searched for."), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
                val through = p.saved.filter { p.can(it.optString("id"), "spool") }
                if (through.isNotEmpty()) {
                    Text(tr("Or through a printer that reports to it already:"))
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) { for (one in through) OutlinedButton({ s.set(printer = one.optString("id")) }, main, enabled = !s.busy) { Text(title(p, one)) } }
                }
            }
            if (s.busy) LinearProgressIndicator(Modifier.fillMaxWidth())
            s.error?.let { Trouble(it) }
            if (s.on) TextButton({ s.forget() }, main, enabled = !s.busy) { Text(tr("Forget this address")) }
        }
    })
}

/** the same words as on the page and in the wiki */
internal const val TELLS = "What your prints take is told to Spoolman. A printer that reports to Spoolman by itself is left alone, so nothing counts twice. " +
    "If Spoolman can't be reached, it is told later."
