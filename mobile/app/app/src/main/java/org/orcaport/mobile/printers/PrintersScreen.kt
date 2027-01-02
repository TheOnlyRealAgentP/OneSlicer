package org.orcaport.mobile.printers

import bench.parts.overKeys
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
            Column(Modifier.fillMaxSize().overKeys().verticalScroll(rememberScrollState()).padding(16.dp), Arrangement.spacedBy(16.dp)) {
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
                    Column(Modifier.weight(1f), Arrangement.spacedBy(16.dp)) { CameraPanel(p, id); Now(p, id) { editing = p.saved.find { it.optString("id") == id } }; Slots(p, id); Moves(p, id); HandsPanel(p, id) }
                    Column(Modifier.weight(1f), Arrangement.spacedBy(16.dp)) { NextOne(p, id); Plate(p, id); QueuePanel(p, id) }
                } else { CameraPanel(p, id); Now(p, id) { editing = p.saved.find { it.optString("id") == id } }; NextOne(p, id); Plate(p, id); QueuePanel(p, id); Slots(p, id); Moves(p, id); HandsPanel(p, id) }
            }
        }
    }
    if (adding || editing != null) AddPrinter(p, editing) { adding = false; editing = null; p.stopSearch(); p.probed = null }
    p.skipping?.let { SkipDialog(p, it) }
    p.bed?.let { MeshDialog(p, it) }
    p.lying?.let { RecordsDialog(p, it) }
    WaitingDialog(p)
    p.notice?.let { n -> Tell(n) { p.notice = null } }
    p.doubt?.let { text -> Question(tr(text.substringBefore("? ") + "?"), tr(text.substringAfter("? ")), tr("Nothing prints"), tr("Cancel"), { p.doubt = null }) { p.nothingPrints() } }
}

internal fun title(p: Printers, one: JSONObject) =
    one.optString("name").ifEmpty { p.link(one.optString("id")).optJSONObject("info")?.optString("name").orEmpty() }
        // the system's name of a cable tells nobody anything
        .ifEmpty { if (p.isWired(one)) p.link(one.optString("id")).optJSONObject("info")?.optString("model").orEmpty().ifEmpty { tr("USB cable") } else one.optString("address") }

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
internal fun Question(text: String, more: String, yes: String, no: String, close: () -> Unit, go: () -> Unit) =
    AlertDialog(close, { Button({ close(); go() }) { Text(yes) } }, dismissButton = { TextButton(close) { Text(no) } }, title = { Text(text) }, text = more.takeIf { it.isNotEmpty() }?.let { m -> { Text(m) } })

@Composable
private fun stateWord(state: String) = tr(when (state) {
    "idle" -> "Ready"; "preparing" -> "Getting ready"; "printing" -> "Printing"; "pausing" -> "Pausing"; "paused" -> "Paused"; "resuming" -> "Going on"
    "stopping" -> "Stopping"; "finished" -> "Finished"; "stopped" -> "Stopped"; "failed" -> "Failed"; "busy" -> "Busy"; "attention" -> "Needs you at its screen"
    "offline" -> "Not ready"; else -> "Connected"
})

@Composable
internal fun time(seconds: Long): String = when {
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
    // A Wi-Fi drops out now and then. For a minute what was known stays, with a line about it; only then it is a trouble
    val silent = p.silent[id]
    var clock by remember { mutableStateOf(0L) }
    LaunchedEffect(silent) { while (silent != null) { clock = System.currentTimeMillis(); kotlinx.coroutines.delay(1000) } }
    val quiet = silent?.let { maxOf(0, clock - it) / 1000 }?.takeIf { it < 60 && s.length() > 0 }
    var stopping by remember { mutableStateOf(false) }
    var removing by remember { mutableStateOf(false) }
    val model = link.optJSONObject("info")?.optString("model").orEmpty()
    Panel(model.ifEmpty { p.saved.find { it.optString("id") == id }?.optString("address").orEmpty() }) {
        when (link.optString("state")) {
            "online" -> {}
            "waiting", "connecting" -> if (quiet != null) Text(tr("No answer for %s s. Trying again.").replace("%s", "$quiet"), color = MaterialTheme.colorScheme.onSurfaceVariant)
                else if (link.optString("state") == "connecting") Connecting()
                else { Trouble(link.optJSONObject("error") ?: JSONObject()); Text(tr("Trying again…"), style = MaterialTheme.typography.bodyMedium) }
            "refused" -> {
                val error = link.optJSONObject("error") ?: JSONObject()
                Trouble(error)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (error.optString("kind") == "certificate") OutlinedButton({ p.trust(id) }) { Text(tr("It was reset, go on")) }
                    if (error.optString("kind") in listOf("secret", "argument", "wrong_printer")) Button(edit) { Text(tr("Change")) }
                    OutlinedButton({ p.again(id) }) { Text(tr("Try again")) }
                }
            }
            // a cable is only opened when a person wants it
            "rest" -> {
                Text(tr("Connecting restarts most printers. If it is printing from its card, wait until it is done."))
                Button({ p.again(id) }, Modifier.heightIn(min = 48.dp)) { Text(tr("Connect")) }
            }
            else -> Connecting()
        }
        val state = s.optString("state")
        if (online || quiet != null) {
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
            if (p.isWired(id) && p.busy(s)) Text(tr("The print comes from this device: leave the cable in, and this program open."), color = MaterialTheme.colorScheme.onSurfaceVariant)
            for (problem in s.optJSONArray("problems").objects()) Text(tr(problem.optString("text")), color = if (problem.optBoolean("mild")) MaterialTheme.colorScheme.tertiary else MaterialTheme.colorScheme.error)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(24.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                val nozzles = s.optJSONArray("nozzles").objects()
                nozzles.forEachIndexed { i, n -> Heat(if (nozzles.size > 1) "${tr("Nozzle")} ${i + 1}" else tr("Nozzle"), n) }
                s.optJSONObject("bed")?.let { Heat(tr("Bed"), it) }
                s.optJSONObject("chamber")?.let { Heat(tr("Chamber"), it) }
            }
            if (p.can(id, "may_skip")) Text(tr("Whether a part can be skipped depends on the printer's firmware."), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            if (online && p.can(id, "pause")) FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (state in listOf("printing", "preparing")) OutlinedButton({ p.act("pause") }, Modifier.heightIn(min = 48.dp)) { Text(tr("Pause")) }
                if (state == "paused") Button({ p.act("resume") }, Modifier.heightIn(min = 48.dp)) { Text(tr("Resume")) }
                if (p.can(id, "mesh")) OutlinedButton({ p.showBed(id) }, Modifier.heightIn(min = 48.dp)) { Text(tr("Bed level")) }
                if (p.can(id, "records")) OutlinedButton({ p.lookAtRecords(id) }, Modifier.heightIn(min = 48.dp)) { Text(tr("Files and prints")) }
                if (p.can(id, "skip")) OutlinedButton({ p.showParts(id) }, Modifier.heightIn(min = 48.dp)) { Text(tr("Skip a part")) }
                else if (p.can(id, "may_skip")) OutlinedButton({ p.showParts(id) }, Modifier.heightIn(min = 48.dp)) { Text(tr("Ask the printer")) }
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
private fun Connecting() = Row(verticalAlignment = Alignment.CenterVertically) { CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp); Text(tr("Connecting…"), Modifier.padding(start = 12.dp)) }

@Composable
private fun Heat(name: String, h: JSONObject) = Column {
    val degrees = { key: String -> if (h.has(key)) h.optDouble(key).toInt().toString() else "–" }
    Text(name, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
    Text(if (h.optDouble("target", 0.0) > 0) "${degrees("now")} / ${degrees("target")} °C" else "${degrees("now")} °C", style = MaterialTheme.typography.titleMedium)
}

private fun colorOf(text: String?): Color? = text?.removePrefix("#")?.take(6)?.toLongOrNull(16)?.let { Color(0xFF000000 or it) }

@Composable
private fun Dot(color: String?, size: Dp = 24.dp) =
    Box(Modifier.size(size).background(colorOf(color) ?: MaterialTheme.colorScheme.surfaceVariant, CircleShape).border(org.orcaport.mobile.ui.Skin.line, MaterialTheme.colorScheme.outline, CircleShape))

/** Moves the head by hand, while nothing is printed: as it was before there was [HandsPanel], for when that is switched off (`BY_HAND` in hands.rs). */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Moves(p: Printers, id: String) {
    if (p.status(id).optBoolean("by_hand", true) || !p.can(id, "move") || p.link(id).optString("state") != "online" || p.busy(p.status(id))) return
    var open by remember { mutableStateOf(false) }
    Panel(null) {
        TextButton({ open = !open }, Modifier.heightIn(min = 48.dp)) { Text(tr("Move by hand") + if (open) " ▴" else " ▾") }
        if (!open) return@Panel
        if (p.status(id).optString("state") == "busy") return@Panel Text(tr("The printer is busy with something else, perhaps a print from its card or from another program. It can be moved from here when that is done."), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
        Text(tr("Keep your hands away from the printer. After switching it on, press Home first."), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            OutlinedButton({ p.act("home") }, Modifier.heightIn(min = 48.dp)) { Text(tr("Home")) }
            for ((label, says, axis, mm) in STEPS) OutlinedButton({ p.act("move", "axis" to axis, "mm" to mm) }, Modifier.heightIn(min = 48.dp).semantics { contentDescription = tr(says) }) { Text(label) }
        }
    }
}
private data class Way(val label: String, val says: String, val axis: String, val mm: Double)
private val STEPS = listOf(Way("← X", "10 mm to the left", "X", -10.0), Way("X →", "10 mm to the right", "X", 10.0), Way("↓ Y", "10 mm to the front", "Y", -10.0), Way("↑ Y", "10 mm to the back", "Y", 10.0), Way("Z ↑", "10 mm up", "Z", 10.0), Way("Z ↓", "1 mm down", "Z", -1.0))

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Slots(p: Printers, id: String) {
    val slots = p.status(id).optJSONArray("slots").objects()
    if (slots.isEmpty()) return
    Panel(tr("Filament")) {
        Loaded(slots, p.status(id).optJSONArray("units").objects(), id.takeIf { p.can(it, "fill") }, p.filling)
        if (slots.any { it.opt("filled") != false && (!it.optBoolean("external") || slots.size == 1) }) TextButton({ p.lookAtSlots(id) }, Modifier.heightIn(min = 48.dp)) { Text(tr("Take over what is loaded")) }
    }
}

/** The current plate: which filament comes from which slot, and off it goes. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun Plate(p: Printers, id: String, printer: String? = null, done: () -> Unit = { p.sending = null }) = Panel(printer ?: tr("Print the current plate")) {
    // the same panel serves a print out of the queue; that one has a dialog of its own
    val s = (if (p.starting != null && printer != null) p.starting else p.sending)?.takeIf { it.printer == id }
    // a question about this card must not go on with another one: when the plate is sliced again meanwhile, the question closes
    var empty by remember(s) { mutableStateOf(false) }
    var several by remember(s) { mutableStateOf(false) }
    var time by remember(s) { mutableStateOf(false) }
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
        "queued" -> { Text(tr("It waits in the queue."), color = MaterialTheme.colorScheme.primary); OutlinedButton(done) { Text(tr("OK")) }; return@Panel }
        "done" -> { Text(tr(if (s.started) "The print has started." else "The file is on the printer."), color = MaterialTheme.colorScheme.primary); OutlinedButton(done) { Text(tr("OK")) }; return@Panel }
        "canceled" -> Text(tr("Canceled."))
        "error" -> Trouble(s.error ?: JSONObject())
    }
    // what waits in the queue was looked at when it came there
    if (s.waiting == null) FileFound(s.info.optJSONObject("check"))
    val other = p.wrongModel(s)?.let { tr("This plate was sliced for another printer:") + " " + it }
    if (other != null) Text(other, color = MaterialTheme.colorScheme.error)
    else if ((s.info.optBoolean("opened") || s.waiting != null) && s.info.optString("model").isEmpty()) Text(tr("This print file doesn't say for which printer it was made. Print it only on the one it was made for."), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
    if (p.can(id, "slots")) {
        Joined(p, id, s)
    } else if (s.used.size > 1) p.orderHint()?.let { Text(tr(it), color = MaterialTheme.colorScheme.onSurfaceVariant) }
    p.reports(s)?.let { Text(it, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium) }
    if (p.can(id, "level_bed")) Choice(tr("Level the bed first"), s.level, if (s.level) tr("Suggested by OneSlicer. The printer measures its plate, which takes a few minutes.") else null) { s.level = it }
    if (p.can(id, "timelapse")) Choice(tr("Record a time-lapse video"), s.timelapse ?: p.status(id).optBoolean("timelapse"), if (s.timelapse == null && p.status(id).opt("timelapse") is Boolean) tr("As it is set on the printer") else null) { s.timelapse = it }
    val online = p.link(id).optString("state") == "online"
    val busy = p.status(id).optString("state") in listOf("preparing", "printing", "pausing", "paused", "resuming", "stopping")
    if (busy) Text(tr("The printer is still busy with another print."), color = MaterialTheme.colorScheme.error)
    // with several parts it is worth it: one that comes loose can be left out while the rest goes on
    if (p.can(id, "names") && s.info.optInt("parts") > 1 && !s.info.optBoolean("names", true))
        Text(tr("The print file does not name the parts, so none of them can be skipped later. To change that, switch on \"Exclude objects\" in the print settings (Others) and slice again."), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Button({ empty = true }, Modifier.heightIn(min = 48.dp), enabled = online && !busy && p.complete(s) && p.can(id, "start")) { Text(if (printer == null) tr("Print") else tr("Print on %s").replace("%s", printer)) }
        if (s.waiting == null) {
            // over a cable the print comes from here; there is nowhere to send it
            if (!p.isWired(id)) OutlinedButton({ p.send(s, false) }, Modifier.heightIn(min = 48.dp), enabled = online && p.can(id, "upload")) { Text(tr("Only send")) }
            OutlinedButton({ p.enqueue(s, listOf(id), false) }, Modifier.heightIn(min = 48.dp)) { Text(tr("Add to queue")) }
            if (p.saved.size > 1 && printer == null) OutlinedButton({ several = true }, Modifier.heightIn(min = 48.dp)) { Text(tr("On several printers") + "…") }
        } else if (p.times) OutlinedButton({ time = true }, Modifier.heightIn(min = 48.dp), enabled = online && !busy && p.complete(s) && p.can(id, "start")) { Text(tr("At a set time") + "…") }
        if (printer == null) TextButton(done, Modifier.heightIn(min = 48.dp)) { Text(tr("Close")) }
    }
    if (empty) Question(tr("Is the plate empty?"), listOfNotNull(other, tr("Look at the printer: the last print has to be off the plate, and the plate has to be in place.")).joinToString("\n\n"), tr("Yes, print"), tr("Not yet"), { empty = false }) { p.send(s, true) }
    if (several) SeveralDialog(p, { several = false }) { p.enqueue(s, it, true) }
    if (time) TimeDialog(s.info.optString("name"), { time = false }) { p.setTime(s.waiting!!.optString("id"), it, s) }
}

@Composable
private fun Choice(text: String, on: Boolean, note: String? = null, change: (Boolean) -> Unit) =
    Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).clickable { change(!on) }, verticalAlignment = Alignment.CenterVertically) { Checkbox(on, change); Column { Text(text); note?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant) } } }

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
    LaunchedEffect(Unit) { while (true) { p.lookAtCables(); kotlinx.coroutines.delay(2_000) } }
    fun add(it: JSONObject) {
        val typed = address.ifEmpty { it.optString("address") }
        // a cable has a name of the system, no address with ports
        val (place, ports) = if (p.isWired(it)) typed to null else splitPorts(typed)
        val made = jobj("id" to (old?.optString("id") ?: "p${System.currentTimeMillis()}"), "family" to it.optString("family"), "address" to place)
        ports?.let { made.put("ports", it) } ?: old?.optJSONObject("ports")?.let { made.put("ports", it) }
        for (k in listOf("code", "key", "user", "password", "name")) fields[k]?.trim()?.takeIf { it.isNotEmpty() }?.let { made.put(k, it) }
        (fields["serial"].orEmpty().ifEmpty { it.optString("serial") }).trim().takeIf { s -> s.isNotEmpty() && it.optString("family") == "bambu" }?.let { made.put("serial", it) }
        p.put(made); close()
    }
    // a port of the computer that is in no list, such as one that is soldered on
    fun look() { val a = address.trim(); if (a.startsWith("/dev/")) { address = a; pick = p.families.find { p.isWired(it) } } else splitPorts(a).let { (at, ports) -> p.probe(at, ports) } }
    val ready = pick != null && (address.isNotEmpty() || pick!!.optString("address").isNotEmpty()) && needs("needs").all { !fields[it].isNullOrBlank() }
    AlertDialog(close, {
        if (pick != null) Button({ add(pick!!) }, enabled = ready) { Text(tr(if (old == null) "Add" else "Save")) }
        else Button({ look() }, enabled = address.isNotBlank() && !p.probing) { Text(tr("Continue")) }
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
                if (p.plugged.isNotEmpty()) Text(tr("Plugged into this device:"))
                for (c in p.plugged) OutlinedCard({ pick = p.families.find { p.isWired(it) }; address = c.optString("address") }, Modifier.fillMaxWidth(), border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline)) {
                    Column(Modifier.padding(12.dp)) {
                        Text(c.optString("name"))
                        Text(tr("Marlin on a USB cable"), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                }
                Text(tr("Or type the address the printer shows in its network settings:"))
                OutlinedTextField(address, { address = it }, Modifier.fillMaxWidth(), singleLine = true, label = { Text(tr("Address")) }, placeholder = { Text("192.168.1.20") }, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri))
                if (p.probing) Row(verticalAlignment = Alignment.CenterVertically) { CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp); Text(tr("Looking…"), Modifier.padding(start = 12.dp)) }
                p.probed?.optJSONObject("error")?.let { Trouble(it); byHand = true }
                if (byHand) for (f in p.families.filter { !p.isWired(it) }) TextButton({ pick = f }, enabled = address.isNotBlank()) { Text(tr(f.optString("title"))) }
            } else {
                Text(pick!!.optString("model").ifEmpty { tr(pick!!.optString("title")) }, style = MaterialTheme.typography.titleMedium)
                Text(tr(pick!!.optString("help")), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                if (p.isWired(pick)) Text(tr("New: not yet tried with a real printer. Stay with it while it prints."), color = MaterialTheme.colorScheme.tertiary)
                if (old != null && !p.isWired(old)) OutlinedTextField(address, { address = it }, Modifier.fillMaxWidth(), singleLine = true, label = { Text(tr("Address")) })
                OutlinedTextField(fields["name"].orEmpty(), { fields["name"] = it }, Modifier.fillMaxWidth(), singleLine = true, label = { Text(tr("Name (as you like)")) }, keyboardOptions = AS_TYPED)
                for (n in needs("needs") + needs("may_need")) OutlinedTextField(fields[n].orEmpty(), { fields[n] = it }, Modifier.fillMaxWidth(), singleLine = true,
                    label = { Text(tr(when (n) { "code" -> "Access code"; "serial" -> "Serial number"; "key" -> "API key"; "user" -> "User name"; else -> "Password" }) + if (n in needs("may_need")) " (${tr("if needed")})" else "") },
                    visualTransformation = if (n == "password") PasswordVisualTransformation() else androidx.compose.ui.text.input.VisualTransformation.None, keyboardOptions = if (n == "user" || n == "serial") AS_TYPED else SECRET)
            }
        }
    })
}

/** names of printers and codes are no words: a keyboard that corrects makes "Corona" of "Voron" */
private val AS_TYPED = KeyboardOptions(autoCorrectEnabled = false)
/** codes, keys and passwords: a keyboard that is told so neither suggests nor learns them */
private val SECRET = KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Password)

/** `10.0.2.2#http=47001,ws=47000`: other doors than usual, for people who forward ports and for the stand-in printers. */
private fun splitPorts(text: String): Pair<String, JSONObject?> {
    val (place, rest) = text.trim().split('#', limit = 2).let { it[0] to it.getOrNull(1) }
    val ports = rest?.split(',')?.mapNotNull { d -> d.split('=').takeIf { it.size == 2 }?.let { (k, v) -> v.trim().toIntOrNull()?.let { k.trim() to it } } }.orEmpty()
    return place to if (ports.isEmpty()) null else JSONObject(ports.toMap())
}
