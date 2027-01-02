package org.orcaport.mobile.printers

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.semantics.traversalIndex
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import bench.icons.Ico
import bench.icons.Icons
import bench.parts.Draw
import bench.parts.Drawing
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.json.JSONObject
import org.orcaport.mobile.engine.jobj
import org.orcaport.mobile.ui.tr

/**
 * What a person does to the chosen printer by hand. Which groups there are and what each of them says comes from the library (`printers.desk`), and the rules about
 * what may happen, too (hands.rs): this asks, sends, and says what the printer answered.
 */
class Hands(private val p: Printers) {
    /** how much the person wants to see: easy, intermediate, pro */
    var mode: () -> String = { "intermediate" }
    /** `printers.desk` of the printer that is shown */
    var page by mutableStateOf(JSONObject()); private set
    /** millimeters of one touch */
    var step by mutableStateOf(10.0)
    /** what the person has opened or closed; the rest is open when it fits the moment */
    val folds = mutableStateMapOf<String, Boolean>()
    /** the order that has no answer yet */
    var waits by mutableStateOf<String?>(null); private set
    var slow by mutableStateOf(false); private set
    var wrong by mutableStateOf<JSONObject?>(null); private set
    /** the part the last order came from: what is said about it stands there */
    var place by mutableStateOf(""); private set
    /** the order that waits for a word of the person, and what is asked */
    var asked by mutableStateOf<Triple<JSONObject, String, String>?>(null); private set
    /** "Emergency stop" was touched once */
    var sure by mutableStateOf(false)
    private var first = 0L
    /** "Emergency stop": the second touch does it. One that follows at once is a double tap, and nobody has read anything yet. */
    fun stop() { val now = System.nanoTime() / 1_000_000; if (!sure) { sure = true; first = now } else if (now - first > 400) wish("emergency") }
    /** what became of it: sent, stopped, silent; stays until somebody has read it */
    var halt by mutableStateOf<String?>(null)
    /** something that is done later */
    var later by mutableStateOf<String?>(null); private set
    private var last = JSONObject()
    private var clear = false; private var warm = false; private var shown = ""
    /** When something was moved from here last, by two clocks: one of them stands still while the device sleeps, the other one can be set. */
    private var moved = 0L to 0L
    private fun clocks() = System.nanoTime() / 1_000_000 to System.currentTimeMillis()
    /** "The plate is empty" holds for five minutes after the last move: a print of somebody else may have come and gone while nobody looked. */
    private fun fresh(): Boolean { val now = clocks(); return listOf(now.first - moved.first, now.second - moved.second).all { it in 0 until 5 * 60_000L } }

    suspend fun look(id: String) {
        if (id != shown) { shown = id; page = JSONObject(); folds.clear(); clear = false; warm = false; asked = null; wrong = null; waits = null; sure = false; halt = null; later = null }
        // what is printed stays on the plate: "it is empty" has to be said again
        if (p.busy(p.status(id))) clear = false
        page = p.hand("printers.desk", jobj("id" to id, "mode" to mode())).takeIf { it.has("groups") } ?: JSONObject()
        // also from its card, or by another program
        if (page.optBoolean("in_use")) clear = false
    }
    /** An order; before the first move and before heating without a print it is asked once. */
    fun wish(action: String, vararg more: Pair<String, Any?>) {
        val o = jobj("id" to p.current, "action" to action, *more); val heats = action in listOf("nozzle", "bed", "chamber") && o.optDouble("degrees") > 0 && !p.busy(p.status(p.current))
        when {
            action in listOf("move", "home") && !(clear && fresh()) -> asked = Triple(o, "Is the plate empty and nothing in the way?", "Yes, move it")
            heats && !warm -> asked = Triple(o, page.optString("ask_heat"), "Yes, heat")
            action == "dry" && o.optBoolean("on") -> asked = Triple(o, page.optJSONArray("dry").objects().find { it.optString("unit") == o.optString("unit") }?.optString("ask").orEmpty(), "Yes, dry it")
            // these three every time: filament comes out of a hot nozzle
            action in listOf("load", "unload", "reread") -> asked = Triple(o, page.optJSONObject("ask_feed")?.optString(action).orEmpty().let { q -> p.status(p.current).optJSONArray("slots").objects().find { it.optString("id") == o.optString("slot") }?.let { q.replace("this filament", slotName(it)).replace("this spool", slotName(it)) } ?: q }, when (action) { "load" -> "Yes, load it"; "unload" -> "Yes, unload it"; else -> "Yes, read it" })
            else -> send(o)
        }
    }
    fun agreed(o: JSONObject) { if (o.optBoolean("nothing_prints")) { asked = null; return send(o) }; when (o.optString("action")) { "move", "home" -> clear = true; "nozzle", "bed", "chamber" -> warm = true }; asked = null; send(o) }
    fun no() { asked = null }
    /** the page is closed: the next time it is asked again */
    fun leave() { clear = false; warm = false; asked = null; sure = false; wrong = null }

    /** after how many minutes without a touch the heat goes off; 0: never */
    var minutes by mutableStateOf(30); private set
    suspend fun heatOff(new: Int?) { minutes = p.hand("printers.heat_off", if (new == null) JSONObject() else jobj("minutes" to new)).optDouble("minutes", minutes.toDouble()).toInt(); if (new != null && p.saved.any { it.optInt("heat_off", -1) != minutes }) p.rememberAll("heat_off", minutes) }
    private var touched = 0L
    /** Somebody is there: the time until the heat goes off begins again. */
    fun touch() {
        val now = System.nanoTime() / 1_000_000; if (p.status(p.current).isNull("warm") || now - touched < 20_000) return
        touched = now; p.scope.launch { p.hand("printers.touch", jobj("id" to p.current)) }
    }

    fun fault(e: JSONObject) { wrong = e; place = "line" }
    private var number = 0; private var job = -1L
    private fun send(o: JSONObject) {
        val action = o.optString("action"); val mine = ++number
        waits = action; job = -1; slow = false; wrong = null; later = null; sure = false; place = PLACES[action].orEmpty(); last = o
        if (action == "emergency") halt = "sent"
        if (action in listOf("move", "home")) moved = clocks()
        p.scope.launch {
            val r = if (action == "cool") p.hand("printers.cool", jobj("id" to o.optString("id"), "nothing_prints" to o.optBoolean("nothing_prints"))) else p.hand("printers.act", o)
            val no = r.optJSONObject("failed")
            // a newer order is waiting by now: the word about this one comes as a notice
            if (mine != number) { if (no != null) p.notice = no; return@launch }
            if (no != null) { wrong = no; waits = null; if (action == "emergency") halt = "silent"; return@launch }
            if (waits == action) job = r.optLong("job", -1)
            delay(8000); if (mine == number && waits == action) slow = true
        }
    }
    /** `printer_reply` and `printer_heat`; true if it was the order from here that waits. It may be here before the number of the order is. */
    fun take(data: JSONObject): Boolean {
        // the clock's own word, or about a printer that was removed
        if (data.optBoolean("due") || data.optBoolean("removed")) return false
        val action = data.optString("action").ifEmpty { "cool" }
        if (waits != action || data.optString("id") != shown || job >= 0 && data.optLong("job", -1) != job) return false
        waits = null; slow = false
        val e = data.optJSONObject("error")
        when {
            // the printer can't tell by itself whether something prints there: the person looks, and then the same goes out again
            e?.optJSONObject("extra")?.optString("ask") == "nothing_prints" && last.optString("action") == action -> asked = Triple(JSONObject(last.toString()).put("nothing_prints", true), e.optString("text"), "Nothing prints")
            data.optBoolean("later") -> later = data.optString("text")
            // said in its own place
            action != "emergency" -> wrong = e
        }
        return true
    }
    /** `printer_stop`; a stop that somebody has typed as a line comes here, too. */
    fun halted(id: String, state: String) { if (id == shown) halt = state }
}

/** 1A, Panchroma PLA Matte */
private fun slotName(s: JSONObject) = listOf(s.optString("label"), s.optString("name").ifEmpty { s.optString("material") }).filter { it.isNotEmpty() }.joinToString(", ")

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun HandsPanel(p: Printers, id: String) {
    val h = p.hands; val s = p.status(id)
    LaunchedEffect(id, s, h.mode()) { h.look(id) }
    DisposableEffect(h) { onDispose { h.leave() } }
    val online = p.link(id).optString("state") == "online"
    // a question from before the connection broke must not come up again afterwards
    LaunchedEffect(online) { if (!online) h.no() }
    val groups = h.page.optJSONArray("groups").objects(); val cool = h.page.optBoolean("cool"); val missing = h.page.optString("missing").takeUnless { h.page.isNull("missing") }
    val emergency = p.can(id, "emergency") && h.mode() != "easy"
    val halt = h.halt; val noStop = h.page.optString("no_stop").takeUnless { h.page.isNull("no_stop") }
    // with an emergency stop the printer may be gone, but not the word about it
    if (halt == null && (!online || groups.isEmpty() && !cool && missing.isNullOrEmpty())) return
    // how much of it has been scrolled away at the top, and how high it is
    var hidden by remember { mutableStateOf(0f) }; var high by remember { mutableStateOf(0) }
    // somebody is there who presses or scrolls; a mouse that lies on the window is nobody
    Box(Modifier.semantics { isTraversalGroup = true }.pointerInput(id) { awaitPointerEventScope { while (true) { val e = awaitPointerEvent(PointerEventPass.Initial); if (e.type == PointerEventType.Press || e.type == PointerEventType.Scroll) h.touch() } } }.onGloballyPositioned { c -> hidden = c.boundsInRoot().top - c.positionInRoot().y; high = c.size.height }) { Panel(null) {
        // in an emergency nobody scrolls: the title stays in sight with the button as long as there is something of this to see
        val back = MaterialTheme.colorScheme.surfaceContainer; var own by remember { mutableStateOf(0) }
        // what has scrolled away under it can neither be seen nor pressed through it, its margins included; and it is read out first
        Column(Modifier.zIndex(1f).offset { IntOffset(0, hidden.toInt().coerceIn(0, maxOf(0, high - own - 32.dp.roundToPx()))) }.onSizeChanged { own = it.height }
            .layout { inner, room -> val edge = 16.dp.roundToPx(); val below = 6.dp.roundToPx(); val wide = room.maxWidth + 2 * edge
                val all = inner.measure(room.copy(minWidth = wide, maxWidth = wide)); layout(room.maxWidth, all.height - edge - below) { all.place(-edge, -edge) } }
            // behind the offset: before it, Android would look for the line where it has scrolled away to, and leave it out for screen readers
            .semantics { isTraversalGroup = true; traversalIndex = -1f }.background(back).pointerInput(Unit) {}.padding(16.dp, 16.dp, 16.dp, 6.dp), Arrangement.spacedBy(8.dp)) {
            Title(h, emergency && online, noStop)
            halt?.let { Halted(h, it) }
        }
        if (!online) return@Panel
        val shut = groups.none { it.optString("id") == h.place && (h.folds[h.place] ?: it.optBoolean("open")) }
        if (shut) Said(h)
        if (cool) OutlinedButton({ h.wish("cool") }, Modifier.heightIn(min = 48.dp)) { Text(tr("Everything off")) }
        for (g in groups) {
            val name = g.optString("id"); val open = h.folds[name] ?: g.optBoolean("open"); val off = g.optString("off").takeUnless { g.isNull("off") }
            HorizontalDivider()
            Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).clickable(role = Role.Button, onClickLabel = tr(if (open) "Close" else "Open")) { h.folds[name] = !open }.semantics(mergeDescendants = true) { stateDescription = tr(if (open) "open" else "closed") }, verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) { Text(tr(g.optString("title")), style = MaterialTheme.typography.titleSmall); Text(g.optString("line"), style = MaterialTheme.typography.bodyMedium, color = soft) }
                Ico(if (open) Icons.Down else Icons.Right, size = 20.dp, color = soft)
            }
            if (!open) continue
            off?.let { Text(tr(it), style = MaterialTheme.typography.bodyMedium, color = soft) }
            g.optString("note").takeUnless { g.isNull("note") }?.let { Text(it, style = MaterialTheme.typography.bodyMedium, color = soft) }
            when (name) { "move" -> Moving(h, s, off == null); "feed" -> Feeding(p, id, h, s, off == null); "heat" -> Heating(p, id, h, s, off == null); "fans" -> Fans(h, s); "tune" -> Tuning(p, id, h, s, off == null); "line" -> Typed(p, id, h) }
            // below the buttons one is using: on a phone the top of the panel is far away
            if (h.place == name) Said(h)
        }
        missing?.let { HorizontalDivider(); Text(it, style = MaterialTheme.typography.bodyMedium, color = soft) }
    } }
    // the question closes before it goes on
    h.asked?.let { (order, question, yes) ->
        val first = question.substringBefore("? ", ""); val title = if (first.isEmpty()) question else "$first?"
        Question(tr(title), question.removePrefix(title).trim(), tr(yes), tr("Not yet"), h::no) { h.agreed(order) }
    }
}

private val PLACES = mapOf("move" to "move", "home" to "move", "nozzle" to "heat", "bed" to "heat", "chamber" to "heat", "fan" to "fans", "speed" to "tune", "flow" to "tune", "offset" to "tune", "line" to "line",
    "load" to "feed", "unload" to "feed", "reread" to "feed", "dry" to "feed")

/** "Control", and beside it what one needs in an emergency: the button, or the word that there is none. */
@Composable
private fun Title(h: Hands, stops: Boolean, noStop: String?) {
    val red = MaterialTheme.colorScheme.error; val sure = stops && h.sure
    LaunchedEffect(h.sure) { if (h.sure) { delay(6000); h.sure = false } }
    // The second touch is where the first one was: the button keeps its right edge and its height, and everything that is said comes below it
    Row(Modifier.fillMaxWidth().heightIn(min = 48.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
        if (stops) {
            Text(if (sure) "" else tr("Control"), Modifier.weight(1f), style = MaterialTheme.typography.titleMedium, maxLines = 1)
            if (sure) TextButton({ h.sure = false }, Modifier.heightIn(min = 44.dp)) { Text(tr("No")) }
            androidx.compose.material3.OutlinedButton({ h.stop() }, Modifier.heightIn(min = 44.dp), shape = org.orcaport.mobile.ui.keyShape(), border = BorderStroke(1.dp, red), contentPadding = PaddingValues(horizontal = 12.dp),
                colors = ButtonDefaults.outlinedButtonColors(contentColor = red)) { Text(tr(if (sure) "Stop everything now" else "Emergency stop"), maxLines = 1) }
        } else {
            Text(tr("Control"), style = MaterialTheme.typography.titleMedium, maxLines = 1)
            noStop?.let { Text(tr(it.substringAfter(". ")), Modifier.weight(1f), style = MaterialTheme.typography.bodySmall, color = soft, textAlign = TextAlign.End) }
        }
    }
    if (sure) Text(tr("This stops everything at once. The printer has to be restarted afterwards."), style = MaterialTheme.typography.bodyMedium)
}

/** An emergency stop: on its way, done, or without an answer. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Halted(h: Hands, state: String) = Column(Modifier.semantics { liveRegion = LiveRegionMode.Assertive }, Arrangement.spacedBy(4.dp)) {
    val (what, then) = when (state) {
        "stopped" -> "The printer has stopped." to "It has to be restarted before you go on."
        "silent" -> "No answer." to "Switch it off at the printer."
        else -> "The emergency stop is sent." to "Waiting for the printer's answer. If it goes on, switch it off at the printer."
    }
    Text(tr(what), style = MaterialTheme.typography.titleMedium, color = if (state == "stopped") MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.error); Text(tr(then))
    if (state != "sent") FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        if (state == "silent") OutlinedButton({ h.wish("emergency") }, Modifier.heightIn(min = 48.dp)) { Text(tr("Send it again")) }
        TextButton({ h.halt = null }, Modifier.heightIn(min = 48.dp)) { Text(tr("OK")) }
    }
}

/** What the printer says about the last order. */
@Composable
private fun Said(h: Hands) {
    h.later?.let { Text(tr(it)) }
    h.wrong?.let { Trouble(it) }
    // always in its place, so that nothing jumps when an order goes out
    Text(tr(if (h.slow) "The printer has not confirmed this yet." else if (h.waits != null) "Waiting for the printer" else " "), style = MaterialTheme.typography.bodySmall, color = soft)
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Moving(h: Hands, s: JSONObject, can: Boolean) {
    val step = if (h.step < 1) "${h.step}" else "${h.step.toInt()}"
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) { for (v in listOf(0.1, 1.0, 10.0)) FilterChip(h.step == v, { h.step = v }, { Text("${if (v < 1) "$v" else "${v.toInt()}"} mm") }, Modifier.heightIn(min = 48.dp)) }
    val axes = s.optJSONObject("axes"); val at = axes?.optJSONArray("at"); val range = axes?.optJSONArray("range"); val homed = axes?.optJSONArray("homed")
    // where it is as a share of the plate; what nobody knows is not drawn
    fun share(i: Int): Float { val r = range?.optJSONArray(i) ?: return Float.NaN; val (low, high) = r.optDouble(0) to r.optDouble(1); val v = at?.optDouble(i) ?: Double.NaN; return if (high > low) ((v - low) / (high - low)).toFloat() else Float.NaN }
    val found = (if (homed?.optBoolean(0) == true) 1 else 0) + (if (homed?.optBoolean(1) == true) 2 else 0)
    @Composable fun way(name: String, says: String, axis: String, sign: Int, modifier: Modifier = Modifier) =
        OutlinedButton({ h.wish("move", "axis" to axis, "mm" to sign * h.step) }, modifier.heightIn(min = 48.dp).semantics { contentDescription = "$step mm ${tr(says)}" }, enabled = can) { Text(tr(name), maxLines = 1) }
    FlowRow(horizontalArrangement = Arrangement.spacedBy(24.dp), verticalArrangement = Arrangement.spacedBy(12.dp), itemVerticalAlignment = Alignment.CenterVertically) {
        Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(6.dp)) {
            way("Back", "to the back", "Y", 1)
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                way("Left", "to the left", "X", -1); Drawing(Draw.Head, share(0), Modifier.size(128.dp, 80.dp), choice = found, second = share(1), frame = false); way("Right", "to the right", "X", 1)
            }
            way("Front", "to the front", "Y", -1)
        }
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text(tr("Nozzle and plate"), style = MaterialTheme.typography.bodySmall, color = soft)
            way("Apart", "further apart, nozzle and plate", "Z", 1, Modifier.width(112.dp)); way("Closer", "closer together, nozzle and plate", "Z", -1, Modifier.width(112.dp))
        }
    }
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        OutlinedButton({ h.wish("home", "axes" to "XY") }, Modifier.heightIn(min = 48.dp), enabled = can) { Text(tr("Home X and Y")) }
        OutlinedButton({ h.wish("home", "axes" to "Z") }, Modifier.heightIn(min = 48.dp), enabled = can) { Text(tr("Home Z")) }
    }
    if (s.optJSONObject("axes")?.optBoolean("home_heats") == true) Text(tr("Home Z may heat the nozzle."), style = MaterialTheme.typography.bodySmall, color = soft)
}

@Composable
private fun Heating(p: Printers, id: String, h: Hands, s: JSONObject, can: Boolean) {
    val nozzles = s.optJSONArray("nozzles").objects()
    nozzles.forEachIndexed { i, n -> if (p.can(id, "nozzle")) Heater(if (nozzles.size > 1) "${tr("Nozzle")} ${i + 1}" else tr("Nozzle"), n, can) { h.wish("nozzle", "index" to i, "degrees" to it) } }
    for ((key, name) in listOf("bed" to "Bed", "chamber" to "Chamber")) s.optJSONObject(key)?.takeIf { p.can(id, key) }?.let { Heater(tr(name), it, can) { t -> h.wish(key, "degrees" to t) } }
    if (can) Text(tr("Empty or 0 is off."), style = MaterialTheme.typography.bodySmall, color = soft)
    if (h.mode() == "pro") Row(verticalAlignment = Alignment.CenterVertically) {
        Text(tr("Without a print, off after this long without a touch. 0 is never."), Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
        Figure(tr("Minutes until the heat goes off"), "${h.minutes}", "min", true, empty = null) { m -> p.scope.launch { h.heatOff(m.toInt()) } }
    }
}

/** A number and the button that sends it; what is no number is not sent. */
@Composable
private fun Figure(says: String, now: String, unit: String, can: Boolean, empty: Double? = 0.0, set: (Double) -> Unit) {
    // for a heater empty is off; for the minutes of the guard it is nothing, because 0 switches that off
    var text by remember(now) { mutableStateOf(now) }; val v = if (text.isBlank()) empty else text.replace(',', '.').toDoubleOrNull()
    OutlinedTextField(text, { t -> text = t.filter { it.isDigit() || it == '.' || it == ',' }.take(5) }, Modifier.width(112.dp).semantics { contentDescription = says }, suffix = { Text(unit) }, singleLine = true, enabled = can, isError = v == null,
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number, imeAction = ImeAction.Done), keyboardActions = KeyboardActions(onDone = { v?.let(set) }))
    TextButton({ v?.let(set) }, Modifier.heightIn(min = 48.dp).padding(start = 8.dp).semantics { contentDescription = "$says: ${tr("Set")}" }, enabled = can && v != null) { Text(tr("Set")) }
}

@Composable
private fun Heater(name: String, heat: JSONObject, can: Boolean, set: (Double) -> Unit) {
    val target = heat.optDouble("target", 0.0)
    Row(verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) { Text(name); Text(if (!heat.isNull("now")) tr("%s °C now").replace("%s", "${Math.round(heat.optDouble("now"))}") else tr("not known"), style = MaterialTheme.typography.bodySmall, color = soft) }
        Figure(name, if (target > 0) "${Math.round(target)}" else "", "°C", can, set = set)
    }
}

/** The slots, each with what can be done with it. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Feeding(p: Printers, id: String, h: Hands, s: JSONObject, can: Boolean) {
    val all = s.optJSONArray("slots").objects(); val oneIsIn = all.any { it.optBoolean("active") }
    for (slot in all) {
        if (slot.optBoolean("external") || slot.opt("filled") == false) continue
        val label = slot.optString("label"); val active = slot.optBoolean("active"); val key = slot.optString("id")
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) { Text(label); Text(slot.optString("name").ifEmpty { slot.optString("material") }.ifEmpty { tr("not known") } + if (active) ", ${tr("loaded")}" else "", style = MaterialTheme.typography.bodySmall, color = soft) }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (active) OutlinedButton({ h.wish("unload") }, Modifier.heightIn(min = 48.dp).semantics { contentDescription = "${tr("Unload")} $label" }, enabled = can) { Text(tr("Unload")) }
                else {
                    if (p.can(id, "reread") && !oneIsIn) TextButton({ h.wish("reread", "slot" to key) }, Modifier.heightIn(min = 48.dp).semantics { contentDescription = "${tr("Read the tag")}, $label" }, enabled = can) { Text(tr("Read the tag")) }
                    OutlinedButton({ h.wish("load", "slot" to key) }, Modifier.heightIn(min = 48.dp).semantics { contentDescription = "${tr("Load")} $label" }, enabled = can) { Text(tr("Load")) }
                }
            }
        }
    }
    for (d in h.page.optJSONArray("dry").objects()) Row(verticalAlignment = Alignment.CenterVertically) {
        val unit = d.optString("unit"); val on = d.optBoolean("on")
        Column(Modifier.weight(1f)) { Text(unit); Text(d.optString("line"), style = MaterialTheme.typography.bodySmall, color = soft) }
        OutlinedButton({ h.wish("dry", "unit" to unit, "on" to !on) }, Modifier.heightIn(min = 48.dp).semantics { contentDescription = "${tr(if (on) "Stop drying" else "Dry")}, $unit" }, enabled = on || d.isNull("off")) { Text(tr(if (on) "Stop drying" else "Dry")) }
    }
}

/** A value that is only sent when the finger is lifted. */
@Composable
private fun Pull(h: Hands, name: String, said: (Float) -> String, now: Float, range: ClosedFloatingPointRange<Float>, steps: Int, can: Boolean = true, set: (Int) -> Unit) {
    // what the printer has refused goes back to what is true
    var v by remember(now, h.wrong) { mutableStateOf(now) }
    Column {
        Row { Text(name, Modifier.weight(1f)); Text(said(v), color = soft) }
        Slider(v, { v = it }, Modifier.semantics { contentDescription = name; stateDescription = said(v) }, enabled = can, valueRange = range, steps = steps, onValueChangeFinished = { set(Math.round(v)) })
    }
}

@Composable
private fun Fans(h: Hands, s: JSONObject) {
    for (f in s.optJSONArray("fans").objects()) {
        val known = !f.isNull("percent")
        // the three that most printers have are drawn: at the nozzle, at the side, out of the housing
        val place = listOf("part", "side", "case").indexOf(f.optString("name"))
        Row(horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
            if (place >= 0) Drawing(Draw.Fans, f.optInt("percent", 0).toFloat(), Modifier.size(110.dp, 68.dp), choice = place, frame = false)
            Box(Modifier.weight(1f)) { Pull(h, tr(f.optString("name").replaceFirstChar { it.uppercase() }), { if (!known && it == 0f) tr("not known") else if (it < 0.5f) tr("off") else "${Math.round(it)} %" }, f.optInt("percent", 0).toFloat(), 0f..100f, 9) { h.wish("fan", "fan" to f.optString("id"), "percent" to it) } }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Tuning(p: Printers, id: String, h: Hands, s: JSONObject, can: Boolean) {
    val tune = s.optJSONObject("tune") ?: JSONObject(); val percent = { v: Float -> "${Math.round(v)} %" }
    val speed = s.optInt("speed", 100); val flow = tune.optInt("flow", 100)
    if (p.can(id, "speed")) Pull(h, tr("Speed"), percent, speed.toFloat(), 50f..150f, 19, can) { h.wish("speed", "percent" to it) }
    if (p.can(id, "flow")) Pull(h, tr("Flow"), percent, flow.toFloat(), 80f..120f, 39, can) { h.wish("flow", "percent" to it) }
    if (p.can(id, "offset")) Row(verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) { Text(tr("Height of the nozzle")); Text("%.2f mm".format(tune.optDouble("offset", 0.0)).replace('-', '\u2212'), style = MaterialTheme.typography.bodySmall, color = soft) }
        OutlinedButton({ h.wish("offset", "mm" to -0.02) }, Modifier.heightIn(min = 48.dp).semantics { contentDescription = tr("0.02 mm closer to the plate") }, enabled = can) { Text(tr("Closer")) }
        OutlinedButton({ h.wish("offset", "mm" to 0.02) }, Modifier.heightIn(min = 48.dp).padding(start = 8.dp).semantics { contentDescription = tr("0.02 mm further from the plate") }, enabled = can) { Text(tr("Further")) }
    }
    if (speed != 100 || flow != 100) TextButton({ if (speed != 100) h.wish("speed", "percent" to 100); if (flow != 100) h.wish("flow", "percent" to 100) }, Modifier.heightIn(min = 48.dp), enabled = can) { Text(tr("Speed and flow as sliced")) }
}

/** A line of one's own. What it would do is said first, by the library. */
@Composable
private fun Typed(p: Printers, id: String, h: Hands) {
    var text by remember { mutableStateOf("") }; var says by remember { mutableStateOf<String?>(null) }
    val send = { yes: Boolean -> p.scope.launch { 
        val no = p.hand("printers.act", jobj("id" to id, "action" to "line", "text" to text, "yes" to yes)).optJSONObject("failed")
        if (no == null) { says = null; text = "" } else if (no.optJSONObject("extra")?.optBoolean("ask") == true) says = no.optString("text") else h.fault(no)
    }; Unit }
    Row(verticalAlignment = Alignment.CenterVertically) {
        OutlinedTextField(text, { text = it; says = null }, Modifier.weight(1f).semantics { contentDescription = tr("An order for the printer") }, singleLine = true, placeholder = { Text("M114") }, keyboardOptions = KeyboardOptions(imeAction = ImeAction.Send), keyboardActions = KeyboardActions(onSend = { send(false) }))
        TextButton({ send(false) }, Modifier.heightIn(min = 48.dp).padding(start = 8.dp), enabled = text.isNotBlank()) { Text(tr("Send")) }
    }
    says?.let { Question(text, tr(it), tr("Send it"), tr("Cancel"), { says = null }) { send(true) } }
}
