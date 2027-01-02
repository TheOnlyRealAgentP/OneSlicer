package org.orcaport.mobile.ui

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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import bench.platform.Lookkit
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.AppState
import org.orcaport.mobile.engine.jobj
import org.orcaport.mobile.prepare.DeskDialog
import org.orcaport.mobile.prepare.PanelButton

/** A change the doctor made, so that it can be taken back: only while the same presets are chosen. */
data class DoctorStep(val cause: String, val presets: String, val changes: List<JSONObject>)

private fun JSONArray?.all(): List<JSONObject> = if (this == null) emptyList() else List(length()) { getJSONObject(it) }

private fun AppState.presetNames() = listOf("print", "printer").joinToString { presets.optJSONObject(it)?.optString("selected").orEmpty() } +
    presets.optJSONArray("filaments")?.optJSONObject(0)?.optString("name").orEmpty()

/** Writes one setting; `then` when the engine has it. */
private fun AppState.put(c: JSONObject, value: String, then: () -> Unit) =
    call("config.set", jobj("type" to c.optString("home"), "key" to c.optString("key"), "value" to value).apply { if (c.optString("home") == "filament") put("index", 0) }) { then() }

private fun AppState.putAll(changes: List<JSONObject>, value: (JSONObject) -> String, then: () -> Unit) {
    val first = changes.firstOrNull() ?: return then()
    put(first, value(first)) { putAll(changes.drop(1), value, then) }
}

/** "What went wrong?": the fault, its likely causes and what each would change (lookkit, doctor.rs). */
@Composable
fun DoctorDialog(app: AppState, onClose: () -> Unit) {
    val about = remember { Lookkit.ask("doctor", "{}")?.let { JSONObject(it) } } ?: return
    var fault by remember { mutableStateOf<String?>(null) }
    var found by remember { mutableStateOf<JSONObject?>(null) }
    var filament by remember { mutableStateOf("") }
    var round by remember { mutableIntStateOf(0) }
    LaunchedEffect(fault, round, app.presets) {
        val id = fault ?: return@LaunchedEffect
        app.call("look.doctor", jobj("keys" to about.getJSONObject("keys"))) { r ->
            // settings are written to the preset the editor holds: that has to be the one the first slot prints with
            val slot = app.presets.optJSONArray("filaments")?.optJSONObject(0)?.optString("name").orEmpty()
            if (r is JSONObject && slot.isNotEmpty() && r.optString("filament") != slot) app.call("presets.select", jobj("type" to "filament", "name" to slot)) { round++ }
            else if (r is JSONObject) {
                filament = r.optString("filament")
                found = Lookkit.ask("doctor", r.put("fault", id).toString())?.let { JSONObject(it) }
            }
        }
    }
    val f = found?.takeIf { it.optString("id") == fault }
    DeskDialog(tr(f?.optString("name") ?: "What went wrong?"), onClose, onClose, okLabel = tr("Close"),
        cancelLabel = if (fault != null) tr("Back") else null, cancel = { fault = null; found = null }) {
        Column(Modifier.verticalScroll(rememberScrollState(), enabled = true), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (fault == null) for (x in about.getJSONArray("faults").all()) Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(Skin.corner(4.dp))).border(Skin.line, desk().border, RoundedCornerShape(Skin.corner(4.dp)))
                .clickable { fault = x.optString("id") }.heightIn(min = 48.dp).padding(horizontal = 12.dp, vertical = 8.dp)) {
                Text(tr(x.optString("name")), style = deskText(15, FontWeight.SemiBold))
                Text(tr(x.optString("looks")), style = deskText(13, color = desk().textDim))
            } else if (f != null) {
                Text(tr("Likely causes, the most likely first. Try one at a time. Filament:") + " " + filament, style = deskText(13, color = desk().textDim))
                f.getJSONArray("causes").all().forEachIndexed { i, c ->
                    val id = "$fault/$i"
                    val done = app.doctorSteps.lastOrNull { it.cause == id && it.presets == app.presetNames() }
                    val changes = c.getJSONArray("changes").all()
                    Column(Modifier.fillMaxWidth().border(Skin.line, desk().border, RoundedCornerShape(Skin.corner(4.dp))).padding(10.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Text("${i + 1}. " + tr(c.optString("title")), style = deskText(15, FontWeight.SemiBold))
                        Text(tr(c.optString("why")), style = deskText(13, color = desk().textDim))
                        @Composable fun line(x: JSONObject, from: String, to: String) = Row {
                            Text(tr(x.optString("name")), Modifier.weight(1f), style = deskText(14))
                            val unit = x.optString("unit").let { if (it.isEmpty() || it == "%") it else " $it" }
                            fun shown(v: String) = if (x.optString("unit") == "") when (v) { "0" -> tr("off"); "1" -> if (x.optString("key").let { k -> k.startsWith("enable") || k.startsWith("reduce") || k.startsWith("wipe") }) tr("on") else v; "nil" -> tr("as the printer"); else -> v.replace('_', ' ') } else v.removeSuffix("%")
                            Text("${shown(from)} → ${shown(to)}$unit", style = deskText(14, FontWeight.SemiBold))
                        }
                        if (done != null) {
                            for (x in done.changes) line(x, x.optString("from"), x.optString("to"))
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Text(tr("Applied"), Modifier.weight(1f), style = deskText(13, color = desk().accent))
                                PanelButton(tr("Undo")) { app.putAll(done.changes.reversed(), { it.optString("was") }) { app.doctorSteps.remove(done); round++ } }
                            }
                        }
                        // after "Apply" the same cause can go one step further
                        if (changes.isNotEmpty()) {
                            if (done != null) Text(tr("One step further:"), style = deskText(13, color = desk().textDim))
                            for (x in changes) line(x, x.optString("from"), x.optString("to"))
                            Row(Modifier.fillMaxWidth(), Arrangement.End) {
                                PanelButton(tr("Apply"), primary = done == null) {
                                    val all = (done?.changes.orEmpty() + changes).groupBy { it.optString("key") }.map { (_, l) ->
                                        // the first value before and the newest after, so one "Undo" takes all steps back
                                        JSONObject(l.first().toString()).put("to", l.last().optString("to"))
                                    }
                                    app.putAll(changes, { it.optString("to") }) { done?.let { app.doctorSteps.remove(it) }; app.doctorSteps.add(DoctorStep(id, app.presetNames(), all)); round++ }
                                }
                            }
                        } else if (done == null && !c.optBoolean("advice")) Text(tr("Its setting cannot go further here."), style = deskText(13, color = desk().textDim))
                    }
                }
            }
        }
    }
}
