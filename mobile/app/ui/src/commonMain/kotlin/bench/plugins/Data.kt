package bench.plugins

import androidx.compose.runtime.Immutable
import kotlinx.coroutines.flow.Flow

/** What the screens for plugins need from the app: commands of the engine (PluginMaker.cpp, crate pluginkit) and its events. */
interface PluginHost {
    /** a command that answers at once, also while a plugin runs. Throws [PluginError] with a sentence for the person. */
    fun now(cmd: String, vararg args: Pair<String, Any?>): Any?
    /** a command that needs the engine: waits its turn */
    suspend fun ask(cmd: String, vararg args: Pair<String, Any?>): Any?
    /** "plugin_watch", "plugins", "plugin_ran", "slice", "slice_finished" */
    val events: Flow<Pair<String, Fields>>
    fun openPage(id: String)
    fun openModel()
    /** the app hangs in a plugin: ends it and starts it again */
    fun restart()
    /** the system's file picker: a path the engine can read, and the name; null when nothing was picked */
    suspend fun pick(): Pair<String, String>?
    /** where a file that is handed over is written, and handing it over */
    fun shareFile(name: String): String
    fun share(path: String)
}

class PluginError(message: String) : Exception(message)

typealias Fields = Map<String, Any?>

@Suppress("UNCHECKED_CAST") fun Any?.fields(): Fields = this as? Fields ?: emptyMap()
fun Any?.items(): List<Any?> = this as? List<Any?> ?: emptyList()
fun Fields.text(k: String): String = this[k]?.toString().orEmpty()
fun Fields.int(k: String): Int = (this[k] as? Number)?.toInt() ?: 0
fun Fields.long(k: String): Long = (this[k] as? Number)?.toLong() ?: 0
fun Fields.num(k: String): Double? = (this[k] as? Number)?.toDouble()
fun Fields.yes(k: String): Boolean = this[k] == true
fun Fields.sub(k: String): Fields? = (this[k] as? Map<*, *>)?.fields()
fun Fields.all(k: String): List<Fields> = this[k].items().map { it.fields() }

/** An error of a plugin in plain words. */
@Immutable data class Trouble(val text: String, val line: Int, val detail: String, val stopped: Boolean, val sentence: String)
fun Fields.trouble(k: String = "trouble"): Trouble? = sub(k)?.let { Trouble(it.text("text"), it.int("line"), it.text("detail").ifEmpty { it.text("message") }, it.yes("stopped"), it.text("sentence")) }

@Immutable data class Part(val name: String, val kind: String, val used: Boolean, val page: String?)

/** What a plugin can reach, by its program text. */
@Immutable data class ReachLine(val text: String, val weight: String)
@Immutable data class Reach(val kinds: List<String>, val lines: List<ReachLine>, val hosts: List<String>, val packages: List<String>, val asks: List<Allowed> = emptyList())
/** one permission of the slicer: its kind there, and what for */
@Immutable data class Allowed(val kind: String, val value: String) {
    val text get() = when (kind) {
        "fs_read" -> "Read $value"; "fs_readwrite" -> "Read and change $value"; "network", "network_http", "network_socket" -> "Use the network: $value"; "process" -> "Start $value"
        "threading" -> "Work in the background"; "full_access" -> "Everything, without asking"; else -> value
    }
}
fun Fields.reach(): Reach = Reach(all("kinds").map { it.text("title") }, all("lines").map { ReachLine(it.text("text"), it.text("weight")) }, this["hosts"].items().map { it.toString() }, this["packages"].items().map { it.toString() }, all("asks").map { Allowed(it.text("kind"), it.text("value")) })

/** A plugin in the list: made here ([id]), installed ([installed]), or both. */
@Immutable data class Entry(
    val key: String, val id: String?, val installed: Boolean, val name: String, val author: String, val version: String, val about: String, val icon: String, val kind: String,
    val on: Boolean = false, val loading: Boolean = false, val broken: String? = null, val trouble: Trouble? = null, val parts: List<Part> = emptyList(), val reach: Reach? = null,
    val draft: Boolean = false, val versions: Int = 0, val changed: Long = 0, val file: String = "", val wheel: Boolean = false, val allowed: List<Allowed> = emptyList(),
) {
    val slicing get() = parts.any { it.kind == "slicing-pipeline" }
    val used get() = parts.any { it.used }
}

@Immutable data class Note(val id: Long, val title: String, val text: String, val plugin: String)
@Immutable data class Template(val id: String, val kind: String, val title: String, val text: String, val icon: String, val level: Int)

/** A plugin that has the word now, and since how many seconds. */
@Immutable data class Running(val id: Long, val plugin: String, val lane: String, val seconds: Int, val asking: Boolean, val stopping: Boolean, val stuck: Boolean)

@Immutable data class Fix(val label: String, val start: Int, val end: Int, val new: String, val cursor: Int)
@Immutable data class Problem(val line: Int, val start: Int, val end: Int, val level: String, val text: String, val fix: Fix?)
@Immutable data class Knob(val name: String, val kind: String, val value: Any?, val note: String, val min: Double?, val max: Double?, val choices: List<String>)
@Immutable data class Suggestion(val label: String, val detail: String, val insert: String, val back: Int)
@Immutable data class Version(val n: Long, val ms: Long, val note: String, val keep: Boolean, val size: Int)
@Immutable data class Out(val text: String, val error: Boolean)

/** What came out of a run. */
@Immutable data class Outcome(val good: Boolean, val title: String, val text: String = "", val trouble: Trouble? = null, val numbers: List<Triple<String, String, String>> = emptyList(), val file: String = "",
                              val places: List<Place> = emptyList(), val page: String? = null, val undo: Boolean = false,
                              val changed: List<Triple<String, String, String>> = emptyList())
@Immutable data class Place(val line: Int, val height: String, val old: List<String>, val new: List<String>)

fun Fields.allowed(): List<Allowed> = listOf("fs_read", "fs_readwrite", "network_http", "network_socket", "process", "events").flatMap { k -> this[k].items().map { Allowed(k, it.toString()) } } + listOf("threading", "full_access").filter { yes(it) }.map { Allowed(it, "") }

/** the event "plugin_ran" */
fun Fields.ran(): Outcome {
    val t = trouble(); val s = text("state")
    return Outcome(s == "done" || s == "skipped", when { t?.stopped == true || s == "canceled" -> "Stopped"; s == "error" -> "It ended with an error"; s == "skipped" -> "Nothing to do"; else -> "Done" }, t?.text ?: text("text"), t,
        changed = all("changed").map { Triple(it.text("name").ifEmpty { it.text("key").ifEmpty { "Preset" } }, it.text("old"), it.text("new")) }, undo = all("changed").any { it.text("key").isNotEmpty() })
}

fun kindTitle(kind: String) = when (kind) {
    "slicing-pipeline" -> "Changes the slicing"
    "script" -> "Starts with a button"
    "pages" -> "A page of its own"
    "resource-texture" -> "Textures"
    "printer-connection" -> "Printer connection"
    else -> "Plugin"
}
