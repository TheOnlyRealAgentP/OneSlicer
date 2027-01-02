package org.orcaport.mobile.printers

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.BuildConfig
import org.orcaport.mobile.engine.Engine
import org.orcaport.mobile.engine.jobj
import org.orcaport.mobile.ui.tr

/** What the system does for the print station. */
interface StationGuard {
    /** how this device is called when nobody has given it a name */
    val deviceName: String
    /** it is on: keeps the program alive in the background, and shows that all the time */
    fun on(title: String, text: String)
    fun off()
    /** somebody waits for a tap here, perhaps while another program is in front */
    fun ask(job: Long, title: String, text: String)
    fun asked()
    /** a browser is there or a file is on its way: the device must not fall asleep */
    fun busy(yes: Boolean)
}

/**
 * The print station, as the screen sees it: the slicer's web page in a browser of this network prints on the printers set
 * up here. All of it is Rust (src/station); this only keeps what it tells, and the paired browsers with their keys.
 */
class Station(private val engine: Engine, private val scope: CoroutineScope, private val printers: Printers, private val vault: PrinterVault, private val guard: StationGuard) {
    /** `station.state` */
    var state by mutableStateOf(JSONObject())
        private set
    /** why it did not start */
    var trouble by mutableStateOf<JSONObject?>(null)
    /** switch it on by itself when the program starts */
    var keep by mutableStateOf(false)
        private set
    var ask by mutableStateOf("first")
        private set
    /** the connected pages may see the cameras of the printers */
    var camera by mutableStateOf(false)
        private set
    /** the connected pages may move, heat and tune the printers */
    var hands by mutableStateOf(false)
        private set
    var name by mutableStateOf("")
        private set
    /** when the code on the screen runs out */
    var until by mutableStateOf(0L)
        private set
    /** its page is on the screen, and where Back leads from there */
    var page by mutableStateOf(false)
    var back: () -> Unit = { page = false }
    /** asks the system for the permission to show notifications, where that needs a person */
    var mayNotify: () -> Unit = {}

    val on get() = state.optBoolean("on")
    /** this program tells Spoolman what was printed, so the web page must not do it, too */
    var reports: () -> Boolean = { false }
    fun reportsChanged() { if (on) call("station.names", jobj("names" to names(), "reports" to reports())) }
    val hasPrinters get() = printers.saved.isNotEmpty()
    /** the first job that waits for a tap: `{job, browser, printer_name}` */
    val asking get() = state.optJSONArray("jobs").objects().firstOrNull { it.optJSONObject("job")?.optString("stage") == "asking" }

    private var browsers: List<JSONObject> = emptyList()
    private var told = -1L

    /** Once, when the program has started. */
    fun begin() {
        val all = vault.load()
        browsers = all.filter { it.optString("id") != SETTINGS }
        all.find { it.optString("id") == SETTINGS }?.let { keep = it.optBoolean("keep"); ask = it.optString("ask", "first"); camera = it.optBoolean("camera"); hands = it.optBoolean("hands"); name = it.optString("name") }
        printers.stayAwake = { on }
        printers.onSaved = { if (on) call("station.names", jobj("names" to names())) }
        // the paired browsers can be seen and removed while it is off, too
        if (keep) start() else if (browsers.isNotEmpty()) call("station.names", jobj("browsers" to JSONArray(browsers)))
    }

    private fun save() = vault.save(browsers + jobj("id" to SETTINGS, "keep" to keep, "ask" to ask, "camera" to camera, "hands" to hands, "name" to name))
    private fun names() = JSONObject().apply { printers.saved.forEach { put(it.optString("id"), title(printers, it)) } }

    private fun call(command: String, args: JSONObject = JSONObject()) = scope.launch {
        val r = try { engine.pure(command, args) as? JSONObject ?: JSONObject() } catch (e: Exception) { jobj("failed" to jobj("text" to (e.message ?: e.toString()))) }
        r.optJSONObject("failed")?.let { trouble = it }
    }

    fun switch(yes: Boolean) {
        trouble = null
        if (!yes) { call("station.stop"); return }
        mayNotify()
        start()
    }

    private fun start() {
        printers.open()
        call("station.start", jobj("name" to name.ifEmpty { guard.deviceName }, "version" to BuildConfig.VERSION_NAME, "ask" to ask, "camera" to camera, "hands" to hands, "names" to names(), "reports" to reports(), "browsers" to JSONArray(browsers)))
    }

    /** Shows that it is on. Again when the person has just allowed notifications: one from before that never appears. */
    fun show() { if (on) guard.on(tr("The print station is on"), tr("Connected web pages in this network can print on your printers.")) }

    fun keep(yes: Boolean) { keep = yes; save() }
    fun camera(yes: Boolean) { camera = yes; save(); if (on) call("station.camera", jobj("camera" to yes)) }
    fun hands(yes: Boolean) { hands = yes; save(); if (on) call("station.hands", jobj("hands" to yes)) }
    fun ask(mode: String) { ask = mode; save(); call("station.ask", jobj("ask" to mode)) }
    /** counts from the next time it is switched on */
    fun name(text: String) { name = text; save() }
    fun pair() = call("station.code")
    fun noCode() = call("station.no_code")
    fun remove(id: String) = call("station.remove", jobj("id" to id))
    fun answer(job: Long, yes: Boolean) { guard.asked(); call("station.answer", jobj("job" to job, "yes" to yes)) }

    /** True if the event was one of ours. */
    fun onEvent(kind: String, data: JSONObject): Boolean {
        when (kind) {
            "station" -> {
                val was = on
                state = data
                until = data.optJSONObject("code")?.let { System.currentTimeMillis() + it.optLong("seconds") * 1000 } ?: 0
                if (on != was) { if (on) show() else { guard.off(); printers.rest() } }
                guard.busy(on && (data.optJSONArray("browsers").objects().any { it.optBoolean("here") } || data.optJSONArray("jobs").objects().any { it.optJSONObject("job")?.optString("stage") in UNDER_WAY }))
                val a = asking
                val job = a?.optJSONObject("job")?.optLong("job") ?: -1
                if (job != told) { told = job; if (a == null) guard.asked() else guard.ask(job, question(a), tr(EMPTY)) }
            }
            "station_keep" -> { browsers = data.optJSONArray("browsers").objects(); save() }
            else -> return false
        }
        return true
    }

    fun question(a: JSONObject): String = tr("%1 wants to print %2 on %3").replace("%1", a.optString("browser")).replace("%2", a.optJSONObject("job")?.optString("name").orEmpty()).replace("%3", a.optString("printer_name"))

    companion object {
        const val EMPTY = "Is the plate empty? Look at the printer: the last print has to be off, and the plate in place."
        private const val SETTINGS = "settings"
        private val UNDER_WAY = listOf("taking", "checking", "asking", "sending", "starting")
    }
}
