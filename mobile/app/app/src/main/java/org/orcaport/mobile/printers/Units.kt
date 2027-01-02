package org.orcaport.mobile.printers

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Checkbox
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import bench.parts.Hang
import bench.parts.JoinPicture
import bench.parts.JoinPlace
import bench.parts.JoinWant
import bench.parts.SlotDisc
import bench.parts.UnitDrawing
import bench.parts.UnitLook
import bench.model.UnitRows
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.AppState
import org.orcaport.mobile.engine.jobj
import org.orcaport.mobile.ui.tr

/** What a unit's place for [n] of one kind is worth: `ams_2_pro*2`, `indx:8*1`, as `units.rs` writes it. */
private data class Chosen(val id: String, val slots: Int, val count: Int, val usual: Int) { override fun toString() = "$id${if (slots == usual) "" else ":$slots"}*$count" }

private fun look(name: String) = when (name) { "box" -> UnitLook.Box; "arms" -> UnitLook.Arms; "single" -> UnitLook.Single; "tools" -> UnitLook.Tools; else -> UnitLook.None }

/**
 * The filament unit of the printer: chosen once, or recognized when the printer is connected. The table of units, what fits together and all words come
 * from the library (`units.state`, `printers.unit_*`); this keeps what is on the screen.
 */
class FilamentUnits(private val app: AppState) {
    /** `units.state` */
    var state by mutableStateOf(JSONObject())
        private set
    /** the choice in pictures is open */
    var open by mutableStateOf(false)
    /** "Take over what is loaded": the slots as they are, for a last look */
    var taking by mutableStateOf<List<JSONObject>?>(null)
    /** the filaments in the order of the slots is open */
    var ordering by mutableStateOf(false)
    /** which spool belongs where, for a print that goes to the printer on a card: `printers.print_info` */
    var card by mutableStateOf<JSONObject?>(null)
    /** the printer whose slots were taken over, and what was in them then */
    private var snapshot: Pair<String, JSONArray>? = null
    /** what hangs there now instead */
    var changed by mutableStateOf<List<String>>(emptyList())
        private set
    /** the question that was answered with "not now", until the program is started again */
    private var later by mutableStateOf("")

    val plan: JSONObject? get() = state.optJSONObject("plan")
    val order: String get() = plan?.optString("order").orEmpty()
    val slots: Int get() = plan?.optInt("slots") ?: 0
    val offers: List<JSONObject> get() = state.optJSONArray("offers").objects()
    /** the connected printer these presets are for */
    val printer: String? get() = if (state.isNull("id")) null else state.optString("id").takeIf { app.printers.link(it).optString("state") == "online" }
    /** what that printer says about its software, "" when none is connected */
    val firmware: String get() = printer?.let { app.printers.link(it).optJSONObject("info")?.optString("firmware") }.orEmpty()

    fun load() = app.scope.launch {
        val r = try { app.engine.obj("units.state", jobj("current" to app.printers.current)) } catch (_: Exception) { return@launch }
        if (!r.has("failed")) state = r
        compare()
    }

    /** "Your K2 Plus has 1 CFS with 4 spools. Use them?" Null when that is known already, or was answered. */
    val question: JSONObject? get() = state.optJSONObject("seen")?.takeIf { printer != null && it.optString("question") != later && (it.optString("with") != state.optString("chosen") || it.optBoolean("size_open") && state.isNull("chosen")) }
    fun notNow() { later = question?.optString("question").orEmpty() }

    /** [with]: as `units.rs` writes it, "none" for nothing. [take]: the filaments of the printer come into the project afterwards */
    fun choose(with: String, take: Boolean = false) = app.scope.launch {
        val r = try { app.engine.obj("units.choose", jobj("with" to with, "fill" to !take)) } catch (e: Exception) { app.toast = e.message; return@launch }
        if (r.optBoolean("canceled")) return@launch
        open = false
        r.optJSONObject("presets")?.let { app.presets = it; app.redraw() }
        app.toast = when {
            r.has("nozzle") -> tr("These settings are for a %s mm nozzle.").replace("%s", r.optString("nozzle"))
            r.optBoolean("pauses") -> tr("The printer's settings pause at each change of filament. Put T[next_extruder] into its G-code for a filament change.")
            else -> null
        }
        load().join()
        if (take) printer?.let { lookAt(it).join() }
    }

    /** what a choice brings with it, before it is made */
    suspend fun planOf(with: String): JSONObject? = runCatching { app.engine.pure("printers.unit_plan", jobj("model" to state.optString("model"), "with" to with)) as? JSONObject }.getOrNull()

    /** After the setup: one question for a printer that can have a unit and was never asked about. Skipped when it is connected and tells by itself. */
    fun afterSetup(page: String) = app.scope.launch {
        if (page.startsWith("filament")) return@launch
        load().join()
        if (state.optBoolean("known") && offers.isNotEmpty() && state.isNull("chosen") && state.isNull("seen")) open = true
    }

    /** the rows of the settings: what the printer has, and what can be done with it */
    val rows: UnitRows? get() {
        if (offers.isEmpty() || state.isNull("offers")) return null
        val there = printer?.let { app.printers.status(it).optJSONArray("slots").objects() }.orEmpty()
        val many = app.presets.optJSONArray("filaments").objects().count { !it.optBoolean("mixed") } > 1
        val built = offers.all { it.optBoolean("built_in") }
        return UnitRows(
            plan?.takeIf { slots > 0 }?.optString("say") ?: if (state.isNull("chosen")) null else "", if (slots > 0) plan?.optString("why").orEmpty() else "", built, question?.optString("question"),
            there.any { it.opt("filled") != false && (!it.optBoolean("external") || there.size == 1) }, order == "file" && many, plan?.optBoolean("tools") == true, changed)
    }

    fun act(what: String) {
        when (what) {
            "unit" -> open = true
            "take" -> look()
            "order" -> ordering = true
            "later" -> notNow()
            // an INDX does not say how many tools it has: that is the second touch
            "use" -> question?.let { q -> if (q.optBoolean("size_open")) open = true else choose(q.optString("with"), take = q.optInt("spools") > 0) }
        }
    }

    /** to the page where a printer is added: a connected one tells its unit and its spools by itself */
    fun connect() { open = false; app.look?.classic("device") ?: run { app.tab = org.orcaport.mobile.MainTab.Device } }

    /** opens "Take over what is loaded" */
    fun look() { printer?.let(::lookAt) }
    fun lookAt(id: String) = app.scope.launch { from = id; taking = app.printers.loaded(id) }
    private var from: String? = null

    fun take(slots: List<JSONObject>) = app.scope.launch {
        val id = from ?: return@launch
        val before = JSONArray(app.printers.status(id).optJSONArray("slots").objects().filter { !it.optBoolean("external") })
        taking = null
        app.printers.takeSlots(id, slots).join()
        snapshot = id to before; changed = emptyList()
    }

    /** What was taken over is a snapshot: is it still what hangs there? */
    suspend fun compare() {
        val (id, before) = snapshot ?: return
        if (app.printers.link(id).optString("state") != "online") return
        changed = (runCatching { app.engine.pure("printers.unit_changed", jobj("id" to id, "before" to before)) }.getOrNull() as? JSONArray).strings()
    }

    /** The filaments of the project in another order, with everything that is printed from them. */
    fun reorder(order: List<Int>, slice: Boolean) = app.scope.launch {
        val r = try { app.engine.obj("filaments.order", jobj("order" to JSONArray(order))) } catch (e: Exception) { app.toast = e.message; return@launch }
        if (r.has("unsaved")) { app.toast = tr("Save your changes to %s first, or discard them.").replace("%s", r.optString("unsaved")); return@launch }
        ordering = false
        r.optJSONObject("presets")?.let { app.presets = it }; r.optJSONObject("project")?.let { app.project = it }
        app.redraw()
        if (slice) app.slice(app.project.optInt("current_plate"))
    }

    /** After a file was saved for a card: where the spools belong, if there is more than one filament and a unit. */
    fun forCard(plate: Int) = app.scope.launch {
        if (plan == null || slots == 0) return@launch
        val info = try { app.engine.obj("printers.print_info", jobj("plate" to plate)) } catch (_: Exception) { return@launch }
        if (info.optJSONArray("filaments").objects().count { it.optBoolean("used") } > 1) card = info
    }
}

internal val soft @Composable get() = MaterialTheme.colorScheme.onSurfaceVariant

/** A window of its own, as wide as the picture needs. */
@Composable
internal fun Sheet(title: String, close: () -> Unit, buttons: @Composable () -> Unit, content: @Composable ColumnScope.() -> Unit) = Dialog(close, DialogProperties(usePlatformDefaultWidth = false)) {
    Surface(Modifier.padding(12.dp).widthIn(max = 640.dp).fillMaxWidth(), shape = org.orcaport.mobile.ui.keyShape(), border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant)) {
        Column(Modifier.padding(16.dp)) {
            Text(title, style = MaterialTheme.typography.titleLarge)
            Column(Modifier.weight(1f, fill = false).padding(top = 8.dp).verticalScroll(rememberScrollState()), Arrangement.spacedBy(12.dp), content = content)
            Row(Modifier.fillMaxWidth().padding(top = 12.dp), Arrangement.spacedBy(8.dp, Alignment.End)) { buttons() }
        }
    }
}

@Composable
fun UnitDialogs(app: AppState) {
    val u = app.units
    // again when other presets are chosen, when a printer answers, and when a spool is changed
    val links = app.printers.saved.joinToString { app.printers.link(it.optString("id")).optString("state") } + app.printers.current
    val loaded = u.printer?.let { app.printers.status(it).opt("units").toString() + app.printers.status(it).opt("slots").toString() }
    LaunchedEffect(app.presets, links, loaded, app.ready) { if (app.ready) u.load() }
    if (u.open) UnitDialog(u) { u.open = false }
    u.taking?.let { TakeDialog(app, it) { u.taking = null } }
    if (u.ordering) OrderDialog(app) { u.ordering = false }
    u.card?.let { CardSlots(app, it) { u.card = null } }
    PutIntoSlotDialog(app)
    TagScanDialog(app)
}

/** "Filament unit": what the printer has, as pictures. One touch, and for INDX a second one for the number of tools. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun UnitDialog(u: FilamentUnits, close: () -> Unit) {
    val now = remember { mutableStateListOf<Chosen>().apply { addAll(chosen(u)) } }
    var trouble by remember { mutableStateOf<String?>(null) }
    var plan by remember { mutableStateOf<JSONObject?>(null) }
    val with = if (now.isEmpty()) "none" else now.joinToString("+")
    LaunchedEffect(with) { plan = u.planOf(with); trouble = plan?.optString("trouble")?.takeIf { plan?.isNull("trouble") == false } }
    val printer = u.state.optString("printer")
    Sheet(tr("Filament unit"), close, { TextButton(close) { Text(tr("Cancel")) }; Button({ u.choose(with) }, enabled = trouble == null && plan != null) { Text(tr("Use it")) } }) {
        Text(tr("What feeds the filament into your %s?").replace("%s", printer), color = soft)
        if (u.offers.isEmpty()) Text(tr("The settings for this printer have no filament unit."))
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Card(UnitLook.None, 1, tr("None"), tr("One spool on the holder"), now.isEmpty(), Modifier.fillMaxRowHeight()) { now.clear() }
            for (o in u.offers) {
                val id = o.optString("id"); val sizes = o.optJSONArray("slots").numbers(); val mine = now.find { it.id == id }
                Card(look(o.optString("look")), mine?.slots ?: sizes.first(), o.optString("name"), sizes.sorted().joinToString(" " + tr("or") + " ") + " " + tr(if (o.optString("look") == "tools") "tools" else if (sizes == listOf(1)) "slot" else "slots"), mine != null, Modifier.fillMaxRowHeight()) {
                    // units that go together are added; anything else takes the place of what was chosen
                    if (mine != null) now.remove(mine) else { val add = Chosen(id, sizes.first(), 1, sizes.first()); if (now.any { it.id !in o.optJSONArray("goes_with").strings() }) now.clear(); now.add(add) }
                }
            }
        }
        for (x in now.toList()) {
            val o = u.offers.find { it.optString("id") == x.id } ?: continue
            val sizes = o.optJSONArray("slots").numbers()
            if (sizes.size > 1) Column {
                Text(tr(if (o.optString("look") == "tools") "How many tools?" else "How many slots?"), style = MaterialTheme.typography.labelLarge)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) { for (n in sizes.sorted()) FilterChip(x.slots == n, { now[now.indexOf(x)] = x.copy(slots = n) }, { Text("$n") }, Modifier.heightIn(min = 48.dp)) }
            }
            if (o.optInt("most") > 1) Column {
                Text(tr("How many %s?").replace("%s", o.optString("name")), style = MaterialTheme.typography.labelLarge)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) { for (n in 1..o.optInt("most")) FilterChip(x.count == n, { now[now.indexOf(x)] = x.copy(count = n) }, { Text("$n") }, Modifier.heightIn(min = 48.dp)) }
            }
            o.optString("note").takeIf { it.isNotEmpty() }?.let { Text(tr(it), style = MaterialTheme.typography.bodyMedium, color = soft) }
        }
        trouble?.let { Text(tr(it), color = MaterialTheme.colorScheme.error) }
        plan?.optString("why")?.takeIf { now.isNotEmpty() && trouble == null }?.let { Text(tr(it)) }
        if (u.printer == null && u.offers.isNotEmpty()) Row(verticalAlignment = Alignment.CenterVertically) {
            Text(tr("A connected printer tells by itself what it has, and which spools are in it."), Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium, color = soft)
            TextButton(u::connect, Modifier.padding(start = 8.dp)) { Text(tr("Connect the printer")) }
        }
    }
}

@Composable
private fun Card(look: UnitLook, slots: Int, name: String, note: String, on: Boolean, tall: Modifier, pick: () -> Unit) = Surface(
    tall.width(144.dp).semantics(mergeDescendants = true) { role = Role.RadioButton; selected = on; contentDescription = "$name, $note" }.clickable(onClick = pick), shape = org.orcaport.mobile.ui.keyShape(),
    border = BorderStroke(if (on) 2.dp else 1.dp, if (on) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outlineVariant), color = if (on) MaterialTheme.colorScheme.secondaryContainer else MaterialTheme.colorScheme.surface) {
    Column(Modifier.padding(8.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        UnitDrawing(look, slots, Modifier.size(120.dp, 64.dp), MaterialTheme.colorScheme.onSurface)
        Text(name, style = MaterialTheme.typography.labelLarge, textAlign = TextAlign.Center, maxLines = 2, overflow = TextOverflow.Ellipsis)
        Text(note, style = MaterialTheme.typography.bodySmall, color = soft, textAlign = TextAlign.Center)
    }
}

private fun JSONArray?.numbers(): List<Int> = this?.let { a -> List(a.length()) { a.getInt(it) } } ?: emptyList()

private fun chosen(u: FilamentUnits): List<Chosen> {
    val kept = (u.question?.optString("with") ?: u.state.optString("chosen").takeIf { !u.state.isNull("chosen") }).orEmpty()
    return kept.split('+').mapNotNull { one ->
        val (name, count) = one.split('*').takeIf { it.size == 2 } ?: return@mapNotNull null
        val o = u.offers.find { it.optString("id") == name.substringBefore(':') } ?: return@mapNotNull null
        val usual = o.optJSONArray("slots").numbers().first()
        Chosen(o.optString("id"), name.substringAfter(':', "$usual").toInt(), count.toInt(), usual)
    }
}

/** A spool of the printer as the picture shows it. */
fun placeOf(s: JSONObject): JoinPlace {
    val label = s.optString("label"); val hang = when (s.opt("filled")) { true -> Hang.Loaded; false -> Hang.Empty; else -> Hang.Unknown }
    // what is not known can also come as null
    fun tells(key: String) = s.has(key) && !s.isNull(key)
    val outside = s.optBoolean("external")
    // a spool that was put there by name is more exact than what the printer makes of it
    val what = s.optJSONObject("mine")?.optString("title")?.ifEmpty { null } ?: s.optString("name").ifEmpty { s.optString("material") }
    val left = if (tells("grams")) "${Math.round(s.optDouble("grams"))} g" else if (tells("percent")) "${s.optInt("percent")} %" else ""
    return JoinPlace(
        s.optString("id"), if (outside) tr("Holder") else label, if (outside || label.startsWith("Tool") || label.startsWith("Gate")) tr(label) else tr("Slot") + " " + label,
        s.optJSONArray("colors").strings().mapNotNull { org.orcaport.mobile.look.colorOf(it) }.ifEmpty { listOfNotNull(org.orcaport.mobile.look.colorOf(s.optString("color"))) },
        if (tells("grams")) (s.optDouble("grams") / 1000).toFloat() else if (tells("percent")) s.optInt("percent") / 100f else 1f, hang,
        when { what.isNotEmpty() -> what; hang == Hang.Empty -> tr("empty"); else -> tr("unknown") }, listOf(s.optString("material").takeUnless { what.contains(it, true) }.orEmpty(), left).filter { it.isNotEmpty() }.joinToString(", "),
    )
}

private fun wantOf(i: Int, f: JSONObject, wrong: Boolean = false) = JoinWant(i + 1, org.orcaport.mobile.look.colorOf(f.optString("color")) ?: Color.Gray, f.optString("material").ifEmpty { tr("unknown") }, if (f.optDouble("grams", 0.0) > 0) "${Math.ceil(f.optDouble("grams")).toInt()} g" else "", wrong)

/** Before the print: the colors of the plate and the slots of the printer, joined; and in words what is wrong. */
@Composable
internal fun Joined(p: Printers, id: String, s: Sending) {
    val now = p.status(id); val used = s.used
    // most spool holders can only feed a print with one filament
    val slots = now.optJSONArray("slots").objects().filter { !it.optBoolean("external") || it.optBoolean("beside") || used.size == 1 }
    LaunchedEffect(s, s.slots.toList(), now.opt("slots").toString(), now.opt("refill")) { p.check(s) }
    var all by remember(s) { mutableStateOf(false) }
    // with four boxes there are many slots; those that cannot help come when they are asked for
    val shown = if (all || slots.size <= 8) slots else slots.filter { x -> x.opt("filled") != false || x.optString("id") in s.slots }
    JoinPicture(used.map { i -> wantOf(i, s.filaments[i], s.open(i).isNotEmpty()) }, shown.map(::placeOf), used.map { s.slots[it] }, { k, to -> s.slots[used[k]] = to }, plate = s.plate)
    if (shown.size < slots.size) TextButton({ all = true }) { Text(tr("Show the empty slots, too")) }
    if (used.size > 1) Text(tr("Drag a filament to its slot, or touch one after the other."), style = MaterialTheme.typography.bodySmall, color = soft)
    for (i in used) for (w in s.said(i)) {
        val text = w.optString("text"); val weight = w.optString("weight"); val key = "$i $text"
        val tone = when (weight) { "stop" -> MaterialTheme.colorScheme.error; "ask", "care" -> org.orcaport.mobile.ui.OrcaColors.warning; else -> soft }
        Row(verticalAlignment = Alignment.Top) {
            Text("${i + 1}", Modifier.width(24.dp), style = MaterialTheme.typography.labelLarge, color = tone)
            Column {
                Text(tr(text), color = if (weight == "note") soft else tone, style = MaterialTheme.typography.bodyMedium)
                if (weight == "ask") Row(Modifier.heightIn(min = 48.dp).clickable { if (key in s.yes) s.yes.remove(key) else s.yes.add(key) }, verticalAlignment = Alignment.CenterVertically) { Checkbox(key in s.yes, null); Spacer(Modifier.width(8.dp)); Text(tr("Print it like this all the same")) }
            }
        }
    }
    if (p.can(id, "refill") && used.isNotEmpty()) Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).clickable { p.act("refill", "on" to !now.optBoolean("refill")) }, verticalAlignment = Alignment.CenterVertically) {
        Checkbox(now.optBoolean("refill"), null, Modifier.padding(12.dp)); Column { Text(tr("Refill from the same filament")); Text(tr("When a spool runs out, the printer goes on with another one of the same kind. The printer keeps this setting."), style = MaterialTheme.typography.bodySmall, color = soft) }
    }
}

/** The filament units on the page of the printer: what is in the slots, and how dry the boxes are. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun Loaded(slots: List<JSONObject>, units: List<JSONObject>, /** a printer that can be told what hangs there */ id: String? = null, filling: PutIntoSlot? = null) {
    for ((unit, some) in slots.sortedBy { it.optBoolean("external") }.groupBy { it.optString("unit") }) {   // the holder comes last
        val u = units.find { it.optString("label") == unit && unit.isNotEmpty() }
        Row(verticalAlignment = Alignment.CenterVertically) {
            if (unit.isNotEmpty()) Text(tr(unit), style = MaterialTheme.typography.labelLarge)
            val air = listOfNotNull(
                u?.optString("air")?.takeIf { it.isNotEmpty() }?.let { tr(it) + if (u.has("humidity")) " (${u.optInt("humidity")} %)" else "" },
                if (u?.optBoolean("drying") == true) (if (u.has("dry_left")) tr("dries for another %s").replace("%s", time(u.optLong("dry_left") * 60)) else tr("dries")) else null,
            ).joinToString(", ")
            if (air.isNotEmpty()) Text((if (unit.isEmpty()) "" else "  ·  ") + air, style = MaterialTheme.typography.bodyMedium, color = if (u?.optString("air") == "damp") org.orcaport.mobile.ui.OrcaColors.warning else soft)
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            for (slot in some) { val x = placeOf(slot)
                val told = filling != null && id != null && !slot.optBoolean("external") && slot.opt("filled") != false
                Row(Modifier.widthIn(min = 150.dp).then(if (told) Modifier.heightIn(min = 48.dp).clickable(onClickLabel = tr("Choose the spool"), role = Role.Button) { filling.atSlot(id, slot) } else Modifier).semantics(mergeDescendants = true) { contentDescription = listOf(x.name, x.title, x.note).filter { it.isNotEmpty() }.joinToString(", ") }, verticalAlignment = Alignment.CenterVertically) {
                    SlotDisc(x.colors, x.share, x.hang, 36.dp)
                    Column(Modifier.padding(start = 8.dp)) {
                        Text(x.label + if (slot.optBoolean("active")) "  •" else "", style = MaterialTheme.typography.labelLarge)
                        Text(listOf(x.title, x.note).filter { it.isNotEmpty() }.joinToString(", "), style = MaterialTheme.typography.bodyMedium, color = soft)
                        atPrinter(slot, x.title)?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = soft) }
                    }
                }
            }
        }
    }
    if (filling != null && id != null) {
        for (slot in slots) slot.optJSONObject("lost")?.let { was ->
            Text(tr("You put %1 into slot %2. The printer says %3 now.").replace("%1", was.optString("title")).replace("%2", slot.optString("label")).replace("%3", s(slot)), color = org.orcaport.mobile.ui.OrcaColors.warning)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) { TextButton({ filling.again(id, slot) }) { Text(tr("Put it in again")) }; TextButton({ filling.leave(id, slot) }) { Text(tr("It is another spool")) } }
        }
        if (slots.any { !it.optBoolean("external") }) Text(tr("Touch a slot to choose the spool that hangs there."), style = MaterialTheme.typography.bodySmall, color = soft)
    }
}

/** What the printer itself says of a slot with a spool of the person's, where that is something else. The disc has the color it reports. */
private fun atPrinter(slot: JSONObject, title: String): String? {
    val mine = slot.optJSONObject("mine") ?: return null; val own = s(slot)
    val color = slot.optJSONArray("colors").strings().firstOrNull().orEmpty()
    val said = listOfNotNull(own.takeIf { it != title && !title.endsWith(" $it") }, tr("another color").takeIf { color.isNotEmpty() && !color.equals(mine.optString("color"), true) })
    return if (said.isEmpty()) null else tr("At the printer: %s").replace("%s", said.joinToString(", "))
}

/** What the printer itself calls the filament in a slot. */
private fun s(slot: JSONObject) = slot.optString("name").ifEmpty { slot.optString("material") }.ifEmpty { tr("unknown") }

/** "Take over what is loaded": the filaments of the printer with the settings for them. What the printer does not know is asked for, with a guess. */
@Composable
private fun TakeDialog(app: AppState, slots: List<JSONObject>, close: () -> Unit) {
    val list = app.presets.optJSONArray("filaments").objects()
    // the guess: what the project has at this place already, else what it begins with
    fun guess(i: Int) = (list.getOrNull(i) ?: list.firstOrNull())?.optString("name").orEmpty()
    val picks = remember(slots) { mutableStateListOf<String>().apply { slots.forEachIndexed { i, s -> add(s.optString("preset").takeIf { !s.isNull("preset") } ?: guess(i)) } } }
    val on = remember(slots) { mutableStateListOf<Boolean>().apply { slots.forEach { add(it.optBoolean("filled")) } } }
    var open by remember { mutableStateOf<Int?>(null) }
    var all by remember { mutableStateOf<List<JSONObject>>(emptyList()) }
    var more by remember { mutableStateOf<List<JSONObject>>(emptyList()) }
    val go = on.count { it }
    Sheet(tr("Take over what is loaded"), close, { TextButton(close) { Text(tr("Cancel")) }; Button({ app.units.take(slots.indices.filter { on[it] }.map { JSONObject(slots[it].toString()).put("preset", picks[it]) }) }, enabled = go > 0) { Text(tr("Take over")) } }) {
        Text(tr(if (slots.isEmpty()) "No filament is loaded in the printer." else "These become the filaments of the project, in this order. Look once whether the setting for each is right."), color = soft)
        slots.forEachIndexed { i, s -> val x = placeOf(s); val unsure = s.isNull("preset")
            Row(Modifier.fillMaxWidth().heightIn(min = 56.dp), verticalAlignment = Alignment.CenterVertically) {
                Checkbox(on[i], { on[i] = it }, Modifier.semantics { contentDescription = "Take over ${x.name}" })
                SlotDisc(x.colors, x.share, x.hang, 36.dp); Spacer(Modifier.width(8.dp))
                // the setting is only named when it is called otherwise than the spool
                val short = picks[i].substringBefore(" @"); val fits = !unsure && short.equals(x.title, ignoreCase = true)
                Column(Modifier.weight(1f).padding(end = 8.dp)) { Text(x.label, style = MaterialTheme.typography.labelLarge); Text(x.title, style = MaterialTheme.typography.bodySmall, color = soft, maxLines = 2, overflow = TextOverflow.Ellipsis)
                    if (on[i] && !fits) Text(tr("Setting: %s").replace("%s", short), style = MaterialTheme.typography.bodySmall, maxLines = 2, overflow = TextOverflow.Ellipsis)
                    if (unsure && on[i]) Text(tr(if (s.optString("material").isEmpty()) "The printer does not know this one. Which filament is it?" else "There is no setting for this material yet. Choose the nearest."), style = MaterialTheme.typography.bodySmall, color = org.orcaport.mobile.ui.OrcaColors.warning) }
                if (on[i] && fits) { bench.icons.Ico(bench.icons.Icons.Check, size = 18.dp, color = soft); Text(tr("fits"), Modifier.padding(start = 4.dp, end = 8.dp), style = MaterialTheme.typography.bodyMedium, color = soft) }
                OutlinedButton({ app.presetLists("filament") { a, b -> all = a; more = b; open = i } }, Modifier.heightIn(min = 48.dp).semantics { contentDescription = "Change the setting for ${x.name}, $short" }, enabled = on[i]) { Text(tr("Change")) }
            }
        }
        if (slots.isNotEmpty()) Text(tr("This is how it is now. Before a print it is compared again."), style = MaterialTheme.typography.bodySmall, color = soft)
    }
    open?.let { i -> org.orcaport.mobile.settings.PresetPicker(all, picks[i], { open = null }, emptyList(), more) { picks[i] = it; open = null } }
}

/** For printers that take the order from the file: the filaments of the project and the slots they come from. Decided before slicing. */
@Composable
private fun OrderDialog(app: AppState, close: () -> Unit) {
    val u = app.units; val plan = u.plan ?: return
    val list = app.presets.optJSONArray("filaments").objects().filter { !it.optBoolean("mixed") }
    val labels = plan.optJSONArray("labels").strings(); val tools = plan.optBoolean("tools")
    // place -> filament; a filament that takes the place of another one changes with it
    val order = remember(list.size) { mutableStateListOf<Int>().apply { addAll(list.indices) } }
    val changed = order.toList() != list.indices.toList(); val sliced = app.sliceResults[app.project.optInt("current_plate")] != null
    Sheet(tr(if (tools) "Filaments and tools" else "Filaments and slots"), close, {
        TextButton(close) { Text(tr("Cancel")) }
        Button({ u.reorder(order, sliced) }, enabled = changed) { Text(tr(if (sliced) "Slice again with this order" else "Use this order")) }
    }) {
        Text(tr(plan.optString("why")))
        val places = List(maxOf(labels.size, list.size)) { i -> JoinPlace("$i", labels.getOrNull(i) ?: "–", if (tools) tr("Tool") + " ${i + 1}" else tr("Slot") + " ${labels.getOrNull(i) ?: ""}", emptyList(), 0f, if (i < labels.size) Hang.Unknown else Hang.Empty, if (i < labels.size) "" else tr("no slot"), "") }
            .mapIndexed { i, x -> order.getOrNull(i)?.let { f -> x.copy(colors = listOfNotNull(org.orcaport.mobile.look.colorOf(list[f].optString("color"))), share = 1f, hang = Hang.Loaded, title = list[f].optString("type")) } ?: x }
        JoinPicture(list.mapIndexed { i, f -> wantOf(i, f).copy(title = f.optString("type").ifEmpty { f.optString("label") }) }, places, list.indices.map { "${order.indexOf(it)}" }, { f, to ->
            val at = order.indexOf(f); val there = to.toInt()
            if (there < order.size) { order[at] = order[there]; order[there] = f }
        })
        Text(tr("Drag a filament to its slot, or touch one after the other."), style = MaterialTheme.typography.bodySmall, color = soft)
        Text(tr(if (tools) "Load the spools like this. Everything that is printed from a filament moves along." else "Hang the spools like this. Everything that is printed from a filament moves along."), style = MaterialTheme.typography.bodyMedium)
    }
}

/** For a print on a memory card: which spool belongs into which slot, or what to choose at the printer's screen. */
@Composable
private fun CardSlots(app: AppState, info: JSONObject, close: () -> Unit) {
    val plan = app.units.plan ?: return; val file = plan.optString("order") == "file"
    val filaments = info.optJSONArray("filaments").objects(); val used = filaments.indices.filter { filaments[it].optBoolean("used") }
    val labels = plan.optJSONArray("labels").strings()
    val at = remember(info) { mutableStateListOf<Int>().apply { used.forEach { add(it) } } }
    Sheet(tr("Where the spools belong"), close, { if (file) TextButton({ close(); app.units.ordering = true }) { Text(tr("Another order")) }; Button(close) { Text(tr("OK")) } }) {
        Text(tr(plan.optString("why")))
        val places = labels.mapIndexed { i, l -> val f = at.indexOf(i).takeIf { it >= 0 }?.let { filaments[used[it]] }
            JoinPlace("$i", l, tr(if (plan.optBoolean("tools")) "Tool" else "Slot") + " $l", listOfNotNull(f?.let { org.orcaport.mobile.look.colorOf(it.optString("color")) }), 1f, if (f == null) Hang.Empty else Hang.Loaded, f?.optString("material") ?: "", "") }
        JoinPicture(used.map { wantOf(it, filaments[it]) }, places, at.map { "$it" }, { k, to -> val there = to.toInt(); val other = at.indexOf(there); if (other >= 0) at[other] = at[k]; at[k] = there }, fixed = file)
        if (used.any { it >= labels.size }) Text(tr("The print has more filaments than the printer has slots."), color = MaterialTheme.colorScheme.error)
        Text(tr(if (file) "Hang the spools like this before you start the print at the printer." else "Hang the spools like this, and choose these slots at the printer when you start the print."))
    }
}
