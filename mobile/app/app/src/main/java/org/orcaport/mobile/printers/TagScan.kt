package org.orcaport.mobile.printers

import android.util.Base64
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import bench.parts.Hang
import bench.parts.SlotDisc
import kotlinx.coroutines.launch
import org.json.JSONObject
import org.orcaport.mobile.AppState
import org.orcaport.mobile.engine.jobj
import org.orcaport.mobile.ui.tr

/** What a phone got from a tag. [uid]: the number of the chip, which every tag shows. [message]: what it says in the common form (NDEF); [memory]: or the bytes in it. */
class TagSeen(val uid: String, val message: ByteArray? = null, val memory: ByteArray? = null)

/** The part of the phone that reads tags; none on a computer. */
interface TagReader {
    /** it is switched on in the settings of the phone */
    val on: Boolean
    /** [found] comes on a thread of its own, once for each tag that is held against the phone */
    fun start(found: (TagSeen) -> Unit)
    fun stop()
    fun settings()
}

/**
 * "Scan the spool": a tag is read once, and from then on its number says which spool it is. The open formats fill in brand, material, color and weight; a
 * tag that its maker has locked is only known by its number. Everything stays on this device.
 */
class TagScan(private val app: AppState) {
    val reader: TagReader? get() = app.tags
    var open by mutableStateOf(false); private set
    /** the tag that is asked about, and what stands on it: `printers.tag` */
    var seen by mutableStateOf<TagSeen?>(null); private set
    var tag by mutableStateOf<JSONObject?>(null); private set
    /** `printers.setting_for`: our own filament setting for it */
    var setting by mutableStateOf<JSONObject?>(null); private set
    /** spools at home it could be */
    var like by mutableStateOf<List<JSONObject>>(emptyList()); private set
    var wrong by mutableStateOf<String?>(null); private set
    private var then: (JSONObject) -> Unit = {}

    fun begin(then: (JSONObject) -> Unit) { clear(); this.then = then; open = true }
    fun close() { open = false; clear() }
    fun toSpools() { close(); app.filling.toSpools() }
    private fun clear() { seen = null; tag = null; setting = null; like = emptyList(); wrong = null }
    private fun ready(row: JSONObject) { close(); then(row) }

    fun take(s: TagSeen) = app.scope.launch {
        if (!open || seen != null) return@launch
        seen = s
        app.shelf.later(jobj("do" to "tag", "uid" to s.uid)).optJSONObject("spool")?.let { ready(it); return@launch }
        val text = { b: ByteArray? -> b?.let { Base64.encodeToString(it, Base64.NO_WRAP) } }
        val t = runCatching { app.engine.pure("printers.tag", jobj("message" to text(s.message), "memory" to text(s.memory))) as? JSONObject }.getOrNull()?.takeIf { it.has("format") }
        val m = t?.optString("material").orEmpty()
        setting = t?.let { runCatching { app.engine.obj("printers.setting_for", jobj("brand" to it.optString("brand"), "name" to it.optString("name"), "material" to m)) }.getOrNull() }?.takeIf { it.has("preset") }
        val list = app.shelf.later(jobj("do" to "choices", "filament" to jobj("preset" to setting?.optString("preset").orEmpty(), "brand" to t?.optString("brand").orEmpty(), "type" to m, "color" to t?.optJSONArray("colors").strings().firstOrNull().orEmpty()))).optJSONArray("list").objects()
        like = if (t == null) list else list.filter { it.optString("kind").equals(m, true) && (t.optString("brand").isEmpty() || it.optString("brand").equals(t.optString("brand"), true)) }.take(4)
        tag = t ?: JSONObject()
    }

    /** it is this one: the tag belongs to it from now on */
    fun isSpool(row: JSONObject) = app.scope.launch {
        val r = app.shelf.later(jobj("do" to "tag_set", "uid" to seen?.uid, "id" to row.optString("id")))
        r.optString("error").ifEmpty { null }?.let { wrong = it } ?: ready(row)
    }

    /** a spool that was not at home yet, as the tag describes it */
    fun isNew() = app.scope.launch {
        val t = tag ?: return@launch; val s = setting
        val f = jobj("preset" to s?.optString("preset").orEmpty(), "brand" to t.optString("brand"), "type" to t.optString("material"), "color" to t.optJSONArray("colors").strings().firstOrNull().orEmpty(),
            "density" to t.number("density"), "diameter" to t.number("diameter"), "full" to (t.number("full") ?: 1000.0))
        val r = app.shelf.later(jobj("do" to "add", "filament" to f, "count" to 1)); val id = r.optJSONArray("ids").strings().firstOrNull()
        if (id == null) { wrong = r.optString("error"); return@launch }
        // the setting may only be the nearest one; the spool is called what the tag says
        t.optString("name").ifEmpty { null }?.takeIf { s?.optBoolean("exact") != true }?.let { app.shelf.later(jobj("do" to "set", "field" to "$id:name", "text" to it.removePrefix(t.optString("brand")).trim())) }
        t.number("left")?.let { app.shelf.later(jobj("do" to "set", "field" to "$id:left", "text" to Math.round(it).toString())) }
        t.number("empty")?.let { app.shelf.later(jobj("do" to "set", "field" to "$id:empty", "text" to Math.round(it).toString())) }
        app.shelf.later(jobj("do" to "tag_set", "uid" to seen?.uid, "id" to id))
        app.shelf.later(jobj("do" to "spool", "id" to id)).optJSONObject("row")?.let(::ready)
    }
    private fun JSONObject.number(key: String): Double? = if (isNull(key)) null else optDouble(key).takeIf { !it.isNaN() }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun TagScanDialog(app: AppState) {
    val t = app.scan; val reader = t.reader
    if (!t.open || reader == null) return
    DisposableEffect(reader) { reader.start { seen -> t.take(seen) }; onDispose { reader.stop() } }
    val tag = t.tag; val says = tag?.has("format") == true
    Sheet(tr(when { tag == null -> "Scan the spool"; says -> "Is this right?"; else -> "Which spool is this?" }), t::close, {
        TextButton(t::close) { Text(tr("Cancel")) }
        if (tag == null && !reader.on) Button(reader::settings) { Text(tr("Switch NFC on")) }
        if (says) Button({ t.isNew() }) { Text(tr("Yes, add this spool")) }
    }) {
        t.wrong?.let { Text(tr(it), color = MaterialTheme.colorScheme.error) }
        if (tag == null) {
            if (!reader.on) Text(tr("NFC is switched off on this phone."))
            else { Text(tr("Hold the tag of the spool against the back of the phone until it beeps.")); Text(tr("It is read once. After that OneSlicer knows the spool by its tag. Nothing is sent."), style = MaterialTheme.typography.bodySmall, color = soft)
                Text(tr("New: not tried with a real phone and a real tag yet."), style = MaterialTheme.typography.bodySmall, color = soft) }
            return@Sheet
        }
        if (says) {
            val colors = tag.optJSONArray("colors").strings().mapNotNull { org.orcaport.mobile.look.colorOf(it) }
            Row(verticalAlignment = Alignment.CenterVertically) {
                SlotDisc(colors, 1f, Hang.Loaded, 48.dp)
                Column(Modifier.padding(start = 12.dp)) {
                    Text(listOf(tag.optString("brand"), tag.optString("name")).filter { it.isNotEmpty() }.joinToString(" ").ifEmpty { tag.optString("material") }, style = MaterialTheme.typography.titleMedium)
                    val temps = tag.optJSONArray("temps")?.let { "${it.optInt(0)}–${it.optInt(1)} °C" }; val left = (if (tag.isNull("left")) null else tag.optDouble("left")) ?: if (tag.isNull("full")) null else tag.optDouble("full")
                    Text(listOfNotNull(tag.optString("material"), temps, left?.let { "${Math.round(it)} g" }).filter { it.isNotEmpty() }.joinToString(", "), color = soft)
                    Text(tr("From its tag: %s").replace("%s", tag.optString("format")), style = MaterialTheme.typography.bodySmall, color = soft)
                }
            }
            val preset = t.setting?.optString("preset")?.substringBefore(" @")
            Text(tr(if (preset == null) "There is no filament setting for this material yet." else if (t.setting?.optBoolean("exact") == true) "OneSlicer slices it with the setting %s." else "OneSlicer has no setting of this name. The nearest is %s.").replace("%s", preset.orEmpty()))
            if (t.like.isNotEmpty()) Text(tr("Or is it one of the spools you have already?"), style = MaterialTheme.typography.labelLarge)
        } else {
            Text(tr("This tag can't be read: its maker has locked it, or nothing is known about it. Choose the spool once. After that OneSlicer knows it by the number of the tag."), color = soft)
            if (t.like.isEmpty()) { Text(tr("There is no spool in \"My spools\" yet. Add what you have at home there.")); OutlinedButton(t::toSpools) { Text(tr("My spools")) } }
        }
        for (s in t.like) OutlinedButton({ t.isSpool(s) }) {
            SlotDisc(listOfNotNull(org.orcaport.mobile.look.colorOf(s.optString("color"))), s.optInt("share") / 100f, Hang.Loaded, 28.dp); Spacer(Modifier.width(8.dp))
            Text("${s.optInt("number")}  ${s.optString("title")}, ${s.optString("about")}", maxLines = 2, overflow = TextOverflow.Ellipsis)
        }
    }
}
