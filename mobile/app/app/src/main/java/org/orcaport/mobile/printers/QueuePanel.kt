package org.orcaport.mobile.printers

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import org.json.JSONObject
import org.orcaport.mobile.ui.tr
import java.text.DateFormat
import java.util.Calendar
import java.util.Date

/** "today, 22:30", "tomorrow, 06:00", "Friday, 06:00"; the clock as the device writes it. [at]: seconds since 1970 */
internal fun whenIt(at: Long): String {
    val now = Calendar.getInstance(); val then = Calendar.getInstance().apply { timeInMillis = at * 1000 }
    fun day(c: Calendar) = c.get(Calendar.YEAR) * 1000 + c.get(Calendar.DAY_OF_YEAR)
    val clock = DateFormat.getTimeInstance(DateFormat.SHORT).format(Date(at * 1000))
    val tomorrow = Calendar.getInstance().apply { add(Calendar.DAY_OF_YEAR, 1) }
    val day = when (day(then)) { day(now) -> tr("today"); day(tomorrow) -> tr("tomorrow"); else -> java.text.SimpleDateFormat("EEEE", java.util.Locale.getDefault()).format(Date(at * 1000)) }
    return "$day, $clock"
}

/** What the free printer could do next: one tap to the question, never further by itself. */
@Composable
internal fun NextOne(p: Printers, id: String) {
    val next = p.next(id) ?: return
    if (p.link(id).optString("state") != "online" || p.status(id).optString("state") !in listOf("idle", "finished", "stopped", "failed")) return
    Panel(tr("Next in the queue")) {
        Text(next.optString("name"), maxLines = 2, overflow = TextOverflow.Ellipsis)
        Button({ p.prepareWaiting(next, id) }, Modifier.heightIn(min = 48.dp)) { Text(tr("Start the next one")) }
    }
}

/** All prints that wait, for every printer, in an order that can be changed. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun QueuePanel(p: Printers, id: String) {
    val list = p.waiting
    if (list.isEmpty()) return
    var gone by remember { mutableStateOf<JSONObject?>(null) }
    var times by remember { mutableStateOf(false) }
    Panel(tr("Queue")) {
        list.forEachIndexed { i, w ->
            val wid = w.optString("id"); val going = !w.isNull("job"); val name = w.optString("name")
            if (i > 0) HorizontalDivider()
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(name, maxLines = 2, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.titleSmall)
                val facts = w.optJSONObject("facts") ?: JSONObject(); val grams = facts.optJSONArray("filaments").objects().sumOf { it.optDouble("grams", 0.0) }
                val owner = p.saved.find { it.optString("id") == w.optString("printer") }?.let { title(p, it) }
                Text(listOfNotNull(if (facts.optLong("seconds") > 0) time(facts.optLong("seconds")) else null, if (grams > 0) "${"%.0f".format(grams)} g" else null, owner?.let { tr("for %s").replace("%s", it) } ?: tr("for any printer"),
                    w.optString("from").substringAfter(' ', "").takeIf { it.isNotEmpty() }?.let { tr("from %s").replace("%s", it) }).joinToString("   "), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
                if (going) Text(tr("On its way to the printer"), color = MaterialTheme.colorScheme.primary)
                if (!w.isNull("at")) Text(tr("Starts by itself:") + " " + whenIt(w.optLong("at")), color = MaterialTheme.colorScheme.tertiary)
                w.optJSONObject("trouble")?.let { Trouble(it) }
                if (!going) FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    if (!w.isNull("at")) TextButton({ p.setTime(wid, null) }, Modifier.heightIn(min = 48.dp)) { Text(tr("Don't start by itself")) }
                    else TextButton({ p.prepareWaiting(w, w.optString("printer").takeIf { o -> p.saved.any { it.optString("id") == o } } ?: id) }, Modifier.heightIn(min = 48.dp)) { Text(tr("Start") + "…") }
                    if (list.size > 1) {
                        TextButton({ p.move(wid, i - 1) }, Modifier.heightIn(min = 48.dp).semantics { contentDescription = tr("Earlier") + ": " + name }, enabled = i > 0) { Text("↑") }
                        TextButton({ p.move(wid, i + 1) }, Modifier.heightIn(min = 48.dp).semantics { contentDescription = tr("Later") + ": " + name }, enabled = i < list.size - 1) { Text("↓") }
                    }
                    TextButton({ gone = w }, Modifier.heightIn(min = 48.dp)) { Text(tr("Remove")) }
                }
            }
        }
        HorizontalDivider()
        Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).clickable { if (p.times) p.allowTimes(false) else times = true }, verticalAlignment = Alignment.CenterVertically) {
            Checkbox(p.times, { if (p.times) p.allowTimes(false) else times = true }); Text(tr("Allow starts at a set time"))
        }
    }
    gone?.let { w -> Question(tr("Remove %s from the queue?").replace("%s", w.optString("name")), tr("The model and your project are not changed."), tr("Remove"), tr("Cancel"), { gone = null }) { p.drop(w.optString("id")) } }
    if (times) Question(tr("Allow prints to start while you're away?"), tr(TIMED), tr("Allow it"), tr("Cancel"), { times = false }) { p.allowTimes(true) }
}

/** Said before the first time is set, and in the wiki. */
internal const val TIMED = "A printer that runs alone can fail, and in rare cases burn. Only do this if somebody is in the house, a smoke alarm is near, and you know this print. " +
    "The program has to stay open, or the print station on. It only starts if the printer is just as you left it: nothing printed since, the same filament, and still connected."

/** A print out of the queue, or one of several printers: its slots, then the question about the plate. */
@Composable
internal fun WaitingDialog(p: Printers) {
    val s = p.starting ?: return
    val name = p.saved.find { it.optString("id") == s.printer }?.let { title(p, it) }.orEmpty()
    val more = p.rounds.size
    Dialog({ if (!s.running) p.later() }, DialogProperties(usePlatformDefaultWidth = false, dismissOnClickOutside = false)) {
        Surface(Modifier.padding(16.dp).widthIn(max = 640.dp).fillMaxWidth(), MaterialTheme.shapes.extraLarge, MaterialTheme.colorScheme.surface) {
            Column(Modifier.verticalScroll(rememberScrollState()).padding(20.dp), Arrangement.spacedBy(12.dp)) {
                if (more > 0) Text(tr("After this one: %s more").replace("%s", more.toString()), color = MaterialTheme.colorScheme.onSurfaceVariant)
                // a print for any printer: which one takes it?
                val others = p.saved.filter { (it.optString("family") == "bambu") == s.project }
                if (s.free && others.size > 1 && !s.running && s.state != "done") Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    for (o in others) FilterChip(o.optString("id") == s.printer, { p.prepareWaiting(s.waiting!!, o.optString("id")) }, { Text(title(p, o)) }, Modifier.heightIn(min = 48.dp))
                }
                Plate(p, s.printer, name) { p.later() }
                if (!s.running && s.state != "done") TextButton({ p.later() }, Modifier.align(Alignment.End).heightIn(min = 48.dp)) { Text(tr(if (more > 0) "Leave this one in the queue" else "Leave it in the queue")) }
            }
        }
    }
}

/** When it shall start: in steps of ten minutes, and what it means. */
@Composable
internal fun TimeDialog(name: String, close: () -> Unit, set: (Long) -> Unit) {
    val step = 600L
    var at by remember { mutableStateOf((System.currentTimeMillis() / 1000 + 3600) / step * step + step) }
    fun by(seconds: Long) { val now = System.currentTimeMillis() / 1000; at = (at + seconds).coerceIn((now / step + 1) * step, now + 6 * 86_400L) }
    AlertDialog(close, { Button({ set(at); close() }, Modifier.heightIn(min = 48.dp)) { Text(tr("The plate is empty, start it then")) } }, dismissButton = { TextButton(close, Modifier.heightIn(min = 48.dp)) { Text(tr("Cancel")) } },
        title = { Text(tr("When should it start?")) }, text = {
            Column(Modifier.verticalScroll(rememberScrollState()), Arrangement.spacedBy(12.dp)) {
                Text(name, maxLines = 2, overflow = TextOverflow.Ellipsis)
                Text(whenIt(at), style = MaterialTheme.typography.headlineMedium)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    for ((label, seconds) in listOf("− 1 h" to -3600L, "− 10 min" to -step, "+ 10 min" to step, "+ 1 h" to 3600L)) OutlinedButton({ by(seconds) }, Modifier.weight(1f).heightIn(min = 48.dp), contentPadding = PaddingValues(2.dp)) { Text(label, maxLines = 1) }
                }
                Text(tr("Is the plate empty, and will it stay empty until then? You might not be there when it starts."), color = MaterialTheme.colorScheme.error)
            }
        })
}

/** "To several printers": each gets the file and its own question. */
@Composable
internal fun SeveralDialog(p: Printers, close: () -> Unit, go: (List<String>) -> Unit) {
    val chosen = remember { mutableStateListOf<String>() }
    AlertDialog(close, { Button({ go(p.saved.map { it.optString("id") }.filter { it in chosen }); close() }, Modifier.heightIn(min = 48.dp), enabled = chosen.isNotEmpty()) { Text(tr("Go on")) } },
        dismissButton = { TextButton(close, Modifier.heightIn(min = 48.dp)) { Text(tr("Cancel")) } }, title = { Text(tr("Print on which printers?")) }, text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                Text(tr("Each one gets the file and its own question whether the plate is empty. Those that are busy or off wait in the queue."), Modifier.padding(bottom = 8.dp), color = MaterialTheme.colorScheme.onSurfaceVariant)
                for (one in p.saved) {
                    val id = one.optString("id"); val turn = { if (!chosen.remove(id)) chosen.add(id); Unit }
                    Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).clickable(onClick = turn), verticalAlignment = Alignment.CenterVertically) { Checkbox(id in chosen, { turn() }); Text(title(p, one)); p.link(id).optJSONObject("info")?.optString("model")?.takeIf { it.isNotEmpty() }?.let { Text("   $it", color = MaterialTheme.colorScheme.onSurfaceVariant) } }
                }
            }
        })
}
