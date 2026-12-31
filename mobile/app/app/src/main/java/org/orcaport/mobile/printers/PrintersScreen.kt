package org.orcaport.mobile.printers

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import org.json.JSONObject
import org.orcaport.mobile.engine.jobj
import org.orcaport.mobile.ui.tr

/**
 * The printers of the owner: what they are doing, and sending them the current plate. Colors only come from the theme.
 *
 * [other] opens what is there for printers of another sort, under the name [otherLabel].
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun PrintersScreen(p: Printers, station: Station, web: () -> Unit, otherLabel: String, other: () -> Unit) {
    LaunchedEffect(Unit) { p.open() }
    var adding by remember { mutableStateOf(false) }
    var editing by remember { mutableStateOf<JSONObject?>(null) }
    val id = p.current
    Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        BoxWithConstraints {
            val wide = maxWidth >= 840.dp
            Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp), Arrangement.spacedBy(16.dp)) {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    for (one in p.saved) {
                        val oneId = one.optString("id")
                        FilterChip(oneId == id, { p.current = oneId; if (p.sending?.running != true) p.sending = null }, { Text(title(p, one)) }, Modifier.heightIn(min = 48.dp))
                    }
                    if (p.saved.isNotEmpty()) OutlinedButton({ adding = true }, Modifier.heightIn(min = 48.dp)) { Text(tr("Add printer")) }
                    TextButton(other, Modifier.heightIn(min = 48.dp)) { Text(otherLabel) }
                    TextButton(web, Modifier.heightIn(min = 48.dp)) { Text(tr(bench.screens.STATION) + if (station.on) "  ·  " + tr("on") else "") }
                }
                if (id == null) Welcome { adding = true }
                else if (wide) Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                    Column(Modifier.weight(1f), Arrangement.spacedBy(16.dp)) { Now(p, id) { editing = p.saved.find { it.optString("id") == id } }; Slots(p, id) }
                    Column(Modifier.weight(1f)) { Plate(p, id) }
                } else { Now(p, id) { editing = p.saved.find { it.optString("id") == id } }; Plate(p, id); Slots(p, id) }
            }
        }
    }
    if (adding || editing != null) AddPrinter(p, editing) { adding = false; editing = null; p.stopSearch(); p.probed = null }
    p.notice?.let { n -> Tell(n) { p.notice = null } }
}

internal fun title(p: Printers, one: JSONObject) =
    one.optString("name").ifEmpty { p.link(one.optString("id")).optJSONObject("info")?.optString("name").orEmpty() }.ifEmpty { one.optString("address") }

@Composable
private fun Welcome(add: () -> Unit) = Box(Modifier.fillMaxWidth().padding(top = 48.dp), Alignment.Center) {
    Column(Modifier.widthIn(max = 420.dp), Arrangement.spacedBy(16.dp), Alignment.CenterHorizontally) {
        Text(tr("Add your printer to print from here."), style = MaterialTheme.typography.titleMedium)
        Text(tr("It has to be switched on and in the same Wi-Fi as this device."), color = MaterialTheme.colorScheme.onSurfaceVariant)
        Button(add, Modifier.heightIn(min = 48.dp)) { Text(tr("Add printer")) }
    }
}

@Composable
internal fun Panel(title: String?, content: @Composable ColumnScope.() -> Unit) =
    Card(Modifier.fillMaxWidth(), colors = CardDefaults.cardColors(MaterialTheme.colorScheme.surfaceContainer, MaterialTheme.colorScheme.onSurface)) {
        Column(Modifier.padding(16.dp), Arrangement.spacedBy(12.dp)) {
            if (title != null) Text(title, style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
            content()
        }
    }

/** What went wrong, and what to do about it. */
@Composable
internal fun Trouble(error: JSONObject) {
    Text(tr(error.optString("text")), color = MaterialTheme.colorScheme.error)
    error.optString("hint").takeIf { it.isNotEmpty() }?.let { Text(tr(it), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium) }
}

@Composable
private fun Tell(error: JSONObject, close: () -> Unit) =
    AlertDialog(close, { TextButton(close) { Text(tr("OK")) } }, title = { Text(tr(error.optString("text"))) }, text = { Text(tr(error.optString("hint"))) })

@Composable
private fun Question(text: String, more: String, yes: String, no: String, close: () -> Unit, go: () -> Unit) =
    AlertDialog(close, { Button({ close(); go() }) { Text(yes) } }, dismissButton = { TextButton(close) { Text(no) } }, title = { Text(text) }, text = { Text(more) })

@Composable
private fun stateWord(state: String) = tr(when (state) {
    "idle" -> "Ready"; "preparing" -> "Getting ready"; "printing" -> "Printing"; "pausing" -> "Pausing"; "paused" -> "Paused"; "resuming" -> "Going on"
    "stopping" -> "Stopping"; "finished" -> "Finished"; "stopped" -> "Stopped"; "failed" -> "Failed"; "busy" -> "Busy"; "attention" -> "Needs you at its screen"
    "offline" -> "Not ready"; else -> "Connected"
})

@Composable
private fun time(seconds: Long): String = when {
    seconds < 60 -> tr("less than a minute")
    seconds < 3600 -> "${seconds / 60} min"
    else -> "${seconds / 3600} h ${seconds / 60 % 60} min"
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Now(p: Printers, id: String, edit: () -> Unit) {
    val link = p.link(id)
    val s = p.status(id)
    val online = link.optString("state") == "online"
    var stopping by remember { mutableStateOf(false) }
    var removing by remember { mutableStateOf(false) }
    val model = link.optJSONObject("info")?.optString("model").orEmpty()
    Panel(model.ifEmpty { p.saved.find { it.optString("id") == id }?.optString("address").orEmpty() }) {
        when (link.optString("state")) {
            "online" -> {}
            "waiting" -> { Trouble(link.optJSONObject("error") ?: JSONObject()); Text(tr("Trying again…"), style = MaterialTheme.typography.bodyMedium) }
            "refused" -> {
                val error = link.optJSONObject("error") ?: JSONObject()
                Trouble(error)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (error.optString("kind") == "certificate") OutlinedButton({ p.trust(id) }) { Text(tr("It was reset, go on")) }
                    if (error.optString("kind") in listOf("secret", "argument", "wrong_printer")) Button(edit) { Text(tr("Change")) }
                    OutlinedButton({ p.again(id) }) { Text(tr("Try again")) }
                }
            }
            else -> Row(verticalAlignment = Alignment.CenterVertically) { CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp); Text(tr("Connecting…"), Modifier.padding(start = 12.dp)) }
        }
        val state = s.optString("state")
        if (online) {
            Text(stateWord(state) + s.optString("stage").let { if (it.isEmpty()) "" else ": ${tr(it)}" }, style = MaterialTheme.typography.headlineSmall)
            s.optJSONObject("job")?.let { job ->
                Text(job.optString("name"), maxLines = 2, overflow = TextOverflow.Ellipsis)
                if (job.has("percent")) {
                    val part = (job.optDouble("percent") / 100).toFloat()
                    LinearProgressIndicator({ part }, Modifier.fillMaxWidth().height(8.dp))
                    val parts = listOfNotNull("${job.optDouble("percent").toInt()} %", if (job.optInt("layers") > 0) "${tr("Layer")} ${job.optInt("layer")} / ${job.optInt("layers")}" else null,
                        if (job.has("left")) "${time(job.optLong("left"))} ${tr("left")}" else null)
                    Text(parts.joinToString("   "), color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
            for (problem in s.optJSONArray("problems").objects()) Text(tr(problem.optString("text")), color = if (problem.optBoolean("mild")) MaterialTheme.colorScheme.tertiary else MaterialTheme.colorScheme.error)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(24.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                val nozzles = s.optJSONArray("nozzles").objects()
                nozzles.forEachIndexed { i, n -> Heat(if (nozzles.size > 1) "${tr("Nozzle")} ${i + 1}" else tr("Nozzle"), n) }
                s.optJSONObject("bed")?.let { Heat(tr("Bed"), it) }
                s.optJSONObject("chamber")?.let { Heat(tr("Chamber"), it) }
            }
            if (p.can(id, "pause")) FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (state in listOf("printing", "preparing")) OutlinedButton({ p.act("pause") }, Modifier.heightIn(min = 48.dp)) { Text(tr("Pause")) }
                if (state == "paused") Button({ p.act("resume") }, Modifier.heightIn(min = 48.dp)) { Text(tr("Resume")) }
                if (state in listOf("printing", "preparing", "paused", "pausing", "resuming"))
                    OutlinedButton({ stopping = true }, Modifier.heightIn(min = 48.dp), colors = ButtonDefaults.outlinedButtonColors(contentColor = MaterialTheme.colorScheme.error)) { Text(tr("Stop")) }
            }
        }
        Row { TextButton(edit) { Text(tr("Settings")) }; TextButton({ removing = true }) { Text(tr("Remove")) } }
    }
    if (stopping) Question(tr("Stop this print?"), tr("It cannot be continued afterwards."), tr("Stop the print"), tr("Keep printing"), { stopping = false }) { p.act("stop") }
    if (removing) Question(tr("Remove this printer from the app?"), tr("The printer itself is not changed."), tr("Remove"), tr("Cancel"), { removing = false }) { p.remove(id) }
}

@Composable
private fun Heat(name: String, h: JSONObject) = Column {
    val degrees = { key: String -> if (h.has(key)) h.optDouble(key).toInt().toString() else "–" }
    Text(name, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
    Text(if (h.optDouble("target", 0.0) > 0) "${degrees("now")} / ${degrees("target")} °C" else "${degrees("now")} °C", style = MaterialTheme.typography.titleMedium)
}

private fun colorOf(text: String?): Color? = text?.removePrefix("#")?.take(6)?.toLongOrNull(16)?.let { Color(0xFF000000 or it) }

@Composable
private fun Dot(color: String?, size: Dp = 24.dp) =
    Box(Modifier.size(size).background(colorOf(color) ?: MaterialTheme.colorScheme.surfaceVariant, CircleShape).border(1.dp, MaterialTheme.colorScheme.outline, CircleShape))

@Composable
private fun slotName(slot: JSONObject) = tr(slot.optString("label"))

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Slots(p: Printers, id: String) {
    val slots = p.status(id).optJSONArray("slots").objects()
    if (slots.isEmpty()) return
    Panel(tr("Filament")) {
        for ((unit, some) in slots.groupBy { it.optString("unit") }) {
            if (unit.isNotEmpty()) Text(tr(unit), style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                for (slot in some) Row(Modifier.widthIn(min = 150.dp), verticalAlignment = Alignment.CenterVertically) {
                    Dot(slot.optJSONArray("colors").strings().firstOrNull(), 32.dp)
                    Column(Modifier.padding(start = 8.dp)) {
                        Text(slotName(slot) + if (slot.optBoolean("active")) " •" else "", style = MaterialTheme.typography.labelLarge)
                        val what = slot.optString("name").ifEmpty { slot.optString("material") }
                        Text(when { what.isNotEmpty() -> what + if (slot.has("percent")) "  ${slot.optInt("percent")} %" else ""; slot.opt("filled") == false -> tr("empty"); else -> tr("unknown") },
                            style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                }
            }
        }
        if (slots.any { it.opt("filled") == true }) TextButton({ p.takeSlots(id) }, Modifier.heightIn(min = 48.dp)) { Text(tr("Use these filaments in the project")) }
    }
}

/** The current plate: which filament comes from which slot, and off it goes. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun Plate(p: Printers, id: String, printer: String? = null, done: () -> Unit = { p.sending = null }) = Panel(printer ?: tr("Print the current plate")) {
    val s = p.sending?.takeIf { it.printer == id }
    var empty by remember { mutableStateOf(false) }
    if (s == null) {
        Text(tr("Slice the plate first, then choose the filaments here."), color = MaterialTheme.colorScheme.onSurfaceVariant)
        Button({ p.prepare() }, Modifier.heightIn(min = 48.dp)) { Text(tr("Choose filaments")) }
        return@Panel
    }
    // the slots may only be known after the printer has answered
    LaunchedEffect(s, p.can(id, "slots")) { p.suggest(s) }
    Text(s.info.optString("name"), maxLines = 2, overflow = TextOverflow.Ellipsis)
    val grams = s.filaments.sumOf { it.optDouble("grams", 0.0) }
    Text("${time(s.info.optDouble("seconds").toLong())}   ${"%.0f".format(grams)} g", color = MaterialTheme.colorScheme.onSurfaceVariant)
    if (s.running) {
        Text(tr(when (s.state) { "making" -> "Making the file"; "connecting" -> "Connecting"; "sending" -> "Sending"; "checking" -> "The printer checks the file"; else -> "Starting the print" }))
        if (s.state == "sending") LinearProgressIndicator({ s.percent }, Modifier.fillMaxWidth().height(8.dp)) else LinearProgressIndicator(Modifier.fillMaxWidth().height(8.dp))
        if (s.state in listOf("connecting", "sending", "checking")) OutlinedButton({ p.cancel(s) }, Modifier.heightIn(min = 48.dp)) { Text(tr("Cancel")) }
        return@Panel
    }
    when (s.state) {
        "done" -> { Text(tr(if (s.started) "The print has started." else "The file is on the printer."), color = MaterialTheme.colorScheme.primary); OutlinedButton(done) { Text(tr("OK")) }; return@Panel }
        "canceled" -> Text(tr("Canceled."))
        "error" -> Trouble(s.error ?: JSONObject())
    }
    val other = p.wrongModel(s)?.let { tr("This plate was sliced for another printer:") + " " + it }
    if (other != null) Text(other, color = MaterialTheme.colorScheme.error)
    if (p.can(id, "slots")) {
        val slots = p.status(id).optJSONArray("slots").objects().filter { it.opt("filled") != false }
        val used = s.filaments.indices.filter { s.filaments[it].optBoolean("used") }
        for (i in used) {
            val f = s.filaments[i]
            // the warning stands beside the name, so that the rows below never move under a finger
            val chosen = slots.find { it.optString("id") == s.slots[i] }
            val held = chosen?.optString("material").orEmpty().uppercase()
            val warning = if (chosen == null) "Choose a slot" else if (held.isNotEmpty() && f.optString("material").uppercase() !in held) "Other material than sliced for" else null
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Dot(f.optString("color"))
                Text("${i + 1}  ${f.optString("material")}", style = MaterialTheme.typography.labelLarge)
                if (warning != null) Text(tr(warning), color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodyMedium)
            }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                // the spool holder can only feed a print with one filament
                for (slot in slots.filter { !it.optBoolean("external") || used.size == 1 }) {
                    val label = slotName(slot)
                    FilterChip(s.slots[i] == slot.optString("id"), { s.slots[i] = slot.optString("id") }, { Text("$label ${slot.optString("material")}") },
                        Modifier.heightIn(min = 48.dp).semantics { contentDescription = "${i + 1} $label" }, leadingIcon = { Dot(slot.optJSONArray("colors").strings().firstOrNull(), 18.dp) })
                }
            }
        }
    }
    if (p.can(id, "level_bed")) Choice(tr("Level the bed first"), s.level) { s.level = it }
    if (p.can(id, "timelapse")) Choice(tr("Record a time-lapse video"), s.timelapse) { s.timelapse = it }
    val online = p.link(id).optString("state") == "online"
    val busy = p.status(id).optString("state") in listOf("preparing", "printing", "pausing", "paused", "resuming", "stopping")
    if (busy) Text(tr("The printer is still busy with another print."), color = MaterialTheme.colorScheme.error)
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Button({ empty = true }, Modifier.heightIn(min = 48.dp), enabled = online && !busy && p.complete(s) && p.can(id, "start")) { Text(if (printer == null) tr("Print") else tr("Print on %s").replace("%s", printer)) }
        OutlinedButton({ p.send(s, false) }, Modifier.heightIn(min = 48.dp), enabled = online && p.can(id, "upload")) { Text(tr("Only send")) }
        if (printer == null) TextButton(done, Modifier.heightIn(min = 48.dp)) { Text(tr("Close")) }
    }
    if (empty) Question(tr("Is the plate empty?"), listOfNotNull(other, tr("Look at the printer: the last print has to be off the plate, and the plate has to be in place.")).joinToString("\n\n"), tr("Yes, print"), tr("Not yet"), { empty = false }) { p.send(s, true) }
}

@Composable
private fun Choice(text: String, on: Boolean, change: (Boolean) -> Unit) =
    Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).clickable { change(!on) }, verticalAlignment = Alignment.CenterVertically) { Checkbox(on, change); Text(text) }

/** Search, or type an address; then only the fields this sort of printer needs. */
@Composable
private fun AddPrinter(p: Printers, old: JSONObject?, close: () -> Unit) {
    var address by remember { mutableStateOf(old?.optString("address").orEmpty()) }
    var pick by remember { mutableStateOf(old?.let { o -> p.families.find { it.optString("family") == o.optString("family") } }) }
    val fields = remember { mutableStateMapOf<String, String>().apply { old?.let { o -> for (k in listOf("code", "serial", "key", "user", "password", "name")) put(k, o.optString(k)) } } }
    var byHand by remember { mutableStateOf(false) }
    // what was found with a look at the address
    LaunchedEffect(p.probed) { p.probed?.optJSONArray("printers").objects().firstOrNull()?.let { pick = it } }
    fun needs(key: String) = pick?.optJSONArray(key).strings()
    fun add(it: JSONObject) {
        val (place, ports) = splitPorts(address.ifEmpty { it.optString("address") })
        val made = jobj("id" to (old?.optString("id") ?: "p${System.currentTimeMillis()}"), "family" to it.optString("family"), "address" to place)
        ports?.let { made.put("ports", it) } ?: old?.optJSONObject("ports")?.let { made.put("ports", it) }
        for (k in listOf("code", "key", "user", "password", "name")) fields[k]?.trim()?.takeIf { it.isNotEmpty() }?.let { made.put(k, it) }
        (fields["serial"].orEmpty().ifEmpty { it.optString("serial") }).trim().takeIf { s -> s.isNotEmpty() && it.optString("family") == "bambu" }?.let { made.put("serial", it) }
        p.put(made); close()
    }
    val ready = pick != null && (address.isNotEmpty() || pick!!.optString("address").isNotEmpty()) && needs("needs").all { !fields[it].isNullOrBlank() }
    AlertDialog(close, {
        if (pick != null) Button({ add(pick!!) }, enabled = ready) { Text(tr(if (old == null) "Add" else "Save")) }
        else Button({ splitPorts(address).let { (a, ports) -> p.probe(a, ports) } }, enabled = address.isNotBlank() && !p.probing) { Text(tr("Continue")) }
    }, dismissButton = { TextButton(close) { Text(tr("Cancel")) } }, title = { Text(tr(if (old == null) "Add printer" else "Printer")) }, text = {
        Column(Modifier.verticalScroll(rememberScrollState()), Arrangement.spacedBy(12.dp)) {
            if (pick == null) {
                Button({ p.search() }, Modifier.heightIn(min = 48.dp), enabled = !p.searching) { Text(tr(if (p.searching) "Searching…" else "Search in the Wi-Fi")) }
                if (p.searched && p.found.isEmpty()) Text(tr("No printer answered. It has to be switched on and in the same Wi-Fi as this device."), color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodyMedium)
                for (f in p.found) OutlinedCard({ pick = f; address = f.optString("address") }, Modifier.fillMaxWidth(), border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline)) {
                    Column(Modifier.padding(12.dp)) {
                        Text(f.optString("model").ifEmpty { f.optString("name") })
                        Text(tr(f.optString("title")) + "   " + f.optString("address"), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        f.optString("note").takeIf { it.isNotEmpty() }?.let { Text(tr(it), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.error) }
                    }
                }
                Text(tr("Or type the address the printer shows in its network settings:"))
                OutlinedTextField(address, { address = it }, Modifier.fillMaxWidth(), singleLine = true, label = { Text(tr("Address")) }, placeholder = { Text("192.168.1.20") }, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri))
                if (p.probing) Row(verticalAlignment = Alignment.CenterVertically) { CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp); Text(tr("Looking…"), Modifier.padding(start = 12.dp)) }
                p.probed?.optJSONObject("error")?.let { Trouble(it); byHand = true }
                if (byHand) for (f in p.families) TextButton({ pick = f }, enabled = address.isNotBlank()) { Text(tr(f.optString("title"))) }
            } else {
                Text(pick!!.optString("model").ifEmpty { tr(pick!!.optString("title")) }, style = MaterialTheme.typography.titleMedium)
                Text(tr(pick!!.optString("help")), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                if (old != null) OutlinedTextField(address, { address = it }, Modifier.fillMaxWidth(), singleLine = true, label = { Text(tr("Address")) })
                OutlinedTextField(fields["name"].orEmpty(), { fields["name"] = it }, Modifier.fillMaxWidth(), singleLine = true, label = { Text(tr("Name (as you like)")) })
                for (n in needs("needs") + needs("may_need")) OutlinedTextField(fields[n].orEmpty(), { fields[n] = it }, Modifier.fillMaxWidth(), singleLine = true,
                    label = { Text(tr(when (n) { "code" -> "Access code"; "serial" -> "Serial number"; "key" -> "API key"; "user" -> "User name"; else -> "Password" }) + if (n in needs("may_need")) " (${tr("if needed")})" else "") },
                    visualTransformation = if (n == "password") PasswordVisualTransformation() else androidx.compose.ui.text.input.VisualTransformation.None)
            }
        }
    })
}

/** `10.0.2.2#http=47001,ws=47000`: other doors than usual, for people who forward ports and for the stand-in printers. */
private fun splitPorts(text: String): Pair<String, JSONObject?> {
    val (place, rest) = text.trim().split('#', limit = 2).let { it[0] to it.getOrNull(1) }
    val ports = rest?.split(',')?.mapNotNull { d -> d.split('=').takeIf { it.size == 2 }?.let { (k, v) -> v.trim().toIntOrNull()?.let { k.trim() to it } } }.orEmpty()
    return place to if (ports.isEmpty()) null else JSONObject(ports.toMap())
}
