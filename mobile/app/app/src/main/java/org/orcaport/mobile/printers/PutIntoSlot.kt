package org.orcaport.mobile.printers

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import bench.parts.SlotDisc
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.json.JSONObject
import org.orcaport.mobile.AppState
import org.orcaport.mobile.engine.jobj
import org.orcaport.mobile.ui.tr

/**
 * "Put into slot": a spool of "My spools" is told to the printer. Begins at a slot, and the spool is chosen, or at a spool, and the slot is chosen.
 * What fits, every question and every answer come from the library (`printers.fill`); nothing is sent before the person has chosen both.
 */
class PutIntoSlot(private val app: AppState) {
    var open by mutableStateOf(false); private set
    var printer by mutableStateOf<String?>(null); private set
    /** as `status.slots` has it */
    var slot by mutableStateOf<JSONObject?>(null); private set
    /** a row of "My spools" */
    var spool by mutableStateOf<JSONObject?>(null); private set
    /** the spools to choose from, the likeliest first; null while they are looked up */
    var spools by mutableStateOf<List<JSONObject>?>(null); private set
    var busy by mutableStateOf(false); private set
    /** longer than printers usually take */
    var slow by mutableStateOf(false); private set
    /** the last `printer_fill` */
    var told by mutableStateOf<JSONObject?>(null); private set
    private var job = -1L
    private val early = HashMap<Long, JSONObject>()

    /** the connected printers that can be told what hangs in their slots, as they are right now */
    val printers: List<String> get() = app.printers.saved.map { it.optString("id") }.filter { app.printers.link(it).optString("state") == "online" && app.printers.can(it, "fill") }
    fun slotsOf(id: String): List<JSONObject> = app.printers.status(id).optJSONArray("slots").objects().filter { !it.optBoolean("external") }
    /** where a spool hangs: the printer and its slot */
    fun placeOf(spool: String): Pair<String, JSONObject>? = printers.firstNotNullOfOrNull { id -> slotsOf(id).find { it.optJSONObject("mine")?.optString("spool") == spool && spool.isNotEmpty() }?.let { id to it } }

    fun atSlot(id: String, slot: JSONObject) {
        clear(); printer = id; this.slot = slot; open = true; spools = null
        val now = slot.optJSONObject("mine") ?: slot
        app.scope.launch {
            val like = jobj("type" to slot.optString("material"), "brand" to now.optString("brand"), "preset" to now.optString("preset"), "color" to slot.optJSONArray("colors").strings().firstOrNull().orEmpty())
            spools = app.shelf.later(jobj("do" to "choices", "filament" to like)).optJSONArray("list").objects()
        }
    }
    fun atSpool(id: String) {
        clear()
        app.scope.launch { spool = app.shelf.later(jobj("do" to "spool", "id" to id)).optJSONObject("row") ?: return@launch; printer = printers.singleOrNull(); open = true }
    }
    val canScan: Boolean get() = app.scan.reader != null
    /** the tag of the spool says which one it is, and then it goes into the slot */
    fun scan() = app.scan.begin(::chooseSpool)
    fun choosePrinter(id: String) { printer = id }
    fun chooseSlot(s: JSONObject) { slot = s; put(null) }
    fun chooseSpool(s: JSONObject) { spool = s; put(null) }
    fun close() { open = false; clear() }
    fun toSpools() { close(); app.shelf.act("show", "", "") }
    private fun clear() { printer = null; slot = null; spool = null; spools = null; told = null; busy = false; job = -1 }

    /** [yes]: what the printer takes instead, after the person has agreed to it */
    fun put(yes: String?) {
        val s = spool ?: return
        run("printers.fill", "spool" to jobj("id" to s.optString("id"), "brand" to s.optString("brand"), "name" to s.optString("name"), "material" to s.optString("kind"), "color" to s.optString("color"), "preset" to s.optString("preset")), "yes" to yes)
    }
    fun back() = run("printers.fill_back")
    /** without the dialog: the printer has forgotten what was put there */
    fun again(id: String, slot: JSONObject) { clear(); printer = id; this.slot = slot; open = true; run("printers.fill_again") }
    fun leave(id: String, slot: JSONObject) = app.scope.launch { app.printers.fill("printers.fill_forget", jobj("id" to id, "slot" to slot.optString("id"))) }

    private fun run(command: String, vararg more: Pair<String, Any?>) {
        val id = printer ?: return; val at = slot?.optString("id") ?: return
        busy = true; slow = false; told = null; job = -1; early.clear()
        app.scope.launch {
            val r = app.printers.fill(command, jobj("id" to id, "slot" to at, *more))
            r.optJSONObject("failed")?.let { told = jobj("state" to "error", "error" to it); busy = false; return@launch }
            job = r.optLong("job", -1); early.remove(job)?.let(::take)
        }
        app.scope.launch { delay(8000); if (busy) slow = true }
    }
    /** `printer_fill`; it may be here before the number of the job is */
    fun take(data: JSONObject) {
        if (!busy) return
        if (data.optLong("job") != job) { early[data.optLong("job")] = data; return }
        told = data; busy = false
    }
}

@Composable
fun PutIntoSlotDialog(app: AppState) {
    val f = app.filling
    // while a tag is read this box steps aside, and comes back when nothing was found
    if (!f.open || app.scan.open) return
    val slot = f.slot?.let { s -> f.printer?.let { id -> f.slotsOf(id).find { it.optString("id") == s.optString("id") } } ?: s }
    val spool = f.spool; val told = f.told; val state = told?.optString("state")
    val title = when {
        slot != null && spool == null && !f.busy && told == null -> tr("What hangs in slot %s?").replace("%s", slot.optString("label"))
        slot == null && spool != null -> tr("Where does spool %s hang?").replace("%s", "${spool.optInt("number")}")
        else -> tr("Slot %s").replace("%s", slot?.optString("label").orEmpty())
    }
    Sheet(title, f::close, {
        when {
            state == "ask" -> { TextButton(f::close) { Text(tr("Cancel")) }; Button({ f.put(told.optString("number")) }) { Text(tr("Put in as %s").replace("%s", told.optString("name"))) } }
            state == "done" -> { if (told.optBoolean("back")) TextButton({ f.back() }) { Text(tr("Put back what was there")) }; Button(f::close) { Text(tr("Done")) } }
            state == "error" -> { TextButton(f::close) { Text(tr("Close")) }; if (spool != null) Button({ f.put(null) }) { Text(tr("Try again")) } }
            else -> TextButton(f::close) { Text(tr(if (f.busy) "Close" else "Cancel")) }
        }
    }) {
        when {
            f.busy -> Row(verticalAlignment = Alignment.CenterVertically) { CircularProgressIndicator(Modifier.size(24.dp), strokeWidth = 2.dp); Text(tr(if (f.slow) "The printer has not confirmed this yet." else "Waiting for the printer"), Modifier.padding(start = 12.dp)) }
            state == "ask" -> told.optJSONArray("lines").strings().forEach { Text(tr(it)) }
            state == "done" -> Text(tr(told.optString("text")))
            state == "error" -> { val e = told.optJSONObject("error"); Text(tr(e?.optString("text").orEmpty()), color = MaterialTheme.colorScheme.error); e?.optString("hint")?.takeIf { it.isNotEmpty() }?.let { Text(tr(it), color = soft) } }
            spool == null -> SpoolList(f)
            f.printer == null -> if (f.printers.isEmpty()) Text(tr("No printer that is connected and free can be told.")) else for (id in f.printers) Line(tr("Choose"), { f.choosePrinter(id) }) { Text(app.printers.nameOf(id), Modifier.weight(1f)) }
            else -> SlotList(f, app.printers.nameOf(f.printer!!))
        }
        if (!f.busy && told == null) Text(tr("New: OneSlicer has only tried this with simulated printers. Look at the printer's screen afterwards."), style = MaterialTheme.typography.bodySmall, color = soft)
    }
    // the printer went away or began to print: nothing can be chosen any more
    val gone = !f.busy && told == null && f.printer != null && f.printer !in f.printers
    LaunchedEffect(gone) { if (gone) { f.close(); app.toast = tr("While the printer works its slots stay as they are.") } }
}

@Composable
private fun Line(what: String, pick: () -> Unit, content: @Composable androidx.compose.foundation.layout.RowScope.() -> Unit) =
    Row(Modifier.fillMaxWidth().heightIn(min = 56.dp).clickable(onClickLabel = what, role = Role.Button, onClick = pick), Arrangement.Start, Alignment.CenterVertically, content)

@Composable
private fun SpoolList(f: PutIntoSlot) {
    val list = f.spools
    Text(tr("Choose it from \"My spools\". The printer then shows the same filament and color."), color = soft)
    if (f.canScan) OutlinedButton(f::scan, Modifier.heightIn(min = 48.dp)) { Text(tr("Scan the spool")) }
    if (list?.isEmpty() == true) { Text(tr("There is no spool in \"My spools\" yet. Add what you have at home there.")); OutlinedButton(f::toSpools, Modifier.heightIn(min = 48.dp)) { Text(tr("My spools")) } }
    for (s in list.orEmpty()) Line(tr("Put into this slot"), { f.chooseSpool(s) }) {
        SlotDisc(listOfNotNull(org.orcaport.mobile.look.colorOf(s.optString("color"))), s.optInt("share") / 100f, bench.parts.Hang.Loaded, 36.dp); Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text("${s.optInt("number")}  ${s.optString("title")}", maxLines = 2, overflow = TextOverflow.Ellipsis)
            Text(listOfNotNull(s.optString("about"), s.optString("left"), f.placeOf(s.optString("id"))?.let { tr("now in slot %s").replace("%s", it.second.optString("label")) }).joinToString("  ·  "), style = MaterialTheme.typography.bodySmall, color = soft)
        }
    }
}

@Composable
private fun SlotList(f: PutIntoSlot, name: String) {
    val spool = f.spool ?: return
    Row(verticalAlignment = Alignment.CenterVertically) {
        SlotDisc(listOfNotNull(org.orcaport.mobile.look.colorOf(spool.optString("color"))), spool.optInt("share") / 100f, bench.parts.Hang.Loaded, 36.dp)
        Column(Modifier.padding(start = 12.dp)) { Text(spool.optString("title")); Text(spool.optString("about"), style = MaterialTheme.typography.bodySmall, color = soft) }
    }
    Text(tr("Choose the slot of %s. The printer then shows the same filament and color.").replace("%s", name), color = soft)
    for (s in f.slotsOf(f.printer!!)) { val x = placeOf(s); val empty = s.opt("filled") == false
        val words: @Composable androidx.compose.foundation.layout.RowScope.() -> Unit = {
            SlotDisc(x.colors, x.share, x.hang, 36.dp); Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) { Text(x.label); Text(if (empty) tr("empty: put the spool in first") else tr("now %s").replace("%s", x.title), style = MaterialTheme.typography.bodySmall, color = soft) }
        }
        if (empty) Row(Modifier.fillMaxWidth().heightIn(min = 56.dp).semantics(mergeDescendants = true) { contentDescription = "${x.name}, ${tr("empty: put the spool in first")}" }, Arrangement.Start, Alignment.CenterVertically, words)
        else Line(tr("Put into this slot"), { f.chooseSlot(s) }, words)
    }
}
