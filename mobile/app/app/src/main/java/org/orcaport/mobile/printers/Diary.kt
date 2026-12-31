package org.orcaport.mobile.printers

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.engine.Engine
import org.orcaport.mobile.engine.jobj

/** Where prints are written down: "Prints" of this device. */
interface PrintBook {
    /** one question to lookkit/src/stock.rs */
    suspend fun ask(q: JSONObject): JSONObject
    /** The question "start" for a print that has no sheet of its own: only what stands in its file is known. */
    suspend fun sheet(name: String, facts: JSONObject): JSONObject
    /** The picture that was made together with a sheet belongs to this print now. */
    suspend fun picture(print: String, file: String)
}

/** What a print file says about itself, or the engine about a plate, in the words of "My spools" and of the costs. */
internal fun plateFacts(f: JSONObject): JSONObject {
    val filaments = JSONArray()
    f.optJSONArray("filaments").objects().forEachIndexed { i, x ->
        if (x.optDouble("grams", 0.0) > 0) filaments.put(jobj("slot" to i + 1, "preset" to x.optString("preset"), "brand" to x.optString("brand"), "type" to x.optString("material"), "color" to x.optString("color"), "grams" to x.optDouble("grams", 0.0)))
    }
    return jobj("filaments" to filaments, "printer" to jobj("model" to f.optString("model")), "time" to f.optDouble("seconds", 0.0))
}

/**
 * Every print that starts from here comes into "Prints", once, whoever sent it and whether anybody looks: the Rust side
 * keeps a list of its own (src/printers/src/journal.rs) until it hears that it was written down here.
 */
class Diary(private val engine: Engine, private val scope: CoroutineScope, private val printers: Printers, private val book: PrintBook) {
    private val news = Channel<JSONObject>(Channel.UNLIMITED)

    /** Once, when "Prints" can be asked: also what happened while the program was closed, or without a screen. */
    fun begin() = scope.launch {
        launch { for (n in news) runCatching { take(n) } }
        ((runCatching { engine.pure("printers.journal") }.getOrNull()) as? JSONArray).objects().forEach { news.send(it) }
    }

    /** True if the event was one of ours. */
    fun onEvent(kind: String, data: JSONObject): Boolean { if (kind != "print") return false; news.trySend(data); return true }

    private suspend fun take(p: JSONObject) {
        val name = p.optString("name"); val id = p.optString("printer"); val state = p.optString("state")
        val own = printers.known.find { it.optString("id") == id }?.let { title(printers, it) }.orEmpty()
        // the sheet was made with the sliced plate in front of us; what a web page has sent has none
        val sheet = p.optJSONObject("about")?.optJSONObject("sheet") ?: p.optJSONObject("facts").let { f ->
            book.sheet(name, plateFacts(f ?: JSONObject())).also { q -> q.optJSONObject("print")?.put("nozzle", f?.optString("nozzle").orEmpty())?.put("parts", f?.optInt("parts") ?: 0) }
        }
        sheet.optJSONObject("print")?.put("at", p.optLong("at"))?.put("how", p.optString("how"))?.put("job", p.optString("mark"))?.put("state", "printing")
            ?.put("own_printer", own)?.put("reported_by", p.optString("reported_by").takeIf { !p.isNull("reported_by") }.orEmpty())
        // the same mark is the same print, so this only gives its number when it is known
        val print = book.ask(sheet.put("do", "start")).optString("id").ifEmpty { return }
        sheet.optString("shot").ifEmpty { null }?.let { book.picture(print, it) }
        for (s in p.optJSONArray("skipped").objects()) book.ask(jobj("do" to "skip", "id" to print, "names" to JSONArray(listOf(s.optString("name"))), "at" to s.optLong("at"), "part" to s.opt("part")))
        if (state != "printing") book.ask(jobj("do" to "state", "id" to print, "state" to state, "part" to p.opt("part"), "by" to "printer"))
        engine.pure("printers.journal_told", jobj("mark" to p.optString("mark"), "change" to p.optLong("change")))
    }
}
