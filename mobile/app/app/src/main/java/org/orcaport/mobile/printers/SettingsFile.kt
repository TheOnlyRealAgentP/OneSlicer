package org.orcaport.mobile.printers

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.AppState
import org.orcaport.mobile.engine.jobj
import org.orcaport.mobile.ui.tr

/**
 * The settings of a print file as presets of one's own. Rust reads them out of files of OrcaSlicer, Bambu Studio, PrusaSlicer
 * and Cura (src/printers/src/settings.rs), the core says what that would change here (SettingsFile.cpp).
 */
class SettingsFile(private val app: AppState, file: String) {
    var error by mutableStateOf<JSONObject?>(null); private set
    /** what stands in the file, and what would be different */
    var found by mutableStateOf<JSONObject?>(null); private set
    var changes by mutableStateOf<JSONObject?>(null); private set
    var name by mutableStateOf(file.removeSuffix(".gcode").removeSuffix(".3mf").removeSuffix(".gcode").removeSuffix(".bgcode").take(60))
    val take = mutableStateListOf("print")
    var busy by mutableStateOf(false); private set
    /** the names of the presets that were made */
    var done by mutableStateOf<List<String>?>(null); private set

    fun count(sort: String) = changes?.optJSONObject(sort)?.optJSONArray("changes")?.length() ?: 0

    suspend fun read(path: String) {
        val r = app.engine.pure("printers.settings", jobj("file" to path)) as? JSONObject ?: JSONObject()
        r.optJSONObject("failed")?.let { error = it; return }
        try { changes = app.engine.obj("settings.from_file", jobj("print" to r.optJSONObject("print"), "material" to r.optJSONObject("material"))); found = r } catch (e: Exception) { error = jobj("text" to (e.message ?: e.toString())) }
        if (count("print") == 0) take.remove("print")
    }

    suspend fun keep() {
        val f = found ?: return
        if (busy) return
        busy = true; error = null
        try {
            val r = app.engine.obj("settings.from_file", jobj("print" to f.optJSONObject("print"), "material" to f.optJSONObject("material"), "name" to name.trim(), "take" to JSONArray(take.toList())))
            r.optJSONObject("presets")?.let { app.presets = it }
            done = listOf("print", "filament").mapNotNull { r.optJSONObject(it)?.optString("name")?.ifEmpty { null } }.distinct()
            app.redraw()
        } catch (e: Exception) { error = jobj("text" to (e.message ?: e.toString())) }
        busy = false
    }
}

@Composable
fun SettingsFileDialog(s: SettingsFile, close: () -> Unit) {
    val scope = rememberCoroutineScope(); val f = s.found; val c = MaterialTheme.colorScheme
    var all by remember { mutableStateOf(false) }
    Dialog(close, DialogProperties(usePlatformDefaultWidth = false)) {
        Surface(Modifier.padding(12.dp).widthIn(max = 720.dp).fillMaxWidth(), MaterialTheme.shapes.extraLarge, c.surface) {
            Column(Modifier.padding(20.dp), Arrangement.spacedBy(12.dp)) {
                Text(tr("Settings from a print file"), style = MaterialTheme.typography.headlineSmall)
                Column(Modifier.weight(1f, false).verticalScroll(rememberScrollState()), Arrangement.spacedBy(10.dp)) {
                    s.error?.let { Trouble(it) }
                    val done = s.done
                    if (done != null) Text(tr("Saved and chosen: %s").replace("%s", done.joinToString(", ")), color = c.primary)
                    else if (f == null) { if (s.error == null) LinearProgressIndicator(Modifier.fillMaxWidth()) }
                    else {
                        Text(listOf(f.optString("program"), f.optString("printer"), f.optString("process"), f.optString("filament")).filter { it.isNotEmpty() }.joinToString("\n"), color = c.onSurfaceVariant)
                        if (f.optBoolean("partly")) Text(tr("Cura only writes down what was changed from its own profile. The rest stays as it is here."), color = c.tertiary)
                        Text(tr("They are saved as your own presets, based on the ones selected now. Your printer stays selected. Speeds made for another printer may be too fast for it."))
                        for ((sort, title) in listOf("print" to tr("Print settings"), "filament" to tr("Filament settings"))) {
                            val n = s.count(sort); val on = sort in s.take; val turn = { if (n > 0 && !s.take.remove(sort)) s.take.add(sort); Unit }
                            Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).clickable(enabled = n > 0, onClick = turn), verticalAlignment = Alignment.CenterVertically) {
                                Checkbox(on && n > 0, { turn() }, enabled = n > 0)
                                Text(title + "   " + if (n == 0) tr("no changes") else if (n == 1) tr("1 change") else tr("%s changes").replace("%s", n.toString()))
                            }
                        }
                        OutlinedTextField(s.name, { s.name = it.take(80) }, Modifier.fillMaxWidth(), label = { Text(tr("Name")) }, singleLine = true)
                        TextButton({ all = !all }, Modifier.heightIn(min = 48.dp)) { Text(tr("What changes") + if (all) " ▴" else " ▾") }
                        if (all) for (sort in listOf("print", "filament")) for (x in s.changes?.optJSONObject(sort)?.optJSONArray("changes").objects())
                            Column { Text(x.optString("label"), style = MaterialTheme.typography.labelLarge); Text(x.optString("now") + "  →  " + x.optString("new"), maxLines = 2, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodyMedium, color = c.onSurfaceVariant) }
                        val left = f.optJSONArray("left").strings() + s.changes?.optJSONArray("refused").strings()
                        if (left.isNotEmpty()) Text(tr("Not imported:") + " " + left.take(12).joinToString(", ") + if (left.size > 12) " …" else "", color = c.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
                        Text(tr("Scripts and custom G-code in the file are never imported."), color = c.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
                    }
                }
                Row(Modifier.align(Alignment.End), Arrangement.spacedBy(8.dp)) {
                    TextButton(close, Modifier.heightIn(min = 48.dp)) { Text(tr(if (s.done != null) "OK" else "Cancel")) }
                    if (f != null && s.done == null) Button({ scope.launch { s.keep() } }, Modifier.heightIn(min = 48.dp), enabled = !s.busy && s.name.isNotBlank() && s.take.any { s.count(it) > 0 }) { Text(tr("Save as my presets")) }
                }
            }
        }
    }
}
