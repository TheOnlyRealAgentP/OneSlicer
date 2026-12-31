@file:Suppress("PackageDirectoryMismatch")
package org.orcaport.mobile.ui

import android.graphics.BitmapFactory
import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.AppState
import org.orcaport.mobile.engine.jobj
import org.orcaport.mobile.prepare.PanelButton

private class Machine(val model: String, val name: String, val vendor: String, val nozzles: String, val cover: String)
private class Stuff(val name: String, val vendor: String, val type: String, val fits: String)

/**
 * The setup: which printers, and which filaments for them. Orca shows web pages here, which need a browser inside the
 * program; these two pages say the same to the engine (Guide.cpp).
 */
@Composable
fun SetupWizard(app: AppState, page: String, onClose: () -> Unit) {
    val scope = rememberCoroutineScope()
    val c = desk()
    var step by remember { mutableStateOf(if (page == "filaments" || page == "filament_only") 1 else 0) }
    var machines by remember { mutableStateOf<List<Machine>?>(null) }
    var stuff by remember { mutableStateOf(emptyList<Stuff>()) }
    val chosen = remember { mutableStateListOf<String>() }
    val filaments = remember { mutableStateListOf<String>() }
    var error by remember { mutableStateOf<String?>(null) }
    var search by remember(step) { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }

    suspend fun say(m: JSONObject) = app.engine.obj("guide.message", jobj("message" to m.toString()))
    /** the lists as the engine has them now; choosing printers also chooses their usual filaments */
    suspend fun read() {
        val script = say(jobj("command" to "request_userguide_profile")).getJSONArray("scripts").getString(0)
        withContext(Dispatchers.Default) {
            val r = JSONObject(script.substringAfter('(').substringBeforeLast(')')).getJSONObject("response")
            val m = r.getJSONArray("model").let { a -> List(a.length()) { a.getJSONObject(it) } }
            val f = r.optJSONObject("filament")?.let { o -> o.keys().asSequence().map { o.getJSONObject(it) }.toList() } ?: emptyList()
            withContext(Dispatchers.Main) {
                machines = m.map { Machine(it.optString("model"), it.optString("name").ifEmpty { it.optString("model") }, it.optString("vendor"), it.optString("nozzle_diameter"), it.optString("cover")) }
                    .sortedWith(compareBy({ it.vendor.lowercase() }, { it.name.lowercase() }))
                chosen.clear(); chosen += m.filter { it.optString("nozzle_selected").isNotEmpty() }.map { it.optString("model") }
                stuff = f.map { Stuff(it.optString("name"), it.optString("vendor"), it.optString("type"), it.optString("models")) }
                filaments.clear(); filaments += f.filter { it.optInt("selected") == 1 }.map { it.optString("name") }
                val picked = filaments.toSet(); stuff = stuff.sortedWith(compareBy({ it.name !in picked }, { it.name.lowercase() }))   // the picked ones first: the text says that there are some
            }
        }
    }
    LaunchedEffect(page) { try { app.engine.obj("guide.open", jobj("page" to page)); read() } catch (e: Exception) { error = e.message } }

    fun cancel() = scope.launch { runCatching { app.presets = app.engine.obj("guide.cancelled") }; onClose() }
    fun run(f: suspend () -> Unit) { if (busy) return; busy = true; error = null; scope.launch { try { f() } catch (e: Exception) { error = e.message } finally { busy = false } } }
    suspend fun sayPrinters() { say(jobj("command" to "save_userguide_models", "data" to JSONArray(chosen.map { jobj("model" to it) }))) }
    fun next() = run { sayPrinters(); read(); step = 1 }
    fun finish() = run {
        if (step == 0) sayPrinters() else say(jobj("command" to "save_userguide_filaments", "data" to jobj("filament" to JSONArray(filaments.toList()))))
        if (say(jobj("command" to "user_guide_finish")).optString("close") == "ok") { app.presets = app.engine.obj("presets.state"); app.project = app.engine.obj("project.state"); onClose(); app.redraw() }
        else error = "This choice could not be taken over"
    }
    BackHandler { if (step == 1 && page != "filaments" && page != "filament_only") step = 0 else cancel() }

    BoxWithConstraints(Modifier.fillMaxSize().background(Color(0x80000000)).clickable(remember { androidx.compose.foundation.interaction.MutableInteractionSource() }, null) {}, Alignment.Center) {
        val narrow = maxWidth < 640.dp   // a small window: more room for the list, and the buttons in lines of their own
        Column(Modifier.padding(if (narrow) 8.dp else 16.dp).widthIn(max = 920.dp).heightIn(max = 720.dp).fillMaxSize().clip(RoundedCornerShape(10.dp)).background(c.panel).padding(if (narrow) 14.dp else 24.dp)) {
            Text(tr(if (step == 0) "Printer Selection" else "Filament Selection"), style = deskText(22, FontWeight.Bold))
            Text(if (step == 0) "Pick every printer you have. This can be changed at any time." else "The usual ones for your printers are picked already.", Modifier.padding(top = 4.dp, bottom = 12.dp), style = deskText(14, color = c.textDim))
            DeskField(search, { search = it }, Modifier.fillMaxWidth(), placeholder = if (step == 0) "Search, for example K2 Plus" else "Search, for example PETG")
            Spacer(Modifier.height(12.dp))
            Box(Modifier.weight(1f).fillMaxWidth(), Alignment.Center) {
                val list = machines
                val words = search.lowercase().split(' ').filter { it.isNotEmpty() }
                if (list == null) { if (error == null) CircularProgressIndicator(color = OrcaColors.accent) }
                else if (step == 0) {
                    val found = remember(list, search) { list.filter { m -> words.all { it in "${m.vendor} ${m.name}".lowercase() } } }
                    val mine = remember(list) { list.filter { it.model in chosen } }
                    if (found.isEmpty()) Text("No printer is called that. \"Another printer\" makes one of your own.", style = deskText(14, color = c.textDim))
                    LazyVerticalGrid(GridCells.Adaptive(if (narrow) 124.dp else 150.dp), Modifier.fillMaxSize(), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        fun title(t: String) = item(span = { GridItemSpan(maxLineSpan) }, key = "title $t") { Text(t, Modifier.padding(top = 8.dp), style = deskText(15, FontWeight.Bold)) }
                        if (words.isEmpty() && mine.isNotEmpty()) { title("Your printers"); items(mine, { "mine ${it.vendor} ${it.model}" }) { MachineCard(it, it.model in chosen) { flip(chosen, it.model) } } }
                        for ((v, l) in found.groupBy { it.vendor }) { title(v); items(l, { "${it.vendor} ${it.model}" }) { MachineCard(it, it.model in chosen) { flip(chosen, it.model) } } }
                    }
                } else {
                    val found = remember(stuff, search, chosen.size) { stuff.filter { f -> (f.fits.isEmpty() || chosen.any { "[$it++" in f.fits }) && words.all { it in "${f.name} ${f.vendor} ${f.type}".lowercase() } } }
                    LazyColumn(Modifier.fillMaxSize()) { items(found, { it.name }) { f ->
                        Row(Modifier.fillMaxWidth().clickable { flip(filaments, f.name) }.padding(end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                            DeskCheck(f.name in filaments) { flip(filaments, f.name) }
                            Text(f.name, Modifier.weight(1f).padding(end = 8.dp), style = deskText(14), maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Text(f.type, style = deskText(12, color = c.textDim))
                        }
                    } }
                }
            }
            error?.let { Text(it, Modifier.padding(top = 8.dp), style = deskText(13, color = OrcaColors.error)) }
            val state: @Composable () -> Unit = {
                if (busy) { CircularProgressIndicator(Modifier.size(18.dp), color = OrcaColors.accent, strokeWidth = 2.dp); Text("Loading the profiles", style = deskText(13, color = c.textDim)) }
                else if (step == 0 && chosen.isNotEmpty()) Text("${chosen.size} picked", style = deskText(13, color = c.textDim))
            }
            val other: @Composable () -> Unit = {
                if (step == 0) PanelButton("Another printer…") { scope.launch { onClose(); app.editing = "printer" } }
                else if (page != "filaments" && page != "filament_only") PanelButton(tr("Back")) { step = 0 }
            }
            val more: @Composable () -> Unit = { if (step == 0) PanelButton("Filaments…", enabled = chosen.isNotEmpty() && !busy) { next() } }
            val done: @Composable () -> Unit = { PanelButton(tr("Finish"), primary = true, enabled = !busy && if (step == 0) chosen.isNotEmpty() else filaments.isNotEmpty()) { finish() } }
            if (narrow) {
                if (busy || step == 0 && chosen.isNotEmpty()) Row(Modifier.padding(top = 10.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) { state() }
                if (step == 0) Row(Modifier.fillMaxWidth().padding(top = 12.dp), Arrangement.spacedBy(8.dp)) { other(); Spacer(Modifier.weight(1f)); more() }
                Row(Modifier.fillMaxWidth().padding(top = 10.dp), Arrangement.spacedBy(8.dp)) { if (step != 0) other(); Spacer(Modifier.weight(1f)); PanelButton(tr("Cancel")) { cancel() }; done() }
            } else Row(Modifier.fillMaxWidth().padding(top = 16.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) { other(); Spacer(Modifier.weight(1f)); state(); PanelButton(tr("Cancel")) { cancel() }; more(); done() }
        }
    }
}

private fun flip(l: MutableList<String>, x: String) { if (!l.remove(x)) l += x }

@Composable
private fun MachineCard(m: Machine, on: Boolean, flip: () -> Unit) {
    val c = desk()
    val picture by produceState<ImageBitmap?>(null, m.cover) { value = withContext(Dispatchers.IO) { Uri.parse(m.cover).path?.let { BitmapFactory.decodeFile(it, BitmapFactory.Options().apply { inSampleSize = 2 }) }?.asImageBitmap() } }
    Column(Modifier.clip(RoundedCornerShape(8.dp)).background(if (on) c.selection else c.header).border(if (on) 2.dp else 1.dp, if (on) OrcaColors.accent else c.border, RoundedCornerShape(8.dp)).clickable(onClick = flip).padding(10.dp),
        horizontalAlignment = Alignment.CenterHorizontally) {
        Box(Modifier.size(96.dp), Alignment.Center) { picture?.let { Image(it, null, Modifier.fillMaxSize()) } }
        Text(m.name, Modifier.padding(top = 6.dp).height(36.dp).wrapContentHeight(), style = deskText(13, FontWeight.SemiBold), textAlign = TextAlign.Center, maxLines = 2, overflow = TextOverflow.Ellipsis)
        Text(m.nozzles.replace(";", " · ") + " mm", style = deskText(11, color = c.textDim), maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/** a field that tells every letter at once (the search and the link on the desktop's own pages) */
@Composable
fun DeskField(value: String, onChange: (String) -> Unit, modifier: Modifier = Modifier, placeholder: String = "") {
    val c = desk()
    Box(modifier.height(38.dp).clip(RoundedCornerShape(6.dp)).background(c.field).border(1.dp, c.border, RoundedCornerShape(6.dp)).padding(horizontal = 12.dp), Alignment.CenterStart) {
        if (value.isEmpty()) Text(placeholder, style = deskText(14, color = c.textDim), maxLines = 1)
        androidx.compose.foundation.text.BasicTextField(value, onChange, Modifier.fillMaxWidth(), textStyle = deskText(14), singleLine = true, cursorBrush = androidx.compose.ui.graphics.SolidColor(c.text))
    }
}
