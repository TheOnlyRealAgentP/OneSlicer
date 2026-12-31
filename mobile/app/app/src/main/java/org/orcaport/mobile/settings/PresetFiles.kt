package org.orcaport.mobile.settings

import android.content.Context
import android.net.Uri
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import bench.platform.Lookkit
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.AppState
import org.orcaport.mobile.engine.jobj
import org.orcaport.mobile.prepare.DeskDialog
import org.orcaport.mobile.printers.objects
import org.orcaport.mobile.ui.deskText
import org.orcaport.mobile.ui.tr
import java.io.File

/**
 * Files with presets: single ones, packed ones of this program and of OrcaSlicer, and ZIP files of these. They are taken apart in Rust
 * (lookkit/src/preset_files.rs), and the engine gets one preset after the other: so they become presets like all others, which can be changed and
 * deleted. What is for another printer isn't lost: one press takes that printer and what is for it. The page does the same (web/pagekit/src/bundle.rs).
 */
class PresetFiles(private val app: AppState) {
    /** what is told after files were opened; [to]: the printer (maker, model, nozzle) the rest of them is for */
    class Said(val title: String, val text: String, val button: String = "", val to: List<String> = emptyList(), val printer: String = "",
               val files: List<Pair<String, String>> = emptyList(), /** what came the first time */ val came: JSONArray = JSONArray())
    var said by mutableStateOf<Said?>(null)

    private suspend fun ask(q: JSONObject): Any = withContext(Dispatchers.IO) {
        val a = Lookkit.ask("presets", q.toString()) ?: """{"error": "This version of the program can't open files with presets."}"""
        if (a.startsWith("[")) JSONArray(a) else JSONObject(a)
    }

    fun open(ctx: Context, uris: List<Uri>) = work("Loading…") { take(uris.map { app.displayName(ctx, it) to app.copyToCache(ctx, it) }) }

    /** the printer the files are for, then the files once more, then the printer that is in them */
    fun switch() {
        val s = said ?: return; if (s.to.size < 3) return; said = null
        work("Choosing the printer…") {
            val now = app.engine.obj("printer.take", jobj("maker" to s.to[0], "model" to s.to[1], "nozzle" to s.to[2]))
            if (now.optBoolean("canceled")) { said = s; return@work }   // unsaved changes, and the answer was Cancel: the way stays open
            app.presets = now
            take(s.files, s)
            val mine = app.engine.call("presets.list", jobj("type" to "printer")) as? JSONArray
            if (s.printer.isNotEmpty() && mine.objects().any { it.optString("name") == s.printer }) app.presets = app.engine.obj("presets.select", jobj("type" to "printer", "name" to s.printer, "force" to true))
        }
    }

    private fun work(what: String, does: suspend () -> Unit) = app.scope.launch {
        app.progress = tr(what)
        try { does() } catch (e: Exception) { said = Said(tr("Import Configs"), e.message ?: e.toString()) }
        app.progress = null; app.redraw()
    }

    /** [before]: what was told the first time, when the files are opened again on their printer */
    private suspend fun take(files: List<Pair<String, String>>, before: Said? = null) {
        val first = before == null
        val root = app.engine.call("presets.folder") as String; val data = app.engine.dataDir.absolutePath
        val out = File(app.appContext?.cacheDir, "import/presets-${System.nanoTime()}")
        try {
            val open = ask(jobj("do" to "open", "files" to JSONArray(files.map { (n, p) -> jobj("name" to n, "path" to p) }), "out" to out.path, "plates" to "$data/bed_textures", "own" to data)) as JSONObject
            open.optString("error").ifEmpty { null }?.let { said = Said(tr("Import Configs"), it); return }
            suspend fun here() = ask(jobj("do" to "here", "root" to root)) as JSONArray
            fun list(a: JSONArray) = List(a.length()) { a.getJSONArray(it).let { p -> Triple(p.optString(0), p.optString(1), p.optString(2)) } }
            val old = here(); val was = list(old); val presets = open.getJSONArray("presets"); val all = open.getJSONArray("paths")
            // the second time what was left out the first time, and what came then: now it is based on the preset it belongs to
            val paths = if (before == null) all else (ask(jobj("do" to "again", "presets" to presets, "here" to old, "came" to before.came)) as JSONArray).let { l -> JSONArray(List(l.length()) { all.getString(l.getInt(it)) }) }
            // of those in use, the ones without a change: afterwards they are as the file says
            val used = listOf("printer", "filament", "print").mapNotNull { k -> app.engine.obj("presets.state").optJSONObject(k)?.takeIf { !it.optBoolean("dirty") }?.let { k to it.optString("name") } }
            val printer = app.presets.optJSONObject("printer")
            app.engine.call("configs.import", jobj("paths" to paths, "overwrite" to !first))
            val after = here(); val now = list(after)
            for ((kind, name) in used) {
                val new = now.find { it.first == kind && it.second == name } ?: continue
                if (new !in was) app.engine.call("presets.discard", jobj("type" to kind))
            }
            app.presets = app.engine.obj("presets.state")
            // the long list of all printers only when something is left over
            val left = first && presets.objects().any { p -> now.none { it.second == p.optString("name") } }
            val s = ask(jobj("do" to "said", "presets" to presets, "before" to old, "after" to after, "models" to if (left) app.engine.call("printer.models") else JSONArray(),
                "now" to JSONArray(listOf(printer?.optString("model").orEmpty(), printer?.optString("variant").orEmpty())), "first" to first)) as JSONObject
            val to = s.optJSONArray("to")?.let { t -> List(t.length()) { t.optString(it) } } ?: emptyList()
            said = Said(s.optString("title"), s.optString("text"), s.optString("button"), to, if (s.isNull("printer")) "" else s.optString("printer"), files, s.optJSONArray("came") ?: JSONArray())
        } finally { withContext(Dispatchers.IO) { out.deleteRecursively() } }
    }
}

@Composable
fun PresetFilesDialog(p: PresetFiles) {
    val s = p.said ?: return; val close = { p.said = null }
    if (s.to.isEmpty()) DeskDialog(s.title, onDismiss = close, ok = close, cancelLabel = null) { Text(s.text, style = deskText(14)) }
    else DeskDialog(s.title, onDismiss = close, ok = { p.switch() }, okLabel = s.button, cancelLabel = "Not now") { Text(s.text, style = deskText(14)) }
}
