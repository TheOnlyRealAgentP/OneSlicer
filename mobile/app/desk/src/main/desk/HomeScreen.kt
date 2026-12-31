@file:Suppress("PackageDirectoryMismatch")
package org.orcaport.mobile.ui

import android.graphics.BitmapFactory
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.AppState
import org.orcaport.mobile.engine.jobj

/** The Home tab: a new project, opening one, and the recent ones with their pictures (Orca's page for it needs a browser in the program). */
@Composable
fun HomeScreen(app: AppState) {
    val c = desk()
    var recent by remember { mutableStateOf<List<JSONObject>?>(null) }
    var again by remember { mutableIntStateOf(0) }
    LaunchedEffect(app.project.optString("project"), again) {
        val a = runCatching { app.engine.call("home.recent", JSONObject()) as? JSONArray }.getOrNull()
        recent = a?.let { l -> List(l.length()) { l.getJSONObject(it) } } ?: emptyList()
    }
    Column(Modifier.fillMaxSize().background(c.panel).padding(32.dp)) {
        MarkAndName(Modifier.padding(bottom = 24.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            BigButton(tr("New Project"), true) { app.newProject() }
            BigButton(tr("Open Project"), false) { app.openProject() }
        }
        Text(tr("Recently opened"), Modifier.padding(top = 28.dp, bottom = 12.dp), style = deskText(18, FontWeight.Bold))
        val list = recent
        if (list != null && list.isEmpty()) Text("Nothing yet. Drop a model on this window, or open one.", style = deskText(14, color = c.textDim))
        LazyVerticalGrid(GridCells.Adaptive(200.dp), Modifier.fillMaxSize(), horizontalArrangement = Arrangement.spacedBy(14.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            items(list ?: emptyList(), { it.optString("path") }) { p ->
                val picture = remember(p) { p.optString("image").substringAfter("base64,", "").takeIf { it.isNotEmpty() }?.let { runCatching { val b = java.util.Base64.getDecoder().decode(it); BitmapFactory.decodeByteArray(b, 0, b.size)?.asImageBitmap() }.getOrNull() } }
                Column(Modifier.clip(RoundedCornerShape(8.dp)).background(c.header).border(1.dp, c.border, RoundedCornerShape(8.dp)).clickable { app.openRecent(p.optString("path")) }) {
                    Box(Modifier.fillMaxWidth().height(150.dp), Alignment.Center) {
                        if (picture != null) Image(picture, null, Modifier.fillMaxSize().padding(8.dp)) else OrcaIcon("tab_3d_active", 40.dp)
                        Text("✕", Modifier.align(Alignment.TopEnd).clickable { app.call("home.message", jobj("message" to jobj("command" to "homepage_delete_recentfile", "data" to jobj("path" to p.optString("path"))).toString())) { again++ } }.padding(8.dp), style = deskText(13, color = c.textDim))
                    }
                    Text(p.optString("project_name"), Modifier.padding(horizontal = 12.dp), style = deskText(14, FontWeight.SemiBold), maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(p.optString("time"), Modifier.padding(start = 12.dp, end = 12.dp, top = 2.dp, bottom = 10.dp), style = deskText(12, color = c.textDim), maxLines = 1)
                }
            }
        }
    }
}

@Composable
private fun BigButton(text: String, first: Boolean, click: () -> Unit) {
    val c = desk()
    Text(text, Modifier.clip(RoundedCornerShape(8.dp)).background(if (first) FrameColors.sliceNormal else c.header).border(1.dp, if (first) FrameColors.sliceNormal else c.border, RoundedCornerShape(8.dp)).clickable(onClick = click)
        .padding(horizontal = 26.dp, vertical = 14.dp), style = deskText(15, FontWeight.SemiBold, if (first) OrcaColors.onAccent else c.text))
}
