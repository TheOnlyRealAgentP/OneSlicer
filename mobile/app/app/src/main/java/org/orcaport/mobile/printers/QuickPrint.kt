package org.orcaport.mobile.printers

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.engine.Engine
import org.orcaport.mobile.engine.jobj

/** What the one-tap print needs from the rest of the app. */
interface QuickHost {
    /** the file is open: show this project, from now on without a place of its own */
    fun opened(project: JSONObject, presets: JSONObject)
    /** slices the plate and answers with the last `slice` event of it; null when somebody stopped it */
    suspend fun slice(plate: Int): JSONObject?
    /** what the engine warned of while slicing */
    fun warnings(): List<String>
    fun stopSlicing()
    suspend fun supports()
}

/**
 * From a downloaded file to a plate that only waits for "Print": open, arrange, slice, say what is wrong with it. It never
 * starts a printer; that is the last tap in the panel of [Printers]. Knows nothing of Android.
 */
class QuickPrint(private val engine: Engine, private val scope: CoroutineScope, private val host: QuickHost, private val printers: Printers, val name: String, private val path: String) {
    enum class Step { Opening, Choosing, Slicing, Ready, Stopped }
    class Part(val entry: JSONObject) { val name: String = entry.optString("path"); val size = entry.optLong("size"); var on by mutableStateOf(true) }

    var step by mutableStateOf(Step.Opening)
        private set
    /** the models in a ZIP, for the owner to choose from */
    val parts = mutableStateListOf<Part>()
    /** `sites.notes`: what to know about the plate, the worst first */
    var notes by mutableStateOf<List<JSONObject>>(emptyList())
        private set
    /** ended by the owner: nothing more to show */
    var closed by mutableStateOf(false)
        private set

    /** the model is on the plate, even if it can't be printed */
    var onPlate by mutableStateOf(false)
        private set
    /** time and weight, "" before it is sliced */
    var size by mutableStateOf("")
        private set

    private var opened = JSONObject()
    private var plate = 0
    private var work: Job? = null

    fun start() = run {
        if (printers.sending?.running == true) { stop("Another file is on its way to the printer.", "Wait until it is there, then download this one again."); return@run }
        if (!name.endsWith(".zip", true)) { open(listOf(path)); return@run }
        val zip = try { engine.obj("zip.list", jobj("path" to path)) } catch (e: Exception) { stop("This ZIP file is damaged.", "Download it again."); return@run }
        val list = zip.optJSONArray("entries").objects().map { Part(it) }.filter { it.size in 1..LARGEST }
        when (list.size) {
            0 -> stop("There is no model in this ZIP file.", "Open it on the site and download a single model.")
            1 -> extract(list)
            else -> { parts.addAll(list); step = Step.Choosing }
        }
    }

    fun choose() = run { val chosen = parts.filter { it.on }; if (chosen.isNotEmpty()) extract(chosen) }

    /** the note's own remedy: supports, then slice again */
    fun fix(what: String) = run { if (what == "supports") { host.supports(); slice() } }

    fun close() {
        closed = true
        work?.cancel()
        if (step == Step.Slicing) host.stopSlicing()
    }

    private fun run(what: suspend () -> Unit) {
        if (work?.isActive == true || closed) return
        work = scope.launch { try { what() } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (e: Exception) { stop("This file can't be made ready.", e.message.orEmpty()) } }
    }

    private suspend fun extract(chosen: List<Part>) {
        step = Step.Opening
        val files = engine.call("zip.extract", jobj("path" to path, "entries" to JSONArray(chosen.map { it.entry }), "paths_only" to true)) as? JSONArray
        open(files.strings())
    }

    private suspend fun open(files: List<String>) {
        step = Step.Opening
        printers.sending = null   // the plate before this one
        val r = engine.obj("quick.open", jobj("paths" to JSONArray(files), "names" to JSONArray(files.map { it.substringAfterLast('/') }), "title" to name.substringBeforeLast('.')))
        if (r.optBoolean("canceled")) { closed = true; return }   // the owner kept the plate as it was
        opened = r
        val project = r.optJSONObject("project") ?: JSONObject()
        plate = project.optInt("current_plate")
        onPlate = true
        host.opened(project, r.optJSONObject("presets") ?: JSONObject())
        say(null)
        if (notes.any { it.optString("tone") == "stop" }) { step = Step.Stopped; return }
        slice()
    }

    private suspend fun slice() {
        printers.sending = null
        step = Step.Slicing
        val event = host.slice(plate)
        if (event == null) { stop("Slicing was stopped.", "The model is on the plate."); return }
        say(event)
        if (notes.any { it.optString("tone") == "stop" }) { step = Step.Stopped; return }
        val minutes = Math.round(event.optDouble("time", 0.0) / 60)
        size = (if (minutes >= 60) "${minutes / 60} h ${minutes % 60} min" else "$minutes min") + "   ${Math.round(event.optDouble("weight", 0.0))} g"
        printers.open()
        printers.prepare(plate).join()
        step = Step.Ready
    }

    /** asks for the facts and gets the words for them */
    private suspend fun say(sliced: JSONObject?) {
        val facts = engine.obj("quick.facts", jobj("plate" to plate))
        for (k in listOf("made_for", "own_file", "plates")) facts.put(k, opened.opt(k))
        if (sliced != null) facts.put("state", sliced.optString("state")).put("error", sliced.optString("text")).put("warnings", JSONArray(host.warnings()))
        notes = (engine.pure("sites.notes", facts) as? JSONArray).objects()
    }

    private fun stop(text: String, hint: String) { notes = listOf(jobj("tone" to "stop", "text" to text, "hint" to hint)); step = Step.Stopped }

    private companion object { const val LARGEST = 1L shl 30 }
}
