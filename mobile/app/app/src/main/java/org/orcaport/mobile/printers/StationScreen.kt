package org.orcaport.mobile.printers

import bench.parts.overKeys
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import org.json.JSONObject
import org.orcaport.mobile.ui.tr

/** in the same words as on the page (src/station, wire.rs) */
private const val BROWSERS = "Works in Chrome and Edge, version 147 or newer, on computers and on Android. Firefox, Safari and every browser on an iPhone or iPad do not allow it yet."

/** "Print from the web page": the switch, the code for a new one, and which are connected. Colors only from the theme. [titled]: nothing above says yet what this is. [printers]: where one is set up. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun StationScreen(s: Station, titled: Boolean, printers: () -> Unit, back: () -> Unit) {
    androidx.activity.compose.BackHandler(onBack = back)
    var removing by remember { mutableStateOf<JSONObject?>(null) }
    Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Column(Modifier.fillMaxSize().overKeys().verticalScroll(rememberScrollState()).padding(16.dp), Arrangement.spacedBy(16.dp), Alignment.CenterHorizontally) {
            Column(Modifier.widthIn(max = 720.dp).fillMaxWidth(), Arrangement.spacedBy(16.dp)) {
                if (titled) Row(verticalAlignment = Alignment.CenterVertically) {
                    TextButton(back, Modifier.heightIn(min = 48.dp)) { Text("‹  " + tr("Back")) }
                    Text(tr(bench.screens.STATION), style = MaterialTheme.typography.titleLarge)
                }
                Panel(null) {
                    Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).clickable { s.switch(!s.on) }, verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Text(tr("Print station"), style = MaterialTheme.typography.titleMedium)
                            Text(if (s.on) tr("On") + addresses(s).joinToString().let { if (it.isEmpty()) "" else "  ·  $it" } else tr("Off"), color = if (s.on) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite })
                        }
                        Switch(s.on, { s.switch(it) }, Modifier.semantics { contentDescription = "Print station" })
                    }
                    Text(tr("The slicer's web page, open on another device in this network, can then print on the printers set up here. Only where you have connected it, and only through this device."), color = MaterialTheme.colorScheme.onSurfaceVariant)
                    s.trouble?.let { Trouble(it) }
                    if (s.on && !s.hasPrinters) {
                        Text(tr("No printer is set up here yet."), color = MaterialTheme.colorScheme.error)
                        OutlinedButton(printers, Modifier.heightIn(min = 48.dp)) { Text(tr("Set up a printer")) }
                    }
                }
                if (s.on) Code(s)
                for (j in s.state.optJSONArray("jobs").objects()) j.optJSONObject("job")?.takeIf { it.optString("stage") in listOf("taking", "checking", "asking", "sending", "starting") }?.let { job ->
                    Panel(j.optString("browser")) {
                        Text(job.optString("name") + "  ·  " + j.optString("printer_name"), maxLines = 2, overflow = TextOverflow.Ellipsis)
                        Text(tr(when (job.optString("stage")) { "taking" -> "Coming from the web page"; "checking" -> "Looking at the file"; "asking" -> "Waits for your answer"; "sending" -> "On its way to the printer"; else -> "Starting the print" }), color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                }
                val browsers = s.state.optJSONArray("browsers").objects()
                if (browsers.isNotEmpty()) Panel(tr("Connected web pages")) {
                    for (b in browsers) Row(Modifier.fillMaxWidth().heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Text(b.optString("label"), maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Text(if (b.optBoolean("here")) tr("Here now") else tr("Last here:") + " " + java.text.DateFormat.getDateTimeInstance(java.text.DateFormat.MEDIUM, java.text.DateFormat.SHORT).format(java.util.Date(b.optLong("seen") * 1000)),
                                style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                        TextButton({ removing = b }, Modifier.heightIn(min = 48.dp)) { Text(tr("Remove")) }
                    }
                }
                Panel(tr("Before a print, ask on this device")) {
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        for ((mode, text) in listOf("first" to "At the first print of each web page", "always" to "Always", "never" to "Never")) FilterChip(s.ask == mode, { s.ask(mode) }, { Text(tr(text)) }, Modifier.heightIn(min = 48.dp))
                    }
                    Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).clickable { s.keep(!s.keep) }, verticalAlignment = Alignment.CenterVertically) {
                        Checkbox(s.keep, { s.keep(it) }); Text(tr("Keep it on: switch it on by itself when this program starts"))
                    }
                }
                Panel(null) {
                    Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).clickable { s.camera(!s.camera) }, verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Text(tr("Show the camera"), style = MaterialTheme.typography.titleMedium)
                            Text(tr("The connected web pages can then see what the cameras of your printers see, and switch their light. The picture goes straight from the printer to the other device and stays in this network; that device then knows the printer's address."), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
                        }
                        Switch(s.camera, { s.camera(it) }, Modifier.semantics { contentDescription = "Show the camera" })
                    }
                }
                Panel(null) {
                    Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).clickable { s.hands(!s.hands) }, verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Text(tr("Control the printer"), style = MaterialTheme.typography.titleMedium)
                            Text(tr("The connected web pages can then move your printers, heat them, load filament, set their fans and tune a print that runs. They also see the names of the files and prints on the printer. Only switch this on when everybody with a connected page may do that."), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
                            // whom one lets in, by name
                            s.state.optString("let_in").takeIf { it.isNotEmpty() }?.let { Text(it, Modifier.padding(top = 8.dp), style = MaterialTheme.typography.bodyMedium) }
                        }
                        Switch(s.hands, { s.hands(it) }, Modifier.semantics { contentDescription = "Control the printer" })
                    }
                }
                Panel(tr("What it needs")) {
                    for (line in listOf("The device with the web page, this device and the printers in the same network.", "This program running. It may be in the background.", BROWSERS, "Bambu Lab printers: LAN Only Mode and Developer Mode, both switched on at the printer."))
                        Text("•  " + tr(line), color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
    }
    removing?.let { b ->
        AlertDialog({ removing = null }, { Button({ removing = null; s.remove(b.optString("id")) }) { Text(tr("Remove")) } }, dismissButton = { TextButton({ removing = null }) { Text(tr("Cancel")) } },
            title = { Text(tr("Remove %s?").replace("%s", b.optString("label"))) }, text = { Text(tr("It can no longer print here. A print that runs goes on. You can connect it again.")) })
    }
}

/** As a person types it on the page: the port only when it is not the usual one. */
private fun addresses(s: Station): List<String> { val port = s.state.optInt("port"); return s.state.optJSONArray("addresses").strings().map { if (port == 47800) it else "$it:$port" } }

/** The code for one browser, as digits and as a picture. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Code(s: Station) {
    val code = s.state.optJSONObject("code")
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(s.until) { while (s.until > 0) { now = System.currentTimeMillis(); kotlinx.coroutines.delay(1000) } }
    val left = (s.until - now) / 1000
    Panel(tr("New web page")) {
        if (code == null || left <= 0 || code.optInt("tries") == 0) {
            if (code != null && code.optInt("tries") == 0) Text(tr("Too many wrong tries. Tap for a new code."), color = MaterialTheme.colorScheme.error)
            Button({ s.pair() }, Modifier.heightIn(min = 48.dp)) { Text(tr("Connect the web page")) }
            return@Panel
        }
        Text(tr("On the other device, open the slicer's web page and type this in where it asks for a print station. Or point a phone's camera at the picture."))
        FlowRow(horizontalArrangement = Arrangement.spacedBy(24.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                // the page as one types it: "example.org/app"
                code.optString("link").substringAfter("://", "").substringBefore('#').trimEnd('/').takeIf { it.isNotEmpty() }?.let {
                    Text(tr("Web page"), style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    SelectionContainer { Text(it, style = MaterialTheme.typography.titleLarge) }
                }
                Text(tr("Address"), style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
                SelectionContainer { Column { for (a in addresses(s).ifEmpty { listOf(tr("This device is in no network")) }) Text(a, style = MaterialTheme.typography.headlineSmall) } }
                Text(tr("Code"), style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
                val digits = code.optString("digits")
                Text(digits.take(3) + " " + digits.drop(3), Modifier.semantics { contentDescription = digits.toList().joinToString(" ") }, style = MaterialTheme.typography.displaySmall)
                Text(tr("For one device, %s left").replace("%s", "%d:%02d".format(left / 60, left % 60)), color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            code.optJSONArray("picture").strings().takeIf { it.isNotEmpty() }?.let { rows ->
                // always dark on white with a white rim, or cameras do not find it
                Canvas(Modifier.size(208.dp).background(Color.White).padding(16.dp).semantics { contentDescription = "Picture code with the address and the code" }) {
                    val d = size.width / rows.size
                    rows.forEachIndexed { y, row -> row.forEachIndexed { x, c -> if (c == '1') drawRect(Color.Black, Offset(x * d, y * d), Size(d + .5f, d + .5f)) } }
                }
            }
        }
        TextButton({ s.noCode() }, Modifier.heightIn(min = 48.dp)) { Text(tr("Cancel")) }
    }
}

/** Over whatever is on the screen: a browser wants to print and somebody here has to say yes. */
@Composable
fun StationQuestion(s: Station) {
    val a = s.asking ?: return
    val job = a.optJSONObject("job")?.optLong("job") ?: return
    AlertDialog({}, { Button({ s.answer(job, true) }) { Text(tr("Print")) } }, dismissButton = { TextButton({ s.answer(job, false) }) { Text(tr("No")) } }, title = { Text(s.question(a)) }, text = { Text(tr(Station.EMPTY)) })
}
