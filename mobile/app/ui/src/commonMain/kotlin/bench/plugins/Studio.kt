package bench.plugins

import androidx.compose.runtime.*
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** All plugins, the one that is open in the maker, and those that run right now. */
class Studio(val host: PluginHost, private val scope: CoroutineScope) {
    var list by mutableStateOf<List<Entry>>(emptyList()); private set
    var ready by mutableStateOf(false); private set
    var trouble by mutableStateOf(""); private set
    var notes by mutableStateOf<List<Note>>(emptyList()); private set
    val templates: List<Template> by lazy { runCatching { host.now("templates").items().map { it.fields() }.map { Template(it.text("id"), it.text("kind_title").ifEmpty { kindTitle(it.text("kind")) }, it.text("title"), it.text("text"), it.text("icon"), it.int("level")) } }.getOrDefault(emptyList()) }
    var open by mutableStateOf<String?>(null)
    var choosing by mutableStateOf(false)
    var maker by mutableStateOf<Maker?>(null); private set
    var said by mutableStateOf<String?>(null)
    var undelete by mutableStateOf<String?>(null); private set
    var results by mutableStateOf<Map<String, Outcome>>(emptyMap()); private set
    var working by mutableStateOf<Set<String>>(emptySet()); private set
    /** those that take long, by number */
    val running = mutableStateMapOf<Long, Running>()
    val now: Entry? get() = list.firstOrNull { it.key == open }

    /** the one reader of the app's events hands them on */
    fun event(kind: String, e: Fields) {
        when (kind) {
            "plugins" -> refresh()
            "plugin_ran" -> {
                val key = e.text("key"); val r = e.ran()
                val out = runCatching { host.now("output", "plugin" to key, "since" to 0).fields().all("lines").takeLast(40).joinToString("\n") { it.text("text") } }.getOrDefault("")
                results = results + (key to if (r.trouble == null) r.copy(text = listOf(r.text, out).filter { it.isNotEmpty() }.joinToString("\n")) else r)
            }
            "plugin_watch" -> {
                val r = Running(e.long("id"), e.text("plugin"), e.text("lane"), e.int("seconds"), e.yes("asking"), e.yes("stopping"), e.yes("stuck"))
                if (e.text("kind") == "idle") running.remove(r.id) else running[r.id] = r
            }
        }
    }

    fun nameOf(key: String) = list.firstOrNull { it.key == key }?.name ?: key
    fun stop(id: Long) { safely { host.now("stop", "id" to id) }; running[id]?.let { running[id] = it.copy(stopping = true, asking = false) } }
    fun keepWaiting(id: Long) { safely { host.now("keep", "id" to id) }; running[id]?.let { running[id] = it.copy(asking = false) } }

    private fun safely(f: () -> Unit) { try { f() } catch (e: PluginError) { said = e.message } }
    private fun work(key: String, f: suspend () -> Unit) { if (key in working) return; working = working + key; scope.launch { try { f() } catch (e: PluginError) { said = e.message } finally { working = working - key; load() } } }

    fun refresh() { scope.launch { runCatching { load() } } }
    private suspend fun load() {
        val mine = host.now("list").items().map { it.fields() }.associateBy { it.text("key") }
        val all = host.ask("installed").fields()
        ready = all.yes("python"); trouble = all.text("trouble")
        val there = all.all("plugins").map { p ->
            val own = mine[p.text("key")]
            Entry(p.text("key"), own?.text("id"), true, (own ?: p).text("name").ifEmpty { p.text("key") }, p.text("author"), p.text("version"), p.text("description"), (own ?: p).text("icon"), p.reachKind(own), p.yes("on"), p.yes("loading"), p["broken"]?.toString(), p.trouble(),
                p.all("parts").map { Part(it.text("name"), it.text("kind"), it.yes("used"), it["page"]?.toString()) }, p.sub("reach")?.reach(), own?.yes("draft") == true, own?.int("versions") ?: 0, own?.long("changed") ?: 0, p.text("file"), p.yes("wheel"), p.sub("allowed")?.allowed().orEmpty())
        }
        val rest = mine.filterKeys { k -> there.none { it.key == k } }.values.map { Entry(it.text("key"), it.text("id"), false, it.text("name"), it.text("author"), it.text("version"), it.text("description"), it.text("icon"), it.text("kind"), draft = it.yes("draft"), versions = it.int("versions"), changed = it.long("changed")) }
        list = (there + rest).sortedWith(compareBy<Entry> { it.id == null }.thenByDescending { it.changed }.thenBy { it.name.lowercase() })
        notes = host.now("notes").items().map { it.fields() }.map { Note(it.long("id"), it.text("title"), it.text("text"), it.text("plugin")) }
    }
    private fun Fields.reachKind(own: Fields?): String = own?.text("kind")?.takeIf { it.isNotEmpty() } ?: all("parts").firstOrNull()?.text("kind") ?: sub("reach")?.all("kinds")?.firstOrNull()?.text("id").orEmpty()

    fun noteDone(n: Note) = safely { host.now("note_done", "id" to n.id); notes = notes - n }

    fun turn(e: Entry, on: Boolean) = work(e.key) {
        val done = host.ask(if (on && !e.installed) "install_own" else "turn", "key" to e.key, "id" to (e.id ?: ""), "on" to on).fields()
        load(); if (done.yes("loading")) while (list.any { it.key == e.key && it.loading }) { delay(150); load() }
        now?.trouble?.let { said = null }
    }
    fun use(e: Entry, on: Boolean) = work(e.key) { host.ask("use", "key" to e.key, "on" to on) }
    fun takeBack(e: Entry, a: Allowed) = work(e.key) { if (a.kind == "threading" || a.kind == "full_access") host.ask("allow", "key" to e.key, a.kind to false) else host.ask("allow", "key" to e.key, "kind" to a.kind, "value" to a.value) }
    fun undoRun(e: Entry) = work(e.key) { host.ask("run_undo"); results = results - e.key }
    fun run(e: Entry) = work(e.key) {
        results = results - e.key; host.now("output_clear", "plugin" to e.key)
        host.ask("run", "key" to e.key)
    }
    fun install(path: String, name: String) = work("+") {
        val r = host.ask("install", "path" to path, "name" to name) ?: return@work
        open = r.fields().text("key"); load(); while (list.any { it.key == open && it.loading }) { delay(150); load() }
    }
    fun uninstall(e: Entry) = work(e.key) { if (e.installed) host.ask("remove", "key" to e.key); if (e.id == null) open = null }

    // ---- made here
    fun make(t: Template?) = safely {
        val id = host.now("make", "template" to (t?.id ?: ""), "name" to "", "author" to (list.firstOrNull { it.id != null && it.author.isNotEmpty() }?.author ?: "")).fields().text("id")
        choosing = false; edit(id, id)
    }
    fun edit(id: String, key: String) = safely { maker?.close(); maker = Maker(host, scope, id, key) }
    /** a copy of somebody else's plugin, to look into it and change it */
    fun change(e: Entry) = safely { val id = host.now("import", "path" to e.file, "name" to e.file.substringAfterLast('/')).fields().text("id"); edit(id, id) }
    fun bringIn(path: String, name: String) = safely { val id = host.now("import", "path" to path, "name" to name).fields().text("id"); edit(id, id) }
    fun copy(id: String) = safely { host.now("copy", "id" to id).fields().text("id").let { edit(it, it) } }
    fun delete(e: Entry) = work(e.key) { if (e.installed) host.ask("remove", "key" to e.key); undelete = host.now("delete", "id" to e.id).fields().text("trash"); open = null; maker = null; said = "“${e.name}” was deleted." }
    fun bringBack() { undelete?.let { t -> safely { host.now("undelete", "trash" to t) }; undelete = null; said = null; refresh() } }
    fun heard() { said = null; undelete = null }
    /** the file to hand over; null when it has no name yet */
    fun export(id: String): String? { var f: String? = null; safely { val p = host.shareFile("$id.py"); host.now("export", "id" to id, "path" to p); f = p }; return f }
    fun closeMaker() { maker?.close(); maker = null; refresh() }
    /** back inside these pages; false: leave them */
    fun back(): Boolean { when { maker?.finding != null -> maker?.find(null); maker != null -> closeMaker(); choosing -> choosing = false; open != null -> open = null; else -> return false }; return true }
}
