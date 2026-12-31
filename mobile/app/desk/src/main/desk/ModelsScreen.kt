@file:Suppress("PackageDirectoryMismatch")
package org.orcaport.mobile.ui

import android.net.Uri
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import org.orcaport.mobile.AppState
import org.orcaport.mobile.ModelLinks
import java.io.File

/**
 * The model sites on a desktop: they open in the user's own browser, where they are signed in already. A site's "open in
 * slicer" button leads back here, and a file saved from there shows up in the list below, one click from the plate.
 */
@Composable
fun ModelsScreen(app: AppState) {
    val c = desk()
    var link by remember { mutableStateOf("") }
    val folder = remember { downloads() }
    val files by produceState(emptyList<File>()) { while (true) { value = withContext(Dispatchers.IO) { newest(folder) }; delay(1500) } }
    fun browser(u: String) = app.appContext?.startActivity(android.content.Intent(android.content.Intent.ACTION_VIEW, Uri.parse(u)))
    /** the rules for links are the app's (Rust, src/modelsites) */
    fun take(text: String) {
        val t = ModelLinks.take(text.trim()); val u = Uri.parse(t.optString("url").ifEmpty { text.trim() })
        when (t.optString("do")) {
            "file" -> { app.downloadModel(u); link = "" }
            "go" -> browser(u.toString())
            "tell" -> app.toast = org.orcaport.mobile.ui.tr(t.optString("text"))
            // a page of a site: its files are chosen there; an address of a file itself is fetched
            else -> if (!ModelLinks.trusted(u)) app.toast = "This link doesn't lead to a model on one of the sites"
                else if (ModelLinks.safeName(u.lastPathSegment.orEmpty()) != null) { app.downloadModel(u); link = "" }
                else browser(u.toString())
        }
    }
    Column(Modifier.fillMaxSize().background(c.panel)) {
    org.orcaport.mobile.examples.ExamplesBar(app)
    Column(Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState())) {
    if (!app.examples.folded) org.orcaport.mobile.examples.ExamplesContent(app)
    Column(Modifier.fillMaxWidth().padding(32.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Column(Modifier.widthIn(max = 760.dp).fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            Text("Find a model", style = deskText(22, FontWeight.Bold))
            Text("The sites open in your browser. Their \"open in slicer\" button brings the model here. A file you download there appears below.", style = deskText(14, color = c.textDim))
            @OptIn(ExperimentalLayoutApi::class)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                for (s in ModelLinks.SITES) Text(s.name, Modifier.clip(RoundedCornerShape(8.dp)).background(c.header).border(1.dp, c.border, RoundedCornerShape(8.dp)).clickable { browser(s.home) }
                    .padding(horizontal = 22.dp, vertical = 14.dp), style = deskText(15, FontWeight.SemiBold))
            }
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                DeskField(link, { link = it }, Modifier.weight(1f), placeholder = "Paste a link to a model")
                org.orcaport.mobile.prepare.PanelButton("Open", primary = true) { take(link) }
            }
            Text("Downloads", Modifier.padding(top = 12.dp), style = deskText(16, FontWeight.Bold))
            if (files.isEmpty()) Text("No models in ${folder.path}", style = deskText(13, color = c.textDim))
            for (f in files) Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(8.dp)).background(c.header).clickable { app.tab = org.orcaport.mobile.MainTab.Prepare; app.pendingOpen += Uri.fromFile(f) }
                .padding(horizontal = 16.dp, vertical = 11.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(f.name, Modifier.weight(1f), style = deskText(14), maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(ago(f.lastModified()), Modifier.padding(start = 12.dp), style = deskText(12, color = c.textDim))
            }
        }
    }
    }
    }
}

private val KINDS = listOf(".3mf", ".stl", ".step", ".stp", ".obj", ".amf", ".zip")

/** the user's download folder, as the desktop names it */
private fun downloads(): File {
    val home = System.getProperty("user.home")
    val named = runCatching { File(System.getenv("XDG_CONFIG_HOME") ?: "$home/.config", "user-dirs.dirs").readLines().firstOrNull { it.startsWith("XDG_DOWNLOAD_DIR=") } }.getOrNull()
        ?.substringAfter('"')?.substringBefore('"')?.replace("\$HOME", home)
    return File(named?.takeIf { it.startsWith("/") } ?: "$home/Downloads")
}
internal fun newest(dir: File): List<File> = dir.listFiles { f -> f.isFile && KINDS.any { f.name.endsWith(it, true) } }.orEmpty().sortedByDescending { it.lastModified() }
    .asSequence().filter { !it.name.endsWith(".zip", true) || holdsModel(it) }.take(12).toList()

/** Only a ZIP with a model in it belongs in the list. The answer is kept: the list is made again every moment. */
private val looked = java.util.concurrent.ConcurrentHashMap<String, Boolean>()
private fun holdsModel(zip: File) = looked.getOrPut("${zip.path}|${zip.length()}|${zip.lastModified()}") {
    runCatching { java.util.zip.ZipFile(zip).use { z -> z.entries().asSequence().take(20_000).any { e -> !e.isDirectory && KINDS.any { it != ".zip" && e.name.endsWith(it, true) } } } }.getOrDefault(false)   // damaged, or still arriving
}
private fun ago(t: Long): String { val m = (System.currentTimeMillis() - t) / 60_000; return when { m < 1 -> "just now"; m < 60 -> "$m min ago"; m < 1440 -> "${m / 60} h ago"; else -> "${m / 1440} days ago" } }
