package org.orcaport.mobile.printers

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import kotlinx.coroutines.delay
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.ui.tr

/** One thing on the plate of the running print. [lines]: its outlines from above, y toward the back. */
class PlatePart(val id: String, val name: String, val lines: List<List<Offset>>) {
    /** is this place inside? */
    fun at(p: Offset) = lines.any { l ->
        var inside = false
        for (i in l.indices) { val a = l[i]; val b = l[(i + 1) % l.size]; if ((a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x) inside = !inside }
        inside
    }
}

/** "Skip a part": what is on the plate of one printer, and what the person has chosen. */
class Skipping(val printer: String) {
    /** null until the printer has answered */
    var parts by mutableStateOf<List<PlatePart>?>(null)
    /** what the picture shows: left, front, right, back */
    var area by mutableStateOf<List<Float>?>(null)
    var error by mutableStateOf<JSONObject?>(null)
    val chosen = mutableStateListOf<String>()
    var busy by mutableStateOf(false)
    var said by mutableStateOf("")

    fun take(data: JSONObject) {
        data.optJSONObject("error")?.let { if (parts == null) error = it; return }
        error = null
        fun line(a: JSONArray) = (0 until a.length()).mapNotNull { i -> a.optJSONArray(i)?.let { Offset(it.optDouble(0).toFloat(), it.optDouble(1).toFloat()) } }
        parts = data.optJSONArray("parts").objects().map { p -> val l = p.optJSONArray("outlines") ?: JSONArray(); PlatePart(p.optString("id"), p.optString("name"), (0 until l.length()).mapNotNull { l.optJSONArray(it) }.map(::line).filter { it.size > 2 }) }
        area = data.optJSONArray("area")?.let { a -> List(4) { a.optDouble(it).toFloat() } }?.takeIf { it[2] > it[0] && it[3] > it[1] }
        chosen.retainAll { id -> parts!!.any { it.id == id } }
    }
    fun flip(id: String) { said = ""; if (!chosen.remove(id)) chosen.add(id) }
}

/** The plate from above with everything on it: tap what went wrong, say yes, and the rest goes on. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SkipDialog(p: Printers, s: Skipping) {
    val now = p.status(s.printer).optJSONObject("parts")
    val out = now?.optJSONArray("skipped").strings()
    val current = now?.optString("now").orEmpty()
    val parts = s.parts
    var sure by remember { mutableStateOf(false) }
    // the print has come to its end meanwhile
    val over = p.status(s.printer).optString("state") !in listOf("printing", "paused", "preparing", "pausing", "resuming")
    // some printers only tell when they are asked
    LaunchedEffect(s) { while (true) { delay(5000); if (!s.busy) p.lookAtParts(s) } }
    val left = parts.orEmpty().count { it.id !in out }
    val some = s.chosen.filter { it !in out }
    // looks at everything anew: two quick taps may come before the screen has followed the first
    fun tap(id: String) {
        val gone = p.status(s.printer).optJSONObject("parts")?.optJSONArray("skipped").strings()
        if (id in gone || s.busy) return
        val stays = s.parts.orEmpty().count { it.id !in gone && it.id !in s.chosen }
        if (id !in s.chosen && stays < 2) s.said = "At least one part has to stay. To end the whole print, stop it." else s.flip(id)
    }
    Dialog({ p.skipping = null }, DialogProperties(usePlatformDefaultWidth = false, dismissOnClickOutside = false)) {
        Surface(Modifier.padding(12.dp).widthIn(max = 720.dp).fillMaxWidth(), MaterialTheme.shapes.extraLarge, MaterialTheme.colorScheme.surface) {
            Column(Modifier.padding(20.dp), Arrangement.spacedBy(12.dp)) {
                Text(tr("Skip a part"), style = MaterialTheme.typography.headlineSmall)
                Column(Modifier.weight(1f, false).verticalScroll(rememberScrollState()), Arrangement.spacedBy(12.dp)) {
                    when {
                        s.error != null -> Trouble(s.error!!)
                        over -> Text(tr("This print is over."))
                        parts == null -> Row(verticalAlignment = Alignment.CenterVertically) { CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp); Text(tr("Asking the printer what is on the plate"), Modifier.padding(start = 12.dp)) }
                        parts.size < 2 -> Text(tr("There is only one part on the plate. To end the print, stop it."))
                        else -> {
                            Text(tr("Tap what came loose or went wrong. The printer leaves it as it is and goes on with the rest."), color = MaterialTheme.colorScheme.onSurfaceVariant)
                            s.area?.let { Picture(parts, it, s.chosen, out, current, ::tap); Text(tr("Front of the plate"), Modifier.fillMaxWidth(), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.labelMedium, textAlign = androidx.compose.ui.text.style.TextAlign.Center) }
                            // by name, too: for small ones, for those without an outline, and for screen readers
                            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                for (one in parts) FilterChip(one.id in s.chosen, { tap(one.id) }, { Text(one.name + when (one.id) { in out -> "  ·  " + tr("skipped"); current -> "  ·  " + tr("being printed"); else -> "" }, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                                    Modifier.heightIn(min = 48.dp), enabled = one.id !in out)
                            }
                        }
                    }
                }
                if (s.said.isNotEmpty()) Text(tr(s.said), Modifier.semantics { liveRegion = LiveRegionMode.Polite }, color = MaterialTheme.colorScheme.tertiary)
                if (s.busy) LinearProgressIndicator(Modifier.fillMaxWidth())
                Row(Modifier.align(Alignment.End), Arrangement.spacedBy(8.dp)) {
                    TextButton({ p.skipping = null }, Modifier.heightIn(min = 48.dp)) { Text(tr("Close")) }
                    if (parts != null && parts.size > 1 && s.error == null && !over)
                        Button({ sure = true }, Modifier.heightIn(min = 48.dp), enabled = some.isNotEmpty() && some.size < left && !s.busy) { Text(if (some.size > 1) tr("Skip %s parts").replace("%s", some.size.toString()) else tr("Skip it")) }
                }
            }
        }
    }
    if (sure && some.isNotEmpty()) {
        val names = parts.orEmpty().filter { it.id in some }.joinToString(", ") { it.name }
        Question(tr("Skip %s?").replace("%s", if (some.size > 3) tr("%s parts").replace("%s", some.size.toString()) else names),
            (if (left - some.size == 1) tr("The printer goes on with the one that is left.") else tr("The printer goes on with the other %s.").replace("%s", (left - some.size).toString())) + " " + tr("This can't be undone in this print."),
            tr("Skip"), tr("Cancel"), { sure = false }) { p.skip(s, some) }
    }
}

@Composable
private fun Picture(parts: List<PlatePart>, area: List<Float>, chosen: List<String>, out: List<String>, current: String, tap: (String) -> Unit) {
    val c = MaterialTheme.colorScheme
    val act by rememberUpdatedState(tap)
    val (l, f, r, b) = area
    BoxWithConstraints(Modifier.fillMaxWidth(), Alignment.Center) {
        val shape = (r - l) / (b - f)
        val wide = minOf(maxWidth, 420.dp * shape)
        // the chips below say the same in words
        Canvas(Modifier.width(wide).aspectRatio(shape).background(c.surfaceContainerHighest).clearAndSetSemantics { }.pointerInput(parts, area) {
            detectTapGestures { at ->
                val p = Offset(l + at.x / size.width * (r - l), b - at.y / size.height * (b - f))
                // a finger is wider than a small part: the nearest one within 24 dp counts
                val reach = 24.dp.toPx() / size.width * (r - l)
                val hit = parts.lastOrNull { it.at(p) } ?: parts.filter { it.lines.isNotEmpty() }.minByOrNull { away(it, p) }?.takeIf { away(it, p) < reach }
                if (hit != null) act(hit.id)
            }
        }) {
            val k = size.width / (r - l)
            fun put(p: Offset) = Offset((p.x - l) * k, (b - p.y) * k)
            drawRect(c.outlineVariant, style = Stroke(1.dp.toPx()))
            for (one in parts) {
                val path = Path()
                for (line in one.lines) { line.forEachIndexed { i, p -> put(p).let { if (i == 0) path.moveTo(it.x, it.y) else path.lineTo(it.x, it.y) } }; path.close() }
                val gone = one.id in out; val picked = one.id in chosen && !gone
                drawPath(path, when { gone -> c.surfaceContainer; picked -> c.errorContainer; else -> c.primaryContainer })
                drawPath(path, when { gone -> c.outlineVariant; picked -> c.error; one.id == current -> c.tertiary; else -> c.primary }, style = Stroke((if (picked || one.id == current) 3 else 1.5f).let { it.toFloat().dp.toPx() }))
                if (gone || picked) path.getBounds().let { x ->
                    val m = minOf(x.width, x.height) * 0.3f; val mid = x.center; val col = if (gone) c.outline else c.error
                    drawLine(col, mid - Offset(m, m), mid + Offset(m, m), 3.dp.toPx()); drawLine(col, mid + Offset(-m, m), mid + Offset(m, -m), 3.dp.toPx())
                }
            }
        }
    }
}

/** how far a place is from the nearest corner or edge of a part */
private fun away(part: PlatePart, p: Offset): Float = part.lines.minOf { l -> l.indices.minOf { i ->
    val a = l[i]; val d = l[(i + 1) % l.size] - a; val t = if (d.getDistanceSquared() == 0f) 0f else (((p - a).x * d.x + (p - a).y * d.y) / d.getDistanceSquared()).coerceIn(0f, 1f)
    (p - a - d * t).getDistance()
} }
