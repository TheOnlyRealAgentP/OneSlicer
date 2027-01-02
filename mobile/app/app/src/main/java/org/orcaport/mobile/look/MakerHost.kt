package org.orcaport.mobile.look

import android.graphics.BitmapFactory
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import bench.model.MakeField
import bench.model.MakePicture
import bench.model.MakeState
import bench.model.Page
import bench.model.Step
import bench.model.Units
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.AppState
import org.orcaport.mobile.engine.Native
import org.orcaport.mobile.engine.jobj
import org.orcaport.mobile.ui.tr
import java.io.File
import kotlin.math.abs

/** Between the makers (src/makers, answers in JSON) and their page. Decides nothing by itself, and keeps nothing of what is typed. */
class MakerHost(private val app: AppState, private val st: LookState) {
    var state by mutableStateOf(MakeState()); private set
    private var running: Job? = null
    private var building: Job? = null
    /** what was pressed, one after the other: a word that is typed must not arrive in another order */
    private var line = Channel<JSONObject>(Channel.UNLIMITED)
    private var pictures = -1L
    private var image by mutableStateOf<ImageBitmap?>(null)
    /** the size that is in the picture: the view follows when it becomes another one */
    private var seen: List<Double>? = null
    private var putting = false

    private suspend fun ask(command: JSONObject): JSONObject? = app.engine.pure("cad.call", command) as? JSONObject

    fun act(what: String, about: String) {
        when (what) {
            "open" -> open(about)
            "set" -> {
                val key = about.substringBefore('='); val value = about.substringAfter('=')
                if (state.fields.any { it.key == key && it.remember }) st.noteMake(kept(state.id, key), value)
                send(jobj("do" to "make_set", "key" to key, "value" to value))
            }
            "crop" -> send(jobj("do" to "make_crop", "crop" to JSONArray(about.split(' ').map { it.toDouble() })))
            "left", "right", "mirror" -> send(jobj("do" to "make_turn", "how" to what))
            "light" -> send(jobj("do" to "make_light", "on" to (state.light != true)))
            "picture" -> app.openDocument(arrayOf("image/*")) { uri -> app.scope.launch { picture(uri) } }
            "sample" -> send(jobj("do" to "make_sample"))
            "fit" -> { Native.vpView("bench"); Native.vpZoomTo("all"); app.redraw() }
            "print" -> print()
            "close" -> st.back()
            "edit" -> app.scope.launch { try { st.openObject(ask(jobj("do" to "make_design")) ?: return@launch) } catch (e: Exception) { app.toast = e.message } }
        }
    }

    private fun open(id: String) {
        running?.cancel(); building?.cancel()
        st.showMaker()
        state = MakeState(id, working = tr("One moment")); seen = null; pictures = -1; image = null
        val now = Channel<JSONObject>(Channel.UNLIMITED); line = now
        running = app.scope.launch {
            try {
                app.engine.pure("cad.view", jobj("on" to true))
                // the letters
                st.design.prepare()
                ask(jobj("do" to "units", "inches" to Units.inches))
                // what it is printed with; while something else is worked on the maker does not wait for that
                val told = launch { runCatching { app.engine.call("cad.print_with", JSONObject()) } }
                withTimeoutOrNull(500) { told.join() }
                take(ask(jobj("do" to "make_open", "id" to id)))
                // what was chosen for this printer the last time
                for (f in state.fields.filter { it.remember }) st.recallMake(kept(id, f.key))?.takeIf { it != f.value }?.let { take(ask(jobj("do" to "make_set", "key" to f.key, "value" to it))) }
                Native.vpView("bench")
                changed()
                launch { snapshotFlow { Units.inches }.collect { i -> ask(jobj("do" to "units", "inches" to i)); take(ask(jobj("do" to "make_show"))) } }
            } catch (e: CancellationException) { throw e } catch (e: Exception) { state = state.copy(working = null, wrong = e.message) }
            for (c in now) try { take(ask(c)); if (c.optString("do") != "make_light") changed() } catch (e: CancellationException) { throw e } catch (e: Exception) { app.toast = e.message; runCatching { take(ask(jobj("do" to "make_show"))) } }
        }
    }
    private fun send(command: JSONObject) { line.trySend(command) }
    private fun kept(maker: String, key: String) = "maker.$maker.$key.${app.presets.optJSONObject("printer")?.optString("name").orEmpty()}"

    /** Makes it anew a moment after the last change. Work on what was wanted before stops at once. */
    private fun changed() {
        building?.cancel()
        building = app.scope.launch {
            delay(90)
            val n = System.nanoTime()
            try {
                app.engine.pure("make.hurry", jobj("number" to n))
                val slow = launch { delay(500); state = state.copy(working = tr("Making it")) }
                try { take(ask(jobj("do" to "make_build", "number" to n))) } finally { slow.cancel() }
                app.redraw()
            } catch (e: CancellationException) { throw e } catch (e: Exception) { state = state.copy(working = null, wrong = e.message) }
        }
    }

    private suspend fun picture(uri: android.net.Uri) {
        val ctx = app.appContext ?: return
        state = state.copy(working = tr("Reading the picture"))
        val name = app.displayName(ctx, uri)
        var file: File? = null
        try { file = File(app.copyToCache(ctx, uri)); take(ask(jobj("do" to "make_picture", "path" to file.path, "name" to name))); changed() }
        catch (e: CancellationException) { throw e } catch (e: Exception) { state = state.copy(working = null); app.toast = e.message }
        finally { withContext(Dispatchers.IO) { file?.delete() } }
    }

    private fun print() {
        if (putting) return
        putting = true
        state = state.copy(working = tr("Putting it on the plate"))
        app.call("make.put") { r ->
            if (r is JSONObject && r.has("objects")) {
                app.project = r
                val made = r.optJSONObject("made") ?: JSONObject()
                if (made.optJSONArray("said")?.toString()?.contains("no_pause") == true) app.toast = tr("This printer's settings have no command for a pause, so the color can't be changed on the way. Choose two materials, or add the command in the printer's settings.")
                else if (made.optInt("pauses") > 0) app.toast = tr("The print pauses where the color changes. Put in the other filament there and go on.")
            }
            st.go(Step.Model)
        }.invokeOnCompletion { putting = false; state = state.copy(working = null) }
    }

    fun leave() {
        running?.cancel(); running = null; building?.cancel()
        state = MakeState(); image = null
        app.scope.launch { runCatching { ask(jobj("do" to "make_close")) }; if (!st.ownView) { runCatching { app.engine.pure("cad.view", jobj("on" to false)) }; Native.vpZoomTo("all") }; app.redraw() }
    }

    private suspend fun take(j: JSONObject?) {
        val m = j?.optJSONObject("maker") ?: return
        val p = j.optJSONObject("picture")
        if (p == null) { image = null; pictures = -1 } else if (p.optLong("number") != pictures) {
            pictures = p.optLong("number")
            val small = ask(jobj("do" to "make_small"))?.optString("png").orEmpty()
            image = withContext(Dispatchers.Default) { runCatching { java.util.Base64.getDecoder().decode(small).let { BitmapFactory.decodeByteArray(it, 0, it.size)?.asImageBitmap() } }.getOrNull() }
        }
        val size = j.optJSONArray("size")?.let { a -> List(a.length()) { a.optDouble(it) } }
        val ready = j.optBoolean("ready")
        state = MakeState(m.optString("id"), tr(m.optString("name")), tr(m.optString("line")), m.optBoolean("takes_picture"), m.optBoolean("secrets"),
            j.optJSONArray("fields").objects().map { f -> MakeField(f.optString("key"), tr(f.optString("name")), f.optString("note").ifEmpty { null }?.let(::tr), tr(f.optString("section")), f.optString("kind"), f.optString("value"), f.optString("unit"),
                f.optString("min"), f.optString("max"), f.optJSONArray("options")?.let { o -> List(o.length()) { o.getJSONArray(it).let { x -> x.optString(0) to tr(x.optString(1)) } } }.orEmpty(), f.optBoolean("more"), f.optBoolean("secret"), f.optJSONObject("drawings")?.let { d -> d.keys().asSequence().associateWith { d.optString(it) } }.orEmpty(), f.optBoolean("remember")) },
            p?.let { MakePicture(it.optString("name"), it.optInt("w"), it.optInt("h"), it.optJSONArray("crop").let { c -> List(4) { k -> c?.optDouble(k)?.toFloat() ?: 0f } }, image) },
            if (j.isNull("wrong") || p == null && m.optBoolean("takes_picture")) null else sentence(j.optJSONObject("wrong")), j.optJSONArray("notes").objects().map(::sentence),
            size?.let { s -> s.joinToString(" × ") { Units.short(it, 1) } + " " + Units.name }, if (j.isNull("grams")) null else j.optDouble("grams"), ready, if (j.isNull("light")) null else j.optBoolean("light"), sketches = j.optJSONArray("sketches")?.let { a -> List(a.length()) { a.optString(it) } }.orEmpty(), design = m.optBoolean("design"))
        // it has another size than what the view was set to
        val old = seen
        if (ready && size != null && (old == null || size.indices.any { abs(size[it] - old[it]) > 0.12 * maxOf(old[it], 1.0) })) { seen = size; Native.vpZoomTo("all") }
        app.redraw()
    }
    /** a sentence in the app's language, with its gaps filled */
    private fun sentence(t: JSONObject?): String {
        var s = tr(t?.optString("msg").orEmpty())
        t?.optJSONArray("args")?.let { a -> for (i in 0 until a.length()) s = s.replace("%${i + 1}%", a.optString(i)) }
        return s
    }
}
