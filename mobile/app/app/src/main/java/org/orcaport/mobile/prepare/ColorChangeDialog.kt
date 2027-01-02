package org.orcaport.mobile.prepare

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import bench.platform.Lookkit
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.AppState
import org.orcaport.mobile.engine.jobj
import org.orcaport.mobile.ui.desk
import org.orcaport.mobile.ui.deskText
import org.orcaport.mobile.ui.tr

/** What the color changes of the current plate cost, with each of the two choices (lookkit, purge.rs). */
fun AppState.loadPurge() = call("colors.purge") { r ->
    if (r is JSONObject) purge = Lookkit.ask("purge", r.toString())?.let { JSONObject(it) }?.put("semm", r.optBoolean("semm"))?.put("changes", r.optInt("changes"))
    if (r is JSONObject && r.optBoolean("semm")) call("colors.inside") { i -> if (i is JSONObject) { i.put("firmware", units.firmware); purge = purge?.let { JSONObject(it.toString()) }?.put("inside", Lookkit.ask("old_color", i.toString())?.let { JSONObject(it) }) } }
}

/** Settings as `old_color` names them: the one factor for all changes belongs to the project, who decides about the purge to the printer, the others to the print settings. */
private fun AppState.putOldColor(set: JSONObject) {
    for (k in set.keys()) if (k == "flush_multiplier") call("colors.purge_set", jobj("multiplier" to set.optString(k).toDouble())) {} else call("config.set", jobj("type" to (if (k == "purge_by_file") "printer" else "print"), "key" to k, "value" to set.optString(k))) {}
    loadPurge(); call("project.state") { s -> if (s is JSONObject) project = s }
}

/** Where the old color goes, with what every way costs as far as it is known (lookkit, old_color.rs). Null: there is no choice here. */
fun AppState.oldColor(): JSONObject? {
    val inside = purge?.optJSONObject("inside") ?: return null; val plate = project.optInt("current_plate")
    val facts = sliceResults[plate]?.takeIf { it.optString("state") == "done" && look?.stillSliced != false }?.optJSONObject("cost_facts")
    return Lookkit.ask("old_color_row", jobj("inside" to inside, "facts" to facts, "rows" to JSONArray(compare.tried("old_color")), "tag" to shelf.tag).toString())?.takeIf { it != "null" }?.let { JSONObject(it) }
}

fun purgeAmount(o: JSONObject): String {
    val g = o.optDouble("grams"); val min = o.optDouble("minutes")
    return "%s g".format(if (g < 9.95) "%.1f".format(g) else "%.0f".format(g)) + if (min >= 0.5) ", %.0f min".format(min) else ""
}

/** "Clean or Thrifty": one choice in place of the table of flushing volumes. */
@Composable
fun ColorChangeDialog(app: AppState, onClose: () -> Unit) {
    LaunchedEffect(Unit) { app.loadPurge() }
    val p = app.purge ?: return
    val now = p.optString("now")
    DeskDialog(tr("Color changes"), onClose, onClose, okLabel = tr("Close"), cancelLabel = null) {
        Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (!p.optBoolean("semm")) Text(tr("This printer has a nozzle for each color. Nothing is purged when the color changes."), style = deskText(14))
            else {
                @Composable fun choice(key: String, name: String, text: String) {
                    val on = now == key
                    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(org.orcaport.mobile.ui.Skin.corner(4.dp))).border(if (on) 2.dp else 1.dp, if (on) desk().accent else desk().border, RoundedCornerShape(org.orcaport.mobile.ui.Skin.corner(4.dp)))
                        .clickable {
                            if (!on) app.call("colors.purge_set", jobj("multiplier" to p.optDouble(key + "_multiplier"))) {
                                app.loadPurge()
                                app.call("project.state") { s -> if (s is JSONObject) app.project = s }
                            }
                        }.padding(10.dp)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(tr(name), Modifier.weight(1f), style = deskText(15, FontWeight.SemiBold))
                            p.optJSONObject(key)?.let { Text((if (it.optBoolean("estimate")) tr("about") + " " else "") + purgeAmount(it), style = deskText(14, FontWeight.SemiBold)) }
                        }
                        Text(tr(text), style = deskText(13, color = desk().textDim))
                    }
                }
                @Composable fun card(c: JSONObject, on: Boolean?, again: Boolean = false) = Column(Modifier.fillMaxWidth().alpha(if (c.optBoolean("off")) 0.5f else 1f).clip(RoundedCornerShape(4.dp)).border(if (on == true) 2.dp else 1.dp, if (on == true) desk().accent else desk().border, RoundedCornerShape(4.dp))
                    .clickable(enabled = !c.optBoolean("off")) { if (on != true || again) c.optJSONObject("set")?.let { app.putOldColor(it) } }.padding(10.dp)) {
                    Text(c.optString("name"), style = deskText(15, FontWeight.SemiBold)); Text(c.optString("line"), style = deskText(13, color = desk().textDim))
                    if (c.has("cost")) Text(c.optString("cost"), style = deskText(13, FontWeight.SemiBold))
                }
                @Composable fun places() = p.optJSONObject("inside")?.let { o ->
                    val row = app.oldColor() ?: return@let; val l = row.optJSONArray("places") ?: return@let
                    Text(tr("Where the old color goes"), style = deskText(15, FontWeight.SemiBold))
                    for (k in 0 until l.length()) l.getJSONObject(k).let { card(it, it.optBoolean("on")) }
                    o.optJSONObject("by_file")?.let { card(it, it.optBoolean("on"), again = true) }
                    if (app.look != null && (0 until l.length()).count { !l.getJSONObject(it).optBoolean("off") } > 1) bench.parts.Btn(tr("Compare these ways"), { onClose(); app.look?.page(bench.model.Page.Compare); app.compare.act("kind", "old_color") }, icon = bench.icons.Icons.Compare)
                    if (o.optBoolean("on")) {
                        Text(listOf("line", "rest").filter { !o.isNull(it) }.joinToString(" ") { o.optString(it) }.trim(), style = deskText(13))
                        for (k in listOf("warn", "through")) if (!o.isNull(k)) Text(o.optString(k), style = deskText(13, color = org.orcaport.mobile.ui.OrcaColors.warning))
                        o.optJSONArray("choices")?.let { l -> for (k in 0 until l.length()) card(l.getJSONObject(k), null) }
                    }
                }
                if (app.colorPlace) { places(); Text(tr("How much is purged"), style = deskText(15, FontWeight.SemiBold)) }
                choice("clean", "Clean", "Each color comes out pure.")
                choice("thrifty", "Thrifty", "Purges 70 % less, as new projects do. A light color after a dark one may be tinted.")
                if (now == "own") Text(tr("Now: your own factor") + " ×%.2f".format(p.optDouble("multiplier")), style = deskText(13))
                Text(
                    if (p.has("clean")) tr("Plastic thrown away on this plate") + " (${p.optInt("changes")} " + tr(if (p.optInt("changes") == 1) "change" else "changes") + "). " + tr(if (p.optJSONObject("clean")?.optBoolean("estimate") == true || p.optJSONObject("thrifty")?.optBoolean("estimate") == true) "Times are rough, and \"about\" becomes exact after slicing again." else "Times are rough.")
                    else if (p.optBoolean("not_set_here")) tr("The print file of this plate does not set how much is purged: the printer or its box does, or the prime tower is off.")
                    else tr("Slice the plate to see grams and minutes."),
                    style = deskText(13, color = desk().textDim))
                if (!app.colorPlace) places()
            }
        }
    }
}
