package org.orcaport.mobile.look

import android.content.Context
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import bench.model.Ask
import bench.model.PrintMachine
import bench.model.PrintOpen
import bench.model.PrintReminder
import bench.model.PrintRow
import bench.model.PrintSum
import bench.model.PrintUsed
import bench.model.Prints
import bench.model.PrintsPart
import bench.model.ShelfField
import bench.model.ShelfFilter
import bench.model.SpoolChoice
import bench.model.SpoolForm
import bench.model.SpoolOpen
import bench.model.SpoolRow
import bench.model.SpoolSlot
import bench.model.Spools
import bench.model.Units
import bench.platform.Lookkit
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.AppState
import org.orcaport.mobile.engine.jobj
import java.io.File
import java.util.Locale

/** What a plate still wants from a spool that has not enough: said before the print. */
class SpoolShort(val slot: Int, val text: String, val tip: String, val others: List<JSONObject>)
class SpoolWarning(val short: List<SpoolShort>, val plate: Int, val anyway: String, val changed: String, /** of a print that waits, which is on no plate */ val of: JSONObject? = null, val go: () -> Unit)

/**
 * "My spools" and "Prints" of this device. The lists live in Rust (lookkit/src/store.rs), which is the only one that writes
 * their files; everybody asks through [ask], also the printers, the queue and Spoolman.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class Shelf(private val app: AppState) {
    private val ctx: Context get() = app.appContext!!
    /** one question after the other, off the screen's thread */
    private val io = Dispatchers.IO.limitedParallelism(1)
    /** goes up with every change, whoever made it */
    var version by mutableStateOf(0); private set
    /** the files were read */
    var ready by mutableStateOf(false); private set
    private val folder: File get() = File(app.engine.dataDir, "shelf")
    private val opened: String? by lazy {
        val seed = java.security.SecureRandom().nextInt(Int.MAX_VALUE)
        val r = Lookkit.stock(jobj("do" to "open", "folder" to folder.path, "seed" to seed).toString())?.let { JSONObject(it) }
        if (r == null) "This part of the program is missing." else r.optString("error").ifEmpty { null }
    }
    /** At the start of the app, so that nobody waits for it later. */
    fun warm() = app.scope.launch { withContext(io) { opened }; ready = true; refresh() }

    // ---- the money of the person: the same on the cost page and here

    private val costPrefs = ctx.getSharedPreferences("cost", Context.MODE_PRIVATE)
    var prices by mutableStateOf(runCatching { JSONObject(costPrefs.getString("prices", "{}")!!) }.getOrDefault(JSONObject())); private set
    fun keepPrices(p: JSONObject) { prices = p; costPrefs.edit().putString("prices", p.toString()).apply() }
    /** language and country of the device, for money and numbers */
    val tag: String get() = listOf("LC_ALL", "LC_MONETARY", "LANG").firstNotNullOfOrNull { n -> System.getenv(n)?.ifEmpty { null } } ?: Locale.getDefault(Locale.Category.FORMAT).toLanguageTag()

    /** how this device writes days and times (days.rs): the names of the months, their order, twelve hours or twenty-four */
    private fun writing(): JSONObject {
        val l = Locale.forLanguageTag((listOf("LC_ALL", "LC_TIME", "LANG").firstNotNullOfOrNull { n -> System.getenv(n)?.ifEmpty { null } }?.substringBefore('.')?.replace('_', '-') ?: Locale.getDefault(Locale.Category.FORMAT).toLanguageTag())); val twelve = !android.text.format.DateFormat.is24HourFormat(ctx)
        written?.let { if (it.first == l to twelve) return it.second }
        // "MMMM d, y", "d. MMMM y", "d 'de' MMMM 'de' y": without the year for days of this year
        val year = runCatching { java.time.format.DateTimeFormatterBuilder.getLocalizedDateTimePattern(java.time.format.FormatStyle.LONG, null, java.time.chrono.IsoChronology.INSTANCE, l) }.getOrDefault("d MMMM y").let { p -> Regex("'([^']*)'|M+|L+|d+|[yu]+").replace(p) { m -> when (m.value[0]) { 'M', 'L' -> "{m}"; 'd' -> "{d}"; 'y', 'u' -> "{y}"; else -> m.groupValues[1] } } }
        val day = if (year.trimStart().startsWith("{y}")) year.substring(minOf(year.indexOf("{m}"), year.indexOf("{d}")).coerceAtLeast(0)) else year.substringBefore("{y}").trimEnd(' ', ',').removeSuffix(" de").removeSuffix(" del").trimEnd()
        val names = List(12) { java.time.Month.of(it + 1).getDisplayName(java.time.format.TextStyle.FULL, l) }
        return jobj("months" to JSONArray(names), "day" to day, "year" to year, "twelve" to twelve, "half" to JSONArray(java.text.DateFormatSymbols.getInstance(l).amPmStrings.toList())).also { written = (l to twelve) to it }
    }
    private var written: Pair<Pair<Locale, Boolean>, JSONObject>? = null

    // ---- asking

    /**
     * One question to stock.rs and its answer; the time, the place and the units are filled in here. Quick enough for the
     * screen's thread once [ready] is true. What it changed is written down behind it.
     */
    fun ask(q: JSONObject): JSONObject {
        opened?.let { return jobj("error" to it) }
        val now = System.currentTimeMillis()
        if (!q.has("now")) q.put("now", now)
        q.put("tz", java.util.TimeZone.getDefault().getOffset(now) / 60000).put("tag", tag).put("inches", Units.inches).put("currency", prices.optString("currency")).put("when", writing())
        val r = Lookkit.stock(q.toString())?.let { JSONObject(it) } ?: jobj("error" to "This part of the program is missing.")
        if (r.optBoolean("save")) { app.scope.launch { version++ }; save() }
        return r
    }
    /** What a printer or Spoolman tells comes from outside: a page that is open right now shows it at once. */
    suspend fun later(q: JSONObject): JSONObject = withContext(io) { ask(q) }.also { if (it.optBoolean("save")) app.scope.launch { refresh() } }
    private fun save() { app.scope.launch { val r = withContext(io) { Lookkit.stock("""{"do":"save"}""")?.let { JSONObject(it) } }; r?.optString("error")?.ifEmpty { null }?.let { say = it } } }

    // ---- the filaments of the project

    /** slots belong to a printer by its model; two of the same model share them */
    val printer: String get() = app.presets.optJSONObject("printer").let { p -> p?.optString("model")?.ifEmpty { null } ?: p?.optString("name").orEmpty() }
    private fun filament(i: Int): JSONObject? = app.presets.optJSONArray("filaments")?.optJSONObject(i)?.let { f -> jobj("slot" to i + 1, "preset" to f.optString("name"), "brand" to f.optString("brand"), "type" to f.optString("type"), "color" to f.optString("color").take(7).let { if (it.equals("#26A69A", true)) "#808080" else it }   /* the engine's teal means that nobody chose a color */, "price" to f.optDouble("price", 0.0), "density" to f.optDouble("density", 0.0).takeIf { it > 0 }, "diameter" to f.optDouble("diameter", 0.0).takeIf { it > 0 }) }
    private fun label(i: Int): String = app.presets.optJSONArray("filaments")?.optJSONObject(i)?.let { f -> presetLabel(f.optString("label")).substringBefore(" @") }.orEmpty()
    /** what hangs where, for the slots of the sidebar and the page */
    private val inSlots: JSONObject? by derivedStateOf {
        version; val n = app.presets.optJSONArray("filaments")?.length() ?: 0
        if (!ready || n == 0) null else { val a = JSONArray(); for (i in 0 until n) filament(i)?.let(a::put); ask(jobj("do" to "slots", "printer" to printer, "filaments" to a)) }
    }
    /** of each material the fullest spool, for "Take ASA" in Easy */
    fun owned(): JSONArray = inSlots?.optJSONArray("owned") ?: JSONArray()
    val hung: List<SpoolSlot> by derivedStateOf {
        val n = app.presets.optJSONArray("filaments")?.length() ?: 0; val r = inSlots
        if (r == null) emptyList() else {
            val s = r.optJSONArray("slots").objects().associateBy { it.optInt("slot") }
            List(n) { i -> val x = s[i + 1]; SpoolSlot(i + 1, label(i), colorOf(app.presets.optJSONArray("filaments")!!.optJSONObject(i)?.optString("color")) ?: androidx.compose.ui.graphics.Color.Gray, x?.text("spool"), x?.optInt("number") ?: 0, x?.optString("text").orEmpty()) }
        }
    }
    /** for the cost page: the price of each spool that hangs, and what is not enough */
    fun forCosts(facts: JSONObject): Pair<JSONObject?, JSONArray?> { version; if (!ready) return null to null; val r = ask(slots(facts)); return r.optJSONObject("prices") to r.optJSONArray("short") }
    private fun slots(facts: JSONObject) = jobj("do" to "slots", "printer" to facts.optJSONObject("printer")?.optString("model").orEmpty().ifEmpty { printer }, "filaments" to facts.optJSONArray("filaments"))

    // ---- before and after a print

    /** what the engine knows about a sliced plate */
    suspend fun facts(plate: Int): JSONObject? = app.sliceResults[plate]?.optJSONObject("cost_facts")
        ?: runCatching { app.engine.obj("cost.facts", jobj("plate" to plate)) }.getOrNull()?.takeIf { (it.optJSONArray("filaments")?.length() ?: 0) > 0 }

    var warning by mutableStateOf<SpoolWarning?>(null)
    /** Goes on at once when every spool that hangs has enough, or none hangs; else it is said first. [anyway], [changed]: the two buttons. */
    fun guard(plate: Int, anyway: String = "Print anyway", changed: String = "Change the spool and print", of: JSONObject? = null, go: () -> Unit) {
        app.scope.launch {
            val f = of ?: facts(plate); val short = if (f == null) emptyList() else later(slots(f)).optJSONArray("short").objects().map { s -> SpoolShort(s.optInt("slot"), s.optString("text"), s.optString("tip"), s.optJSONArray("others").objects()) }
            if (short.isEmpty()) { warning = null; go() } else warning = SpoolWarning(short, plate, anyway, changed, of, go)
        }
    }
    /** another spool of the same filament: nothing about the plate changes */
    fun swap(new: Map<Int, String>) { val w = warning ?: return; warning = null; app.scope.launch { val on = w.of?.optJSONObject("printer")?.optString("model").orEmpty().ifEmpty { printer }; for ((slot, id) in new) later(jobj("do" to "hang", "printer" to on, "slot" to slot, "id" to id)); refresh(); guard(w.plate, w.anyway, w.changed, w.of, w.go) } }

    /** After arranging: when the person wants it, all of a plate goes to where it was printed on least. [plate] -1: all of them. */
    fun spare(plate: Int) = app.scope.launch {
        if (runCatching { app.engine.obj("arrange.options") }.getOrNull()?.optBoolean("spare") != true) return@launch
        val plates = if (plate >= 0) listOf(plate) else List(app.project.optJSONArray("plates")?.length() ?: 1) { it }
        for (n in plates) runCatching {
            val f = app.engine.obj("print.facts", jobj("plate" to n)); val r = later(jobj("do" to "spare", "printer" to printer, "facts" to f)); if (!r.has("dx")) return@runCatching
            app.project = app.engine.obj("arrange.shift", jobj("plate" to n, "dx" to r.optDouble("dx"), "dy" to r.optDouble("dy"))); app.redraw()
        }
    }

    // ---- the page "My spools"

    private var list by mutableStateOf(JSONObject()); private var detail by mutableStateOf<JSONObject?>(null)
    private var filter by mutableStateOf("all"); private var search by mutableStateOf(""); private var sort by mutableStateOf("number"); private var count by mutableStateOf(200)
    var openId by mutableStateOf<String?>(null); private set
    private var form by mutableStateOf<SpoolForm?>(null); private var limits by mutableStateOf(false)
    var say by mutableStateOf<String?>(null)
    private var last: Job? = null
    fun refresh() {
        if (onPrints) return refreshPrints()
        last?.cancel(); last = app.scope.launch {
            val id = openId; val (l, d) = withContext(io) { ask(jobj("do" to "spools", "filter" to filter, "search" to search, "sort" to sort, "count" to count)) to id?.let { ask(jobj("do" to "spool", "id" to it)) } }
            list = l; detail = d?.takeIf { it.has("row") }?.put("id", id); if (d != null && !d.has("row")) openId = null
            l.optString("note").ifEmpty { null }?.let { say = it }; l.optString("error").ifEmpty { null }?.let { say = it }
            // the last spool of a filter went away with a change
            if (l.optInt("total") == 0 && filter != "all" && l.optJSONArray("filters").objects().none { it.optString("id") == filter }) { filter = "all"; refresh() }
        }
    }
    val spools: Spools by derivedStateOf {
        val l = list
        Spools(l.optJSONArray("rows").objects().map(::row), l.optInt("total"), l.optJSONArray("filters").objects().map { ShelfFilter(it.optString("id"), it.optString("name"), it.optInt("count")) }, l.optString("sum"), l.optString("none"), l.text("undo"), l.optBoolean("newer"),
            filter = filter, search = search, sort = sort, say = say, chosen = hung, printer = printer, form = form, scan = app.scan.reader != null, limits = if (limits) l.optJSONArray("lows").objects().map(::field) else null,
            open = detail?.takeIf { it.optString("id") == openId }?.let { d -> SpoolOpen(row(d.getJSONObject("row")), d.optString("others"), field(d.getJSONObject("weigh")), d.optJSONObject("usual")?.let { u -> u.optString("text") to u.optJSONArray("list").objects().map { it.optString("grams") to it.optString("name") } }, d.optJSONObject("price")?.let(::field), d.text("from"),
                d.optJSONArray("fields").let { a -> List(a?.length() ?: 0) { i -> val g = a!!.getJSONArray(i); g.getString(0) to g.optJSONArray(1).objects().map(::field) } }, d.optJSONArray("prints").let { a -> List(a?.length() ?: 0) { i -> val p = a!!.getJSONArray(i); List(p.length()) { p.optString(it) } } },
                put = app.filling.takeIf { it.printers.isNotEmpty() && !d.getJSONObject("row").optBoolean("gone") }?.let { f -> f.placeOf(openId.orEmpty())?.let { (on, s) -> "Slot ${s.optString("label")}, ${app.printers.nameOf(on)}" }.orEmpty() }) })
    }
    // ---- the page "Prints"

    private var pList by mutableStateOf(JSONObject()); private var pDetail by mutableStateOf<JSONObject?>(null); private var pMore by mutableStateOf(JSONObject())
    private var pFilter by mutableStateOf("all"); private var pSearch by mutableStateOf(""); private var pCount by mutableStateOf(100); private var pPart by mutableStateOf(PrintsPart.List); private var pBy by mutableStateOf("month")
    var openPrint by mutableStateOf<String?>(null); private set
    private val onPrints get() = app.look?.page == bench.model.Page.Prints
    private fun refreshPrints() {
        last?.cancel(); last = app.scope.launch {
            val id = openPrint; val (l, d) = withContext(io) { ask(jobj("do" to "prints", "filter" to pFilter, "search" to pSearch, "count" to pCount)) to id?.let { ask(jobj("do" to "print", "id" to it)) } }
            val more = when (pPart) { PrintsPart.List -> JSONObject(); PrintsPart.Sums -> later(jobj("do" to "sums", "by" to pBy)); PrintsPart.Printers -> later(jobj("do" to "machines", "printer" to printer)) }
            pList = l; pMore = more; pDetail = d?.takeIf { it.has("row") }?.put("id", id); if (d != null && !d.has("row")) openPrint = null
            (l.text("note") ?: l.text("error"))?.let { say = it }
        }
    }
    val prints: Prints by derivedStateOf {
        val l = pList; val m = pMore
        Prints(l.optJSONArray("rows").objects().map(::printRow), l.optInt("total"), l.optJSONArray("filters").objects().map { ShelfFilter(it.optString("id"), it.optString("name"), it.optInt("count")) }, l.optString("none"), l.text("undo"), l.optBoolean("newer"),
            l.optJSONArray("due").objects().map { Triple(it.optString("id"), it.optString("text"), it.optString("about")) }, pFilter, pSearch, pPart, pBy,
            if (pPart == PrintsPart.Sums) m.optJSONArray("rows").objects().map { PrintSum(it.optString("id"), it.optString("name"), it.optString("about"), it.optString("hours"), it.optString("grams"), it.optString("cost")) } else emptyList(),
            if (pPart == PrintsPart.Printers) m.optJSONArray("rows").objects().map { x -> PrintMachine(x.optString("name"), x.optString("hours"), x.optJSONArray("nozzles").objects().map { it.optString("size") to it.optString("text") }, x.optJSONArray("reminders").objects().map { r -> PrintReminder(r.optString("id"), r.optString("text"), field(r.getJSONObject("hours")), r.optBoolean("due"), r.optString("about"), r.optDouble("share", 0.0).toInt().coerceIn(0, 100)) }) } else emptyList(),
            pairs(m.optJSONArray("ideas")).map { it.first to (it.second.toIntOrNull() ?: 200) },
            pDetail?.takeIf { it.optString("id") == openPrint }?.let { d -> PrintOpen(printRow(d.getJSONObject("row")), d.optJSONArray("facts").let { a -> List(a?.length() ?: 0) { i -> val p = a!!.getJSONArray(i); List(p.length()) { p.optString(it) } } },
                d.optJSONArray("used").objects().map { PrintUsed(it.optInt("slot"), it.optString("name"), colorOf(it.optString("color")) ?: androidx.compose.ui.graphics.Color.Gray, it.optString("grams"), it.optString("from"), it.text("spool")) }, d.optDouble("part", 50.0).toInt(), d.optString("reason"), pairs(d.optJSONArray("reasons")), field(d.getJSONObject("note")), d.optString("project").isNotEmpty()) }, say)
    }
    private fun pairs(a: JSONArray?) = List(a?.length() ?: 0) { i -> val p = a!!.getJSONArray(i); p.optString(0) to p.optString(1) }
    private fun printRow(j: JSONObject) = PrintRow(j.optString("id"), j.optString("title"), j.optString("day"), j.optString("about"), j.optString("grams"), j.text("cost"), j.optString("state"), j.optString("word"), j.optString("tone"), j.optString("pieces"), j.text("reason"), j.optJSONArray("colors").let { a -> List(a?.length() ?: 0) { colorOf(a!!.optString(it)) ?: androidx.compose.ui.graphics.Color.Gray } }, j.optBoolean("picture"))
    fun picture(id: String) = File(folder, "$id.png")

    /**
     * Writes a print down when it starts, or when its file is saved; its id, or nothing when the plate is not sliced. [how]: sent, station, queue,
     * file or card. [job]: the printer's or the queue's own mark; the same one never makes two prints. Cost and spools are as they are now.
     */
    suspend fun started(plate: Int, how: String, name: String, job: String = "", state: String = "unknown", ownPrinter: String = "", reportedBy: String = ""): String? {
        val q = sheet(plate, name) ?: return null
        q.getJSONObject("print").put("how", how).put("job", job).put("state", state).put("own_printer", ownPrinter).put("reported_by", reportedBy)
        val id = later(q).optString("id").ifEmpty { null }; val shot = q.optString("shot")
        if (shot.isNotEmpty()) { if (id == null) withContext(io) { File(shot).delete() } else picture(id, shot) }
        return id
    }

    /**
     * The question "start" for a sliced plate, without who prints it and when: a print that waits is written down much later, when another plate
     * is in front of us. "shot": its picture, until the print has a number ([picture]).
     */
    /** What lies on a sliced plate, as a picture that is not kept. */
    suspend fun look(plate: Int): androidx.compose.ui.graphics.ImageBitmap? {
        val shot = File(folder, "look-${System.nanoTime()}.png")
        val there = runCatching { app.engine.obj("print.facts", jobj("plate" to plate, "picture" to shot.path)).optBoolean("picture") }.getOrDefault(false)
        return withContext(io) { (if (there) runCatching { android.graphics.BitmapFactory.decodeFile(shot.path)?.asImageBitmap() }.getOrNull() else null).also { shot.delete() } }
    }
    suspend fun sheet(plate: Int, name: String): JSONObject? {
        val f = facts(plate) ?: return null
        val shot = File(folder, "new-${System.nanoTime()}.png"); val p = runCatching { app.engine.obj("print.facts", jobj("plate" to plate, "picture" to shot.path)) }.getOrDefault(JSONObject())
        val q = sheetOf(f, title(plate) ?: name)
        q.getJSONObject("print").put("project", app.projectUri?.takeIf { app.lasting(it) }?.toString().orEmpty()).put("plate", plate + 1).put("parts", f.optJSONArray("objects")?.length() ?: 0).put("spots", p.optJSONArray("spots")).put("picture", p.optBoolean("picture"))
            .put("nozzle", app.presets.optJSONObject("printer")?.optDouble("nozzle_diameter", 0.0)?.takeIf { it > 0 }?.toString()?.removeSuffix(".0") ?: "")
        return if (p.optBoolean("picture")) q.put("shot", shot.path) else q
    }
    /** The same from the facts alone; cost and spools are as they are now. */
    suspend fun sheetOf(f: JSONObject, name: String): JSONObject {
        val hung = later(slots(f)).optJSONObject("prices")
        val cost = Lookkit.ask("cost", jobj("facts" to f, "hung" to hung, "prices" to prices, "tag" to tag).toString())?.let { JSONObject(it) } ?: JSONObject()
        val known = cost.optDouble("number", 0.0); val open = cost.optString("missing").isNotEmpty()
        return jobj("do" to "start", "filaments" to f.optJSONArray("filaments"), "print" to jobj("name" to name.removeSuffix(".gcode").removeSuffix(".3mf").removeSuffix(".gcode"),
            "printer" to (f.optJSONObject("printer")?.optString("model").orEmpty().ifEmpty { printer }), "time" to f.optDouble("time", 0.0), "cost" to known.takeIf { it > 0 || !open }, "currency" to cost.optString("currency"), "cost_open" to open))
    }
    /** The spool that hangs for a filament (slot, from 1) of this plate: `{name, spoolman}`; "spoolman" is missing when Spoolman does not know it. */
    suspend fun hangs(f: JSONObject, slot: Int): JSONObject? = later(slots(f)).optJSONArray("slots").objects().firstOrNull { it.optInt("slot") == slot && !it.isNull("spool") }?.let { jobj("name" to it.optString("title"), "spoolman" to it.opt("spoolman")) }
    /** The picture of a sheet belongs to this print now. */
    suspend fun picture(id: String, shot: String) = withContext(io) { runCatching { val f = File(shot); if (f.exists() && !picture(id).exists()) f.renameTo(picture(id)); f.delete(); folder.listFiles { x -> x.name.endsWith(".png") }?.sortedBy { it.lastModified() }?.dropLast(500)?.forEach { it.delete() } }; Unit }
    /** what people know it by: the project, and which plate of it when there are several; the name of a file has filament and time in it */
    private fun title(plate: Int): String? = app.project.optString("project").removeSuffix(".3mf").trim().ifEmpty { null }?.let { if (app.platesInUse() > 1) "$it, plate ${plate + 1}" else it }
    /** a file that was saved: again on the same day it is the same print */
    fun saved(plate: Int, how: String, name: String) = app.scope.launch { val f = facts(plate) ?: return@launch; started(plate, how, title(plate) ?: name, "$how-${java.text.SimpleDateFormat("yyyyMMdd", Locale.ROOT).format(java.util.Date())}-${Integer.toHexString(f.toString().hashCode())}") }

    private fun again(id: String) {
        val d = pDetail ?: return; val uri = runCatching { android.net.Uri.parse(d.optString("project")) }.getOrNull() ?: return
        app.scope.launch {
            val there = withContext(Dispatchers.IO) { runCatching { ctx.contentResolver.openInputStream(uri)?.use { it.read() >= 0 } }.getOrNull() == true }
            if (!there) { say = "The project is not there any more, or this app may not open it now. Open it from the File menu."; return@launch }
            app.look?.let { if (it.page == bench.model.Page.Prints) { openPrint = null; it.back() } }; app.tab = org.orcaport.mobile.MainTab.Prepare; app.importUris(ctx, listOf(uri), newProject = true)
        }
    }
    private fun row(j: JSONObject) = SpoolRow(j.optString("id"), j.optInt("number"), j.optString("title"), j.optString("about"), colorOf(j.optString("color")) ?: androidx.compose.ui.graphics.Color.Gray, (if (j.optBoolean("about_left")) "about " else "") + j.optString("left"), j.optString("of"), j.optDouble("share", 0.0).toInt().coerceIn(0, 100), j.optBoolean("low"), j.optBoolean("gone"), j.text("place"), j.optString("note"))
    private fun field(j: JSONObject) = ShelfField(j.optString("id"), j.optString("label"), j.optString("value"), j.optString("unit"), j.optString("kind"), j.optString("hint"))

    /** a change that the person made: what comes of it is said when it went wrong, or when the answer has a sentence */
    private fun change(q: JSONObject, then: (JSONObject) -> Unit = {}) = app.scope.launch { val r = later(q); say = r.optString("error").ifEmpty { r.optString("text") }.ifEmpty { null }; then(r); refresh() }

    /** the page is left or Back is pressed; true: something of it was closed first */
    fun back(onePane: Boolean): Boolean { when { onPrints && onePane && openPrint != null -> openPrint = null; onPrints -> { say = null; return false } form != null -> form = null; limits -> limits = false; onePane && openId != null -> openId = null; else -> { say = null; return false } }; return true }

    fun act(what: String, id: String, text: String) {
        if (onPrints) when (what) {
            "open" -> { openPrint = id; say = null; refresh(); return } "search" -> { pSearch = text; pCount = 100; refresh(); return } "more" -> { pCount += 200; refresh(); return }
            "filter" -> { pFilter = text; pCount = 100; pPart = PrintsPart.List; refresh(); return }
            "part" -> { pPart = PrintsPart.valueOf(text); say = null; refresh(); return } "by" -> { pBy = text; refresh(); return }
            "state" -> { if (text == "failed") openPrint = id; change(jobj("do" to "state", "id" to id, "state" to text)); return }   // why it failed is asked right there
            "reason" -> { change(jobj("do" to "state", "id" to id, "state" to "failed", "reason" to text)); return }
            "part_of" -> { change(jobj("do" to "state", "id" to id, "state" to (pDetail?.optJSONObject("row")?.optString("state") ?: "failed"), "part" to (text.toIntOrNull() ?: 50) / 100.0, "reason" to pDetail?.optString("reason"))); return }
            "print_choose" -> { val f = pDetail?.optJSONArray("used").objects().firstOrNull { "${it.optInt("slot")}" == text } ?: return; app.scope.launch { val l = later(jobj("do" to "choices", "filament" to f.optJSONObject("filament"))).optJSONArray("list").objects().map { SpoolChoice(row(it), it.optBoolean("fits"), true) }; app.look?.ask(Ask.PickSpool(f.optInt("slot"), f.optString("name"), f.text("spool"), l, id)) }; return }
            "print_spool" -> { change(jobj("do" to "print_spool", "id" to id.substringBefore(':'), "slot" to id.substringAfter(':').toIntOrNull(), "spool" to text)); return }
            "again" -> { again(id); return }
            "print_delete" -> { change(jobj("do" to what, "id" to id)) { if (it.optBoolean("ok")) { openPrint = null; say = "The print is deleted from the list." } }; return }
            "prints_delete" -> { change(jobj("do" to what)) { if (it.optBoolean("ok")) { openPrint = null; say = "All prints are deleted from the list. This can be taken back until the next change." } }; return }
            "prints_csv" -> { app.scope.launch { val r = later(jobj("do" to what)); if (r.has("text")) app.saveText(r.optString("file"), r.optString("text")) else say = r.optString("error") }; return }
            "remind" -> { change(jobj("do" to what, "printer" to id, "hours" to text.substringBefore(' '), "text" to text.substringAfter(' '))); return }
            "remind_done", "remind_delete" -> { change(jobj("do" to what, "id" to id)); return } "nozzle_new" -> { change(jobj("do" to what, "printer" to id, "nozzle" to text)); return }
        }
        when (what) {
            "open" -> { openId = id; say = null; refresh() }
            "show" -> { openId = id.ifEmpty { null }; form = null; limits = false; say = null; filter = "all"; search = ""; refresh(); app.look?.page(bench.model.Page.Spools) }
            "close" -> openId = null
            "search" -> { search = text; count = 200; refresh() } "filter" -> { filter = text; count = 200; refresh() } "sort" -> { sort = text; refresh() } "more" -> { count += 200; refresh() }
            "heard" -> say = null
            "put" -> app.filling.atSpool(id)
            "scan" -> app.scan.begin { act("show", it.optString("id"), "") }
            "spoolman" -> app.spoolman.shown = true
            "limits" -> limits = true; "limits-close" -> { limits = false; refresh() }
            "new" -> new(id.toIntOrNull() ?: 0, text == "here"); "form-close" -> form = null
            "copy" -> change(jobj("do" to "copy", "id" to id, "count" to (text.toIntOrNull() ?: 1))) { r -> r.optJSONArray("ids")?.let { say = if (it.length() == 1) "One more added." else "${it.length()} more added." } }
            "today" -> change(jobj("do" to "today", "id" to id, "what" to text))
            "gone" -> change(jobj("do" to "gone", "id" to id, "on" to (text == "1")))
            "delete" -> change(jobj("do" to "delete", "id" to id)) { if (it.optBoolean("ok")) { openId = null; say = "The spool is deleted." } }
            "undo" -> change(jobj("do" to "undo"))
            "hang" -> hang(text.toIntOrNull() ?: 0, id)
            "choose" -> choose(text.ifEmpty { id }.toIntOrNull() ?: 1)
            "csv", "backup" -> app.scope.launch { val r = later(jobj("do" to what)); if (r.has("text")) app.saveText(r.optString("file"), r.optString("text")) else say = r.optString("error") }
            "import" -> app.openDocument(arrayOf("*/*")) { uri -> app.scope.launch {
                val t = withContext(Dispatchers.IO) { runCatching { ctx.contentResolver.openInputStream(uri)?.use { s -> val b = s.readNBytes(60_000_001); if (b.size > 60_000_000) null else b.toString(Charsets.UTF_8) } }.getOrNull() }
                if (t == null) say = "This file cannot be read." else change(jobj("do" to "import", "text" to t))
            } }
        }
    }
    /** "Add": the short form, filled in with what is known of the filament */
    private fun new(slot: Int, here: Boolean) = app.scope.launch {
        val f = filament(slot - 1) ?: JSONObject(); val r = later(jobj("do" to "new", "filament" to f, "prices" to prices)); r.optString("error").ifEmpty { null }?.let { say = it; return@launch }
        form = SpoolForm(if (f.has("slot")) slot else 0, r.optString("title"), r.optString("color"), field(r.getJSONObject("price")), field(r.getJSONObject("full")), r.optJSONArray("weights").objects().map { it.optString("value") to it.optString("name") }, here || hung.getOrNull(slot - 1)?.spool == null)
        if (app.look?.page != bench.model.Page.Spools) app.look?.page(bench.model.Page.Spools)
    }
    fun add(color: String, price: String, full: String, count: Int, hang: Boolean): Pair<String, String>? {
        val f = form ?: return null; val r = ask(jobj("do" to "add", "filament" to (filament(f.slot - 1) ?: JSONObject()), "color" to color, "price" to price, "full" to full, "count" to count))
        r.optString("error").ifEmpty { null }?.let { return r.optString("field").ifEmpty { "color" } to it }
        val id = r.optJSONArray("ids")?.optString(0).orEmpty(); form = null; filter = "all"; search = ""; say = if (count == 1) "The spool is added." else "$count spools are added."
        // in two columns the new one is open beside the list; a phone goes back to the list
        if (app.look?.wide == true || f.slot == 0) openId = id
        if (hang) hang(f.slot, id, ownColor = true) else refresh(); return null
    }
    fun set(field: String, text: String): String? {
        val r = ask(if (field == "note") jobj("do" to "print_set", "id" to openPrint, "field" to field, "text" to text) else jobj("do" to if (field.endsWith(":hours")) "remind_set" else "set", "field" to field, "text" to text)); refresh(); return r.optString("error").ifEmpty { null } }

    /** Puts a spool into a slot; the filament of the project follows it, so that what is sliced is what hangs there. */
    private fun hang(slot: Int, id: String, ownColor: Boolean = false) = app.scope.launch {
        val at = if (slot > 0) slot else hung.firstOrNull { it.spool == id }?.slot
        if (at == null) { later(jobj("do" to "hang", "printer" to "", "slot" to 0, "id" to id)); refresh(); return@launch }
        val r = later(jobj("do" to "hang", "printer" to printer, "slot" to at, "id" to if (slot > 0) id else "")); refresh(); r.optString("error").ifEmpty { null }?.let { say = it; return@launch }
        if (slot <= 0) return@launch
        val f = app.presets.optJSONArray("filaments")?.optJSONObject(at - 1) ?: return@launch; val preset = r.optString("preset"); val color = r.optString("color"); var said: String? = null
        if (!ownColor && preset.isNotEmpty() && preset != "null" && preset != f.optString("name")) {
            val fits = runCatching { app.engine.call("presets.list", jobj("type" to "filament", "all" to false)) as? JSONArray }.getOrNull().objects().any { it.optString("name") == preset && it.optBoolean("compatible", true) }
            if (fits) { runCatching { app.look?.withProfile { (app.engine.call("presets.select", jobj("type" to "filament", "name" to preset, "slot" to at - 1)) as? JSONObject)?.let { app.presets = it } } }; said = "Filament $at is now ${preset.substringBefore(" @")}." }
        }
        val now = app.presets.optJSONArray("filaments")?.optJSONObject(at - 1)?.optString("color").orEmpty()
        if (color.isNotEmpty() && color != "null" && !now.take(7).equals(color, true)) app.call("presets.filament_color", jobj("slot" to at - 1, "color" to color)) { if (it is JSONObject) app.presets = it }
        if (said != null) say = said
    }
    /** "Which spool hangs here?" for a filament slot, counted from 1 */
    fun choose(slot: Int) = app.scope.launch {
        val f = filament(slot - 1) ?: return@launch
        app.sliceResults[app.project.optInt("current_plate")]?.optJSONObject("cost_facts")?.optJSONArray("filaments").objects().firstOrNull { it.optInt("slot") == slot }?.let { f.put("grams", it.optDouble("grams")) }
        val l = later(jobj("do" to "choices", "filament" to f)).optJSONArray("list").objects().map { SpoolChoice(row(it), it.optBoolean("fits"), it.optBoolean("enough", true)) }
        app.look?.run { if (page != bench.model.Page.Path) back(); ask(Ask.PickSpool(slot, label(slot - 1), hung.getOrNull(slot - 1)?.spool, l)) }
    }
    private fun JSONObject.text(k: String) = if (isNull(k)) null else optString(k)
}
