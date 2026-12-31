package org.orcaport.mobile.printers

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.ui.tr
import kotlin.math.abs

/** How high the plate of a printer is. The measurement and its picture come ready from Rust (src/printers/src/mesh.rs). */
class Bed(val printer: String) {
    var mesh by mutableStateOf<JSONObject?>(null)
    var area: JSONArray? = null
    /** the picture for this turn */
    var view by mutableStateOf<JSONObject?>(null)
    var turn by mutableStateOf(-30f)
    var error by mutableStateOf<JSONObject?>(null)
}

/** blue is low, gray is zero, red is high: the same as `mesh::color` */
private fun colorAt(level: Float, dark: Boolean): Color {
    val zero = if (dark) Color(0xFF383838) else Color(0xFFEFEFEF)
    val end = if (level < 0) (if (dark) Color(0xFF338CED) else Color(0xFF2370CD)) else if (dark) Color(0xFFEB6263) else Color(0xFFEC4647)
    return lerp(zero, end, abs(level).coerceAtMost(1f))
}
private fun mm(v: Double) = (if (v > 0) "+" else if (v < 0) "−" else "") + "%.2f".format(abs(v))

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun MeshDialog(p: Printers, b: Bed) {
    var numbers by remember { mutableStateOf(false) }
    // turned: the picture is made anew
    LaunchedEffect(b.mesh, b.turn) { p.drawBed(b) }
    Dialog({ p.bed = null }, DialogProperties(usePlatformDefaultWidth = false)) {
        Surface(Modifier.padding(12.dp).widthIn(max = 760.dp).fillMaxWidth(), MaterialTheme.shapes.extraLarge, MaterialTheme.colorScheme.surface) {
            Column(Modifier.padding(20.dp), Arrangement.spacedBy(12.dp)) {
                Text(tr("Bed level"), style = MaterialTheme.typography.headlineSmall)
                Column(Modifier.weight(1f, false).verticalScroll(rememberScrollState()), Arrangement.spacedBy(12.dp)) {
                    val m = b.mesh; val v = b.view
                    b.error?.let { Trouble(it) }
                    if (m == null) { if (b.error == null) Row(verticalAlignment = Alignment.CenterVertically) { CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp); Text(tr("Asking the printer"), Modifier.padding(start = 12.dp)) } }
                    else {
                        Text(tr(m.optString("words")))
                        if (!m.optBoolean("loaded")) Text(tr("This measurement is saved, but the printer does not use it right now."), color = MaterialTheme.colorScheme.tertiary)
                        val low = m.getJSONObject("low"); val high = m.getJSONObject("high")
                        if (v != null) Surface3(v, low.optDouble("z"), high.optDouble("z"))
                        Row(verticalAlignment = Alignment.CenterVertically) { Text(tr("Turn"), Modifier.padding(end = 12.dp)); Slider(b.turn, { b.turn = it }, Modifier.weight(1f).semantics { contentDescription = tr("Turn") }, valueRange = -180f..180f) }
                        Text(tr("Lowest: %1 mm, %2. Highest: %3 mm, %4.").replace("%1", mm(low.optDouble("z"))).replace("%2", tr(low.optString("place"))).replace("%3", mm(high.optDouble("z"))).replace("%4", tr(high.optString("place"))))
                        Text(tr("Heights are drawn much larger than they are."), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
                        val saved = m.optJSONArray("saved").strings()
                        if (saved.size > 1) FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) { for (n in saved) FilterChip(n == m.optString("name"), { p.lookAtBed(b, n) }, { Text(n) }, Modifier.heightIn(min = 48.dp)) }
                        TextButton({ numbers = !numbers }, Modifier.heightIn(min = 48.dp)) { Text(tr("All numbers") + if (numbers) " ▴" else " ▾") }
                        if (numbers) Column(Modifier.horizontalScroll(rememberScrollState())) {
                            // from the back to the front, as the plate lies before us
                            val rows = m.getJSONArray("rows")
                            for (j in rows.length() - 1 downTo 0) Row { val r = rows.getJSONArray(j); for (i in 0 until r.length()) Text(mm(r.optDouble(i)), Modifier.width(58.dp).padding(vertical = 2.dp), style = MaterialTheme.typography.bodySmall) }
                            Text(tr("Front of the plate"), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.labelMedium)
                        }
                    }
                }
                Row(Modifier.align(Alignment.End), Arrangement.spacedBy(8.dp)) {
                    TextButton({ p.lookAtBed(b, b.mesh?.optString("name")) }, Modifier.heightIn(min = 48.dp)) { Text(tr("Read again")) }
                    TextButton({ p.bed = null }, Modifier.heightIn(min = 48.dp)) { Text(tr("Close")) }
                }
            }
        }
    }
}

@Composable
private fun Surface3(v: JSONObject, low: Double, high: Double) {
    val c = MaterialTheme.colorScheme; val dark = c.surface.luminance() < 0.5f
    val measure = rememberTextMeasurer(); val ink = TextStyle(c.onSurface, 13.sp)
    val size = v.getJSONArray("size"); val w = size.optDouble(0).toFloat(); val h = size.optDouble(1).toFloat()
    val said = tr("The plate as a surface: lowest %1 mm, highest %2 mm").replace("%1", mm(low)).replace("%2", mm(high))
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Canvas(Modifier.fillMaxWidth().heightIn(max = 420.dp).aspectRatio(((w + 40) / (h + 60)).coerceIn(0.8f, 3f)).semantics { contentDescription = said }) {
            val room = 22.dp.toPx(); val k = minOf((this.size.width - 2 * room) / w, (this.size.height - 2 * room) / h)
            val left = (this.size.width - w * k) / 2; val top = (this.size.height - h * k) / 2
            fun at(q: JSONArray) = Offset(left + q.optDouble(0).toFloat() * k, top + q.optDouble(1).toFloat() * k)
            fun path(a: JSONArray) = Path().apply { for (i in 0 until a.length()) at(a.getJSONArray(i)).let { if (i == 0) moveTo(it.x, it.y) else lineTo(it.x, it.y) }; close() }
            path(v.getJSONArray("plate")).let { drawPath(it, c.surfaceContainerHigh); drawPath(it, c.outlineVariant, style = Stroke(1.dp.toPx())) }
            val faces = v.getJSONArray("faces")
            for (i in 0 until faces.length()) { val f = faces.getJSONArray(i); val q = path(f.getJSONArray(0)); val color = colorAt(f.optDouble(1).toFloat(), dark); drawPath(q, color); drawPath(q, lerp(color, c.onSurface, 0.12f), style = Stroke(0.6.dp.toPx())) }
            for ((key, z) in listOf("low" to low, "high" to high)) {
                val m = v.getJSONArray(key); val a = at(m.getJSONArray(0)); val foot = at(m.getJSONArray(1))
                drawLine(c.outline, a, foot, 1.dp.toPx())
                drawCircle(c.surface, 6.dp.toPx(), a); drawCircle(c.onSurface, 4.dp.toPx(), a)
                val text = measure.measure(mm(z), ink); val x = (a.x + 8.dp.toPx()).coerceIn(0f, maxOf(0f, this.size.width - text.size.width)); val y = (a.y - text.size.height - 4.dp.toPx()).coerceAtLeast(0f)
                drawRect(c.surface.copy(alpha = 0.8f), Offset(x - 2, y), androidx.compose.ui.geometry.Size(text.size.width + 4f, text.size.height.toFloat())); drawText(text, topLeft = Offset(x, y))
            }
        }
        val scale = v.optDouble("scale")
        Box(Modifier.fillMaxWidth().height(10.dp).background(Brush.horizontalGradient(listOf(colorAt(-1f, dark), colorAt(0f, dark), colorAt(1f, dark)))))
        Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween) { for (n in listOf(-scale, 0.0, scale)) Text(mm(n) + " mm", style = MaterialTheme.typography.labelMedium, color = c.onSurfaceVariant) }
    }
}
