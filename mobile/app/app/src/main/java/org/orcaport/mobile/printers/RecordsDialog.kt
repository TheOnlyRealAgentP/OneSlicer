package org.orcaport.mobile.printers

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import org.json.JSONObject
import org.orcaport.mobile.ui.tr

/** What lies on the printer: its files, the prints it remembers, their films. Only for looking at; nothing here starts or deletes anything. */
class Lying(val printer: String) {
    var job = -1L
    var found by mutableStateOf<JSONObject?>(null)
    fun take(data: JSONObject) { if (job < 0 || data.optLong("job") == job) found = data }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun RecordsDialog(p: Printers, r: Lying) {
    val found = r.found; val error = found?.optJSONObject("error")
    // a list the printer does not keep is not offered, an empty one is
    val there = listOf("prints" to "Prints", "files" to "Files", "films" to "Films").filter { (key, _) -> found?.optJSONArray(key) != null }
    var chosen by remember { mutableStateOf<String?>(null) }; val key = chosen ?: there.firstOrNull()?.first
    AlertDialog({ p.lying = null }, { TextButton({ p.lying = null }) { Text(tr("Close")) } }, title = { Text(tr("On the printer")) }, text = {
        Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
            if (found == null) { CircularProgressIndicator(); Text(tr("The printer looks it up.")); return@Column }
            if (error != null) { Trouble(error); return@Column }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) { for ((k, name) in there) FilterChip(k == key, { chosen = k }, { Text(tr(name)) }, Modifier.heightIn(min = 48.dp)) }
            val list = found.optJSONArray(key.orEmpty()).objects(); val more = found.optJSONObject("more")?.optInt(key.orEmpty()) ?: 0
            if (list.isEmpty()) { Text(tr("Nothing is here."), color = soft); return@Column }
            LazyColumn(Modifier.heightIn(max = 420.dp)) {
                items(list.size) { i ->
                    val one = list[i]; HorizontalDivider()
                    Column(Modifier.padding(vertical = 8.dp)) {
                        Text(one.optString("name"), maxLines = 2, overflow = TextOverflow.Ellipsis)
                        Text(about(one), style = MaterialTheme.typography.bodySmall, color = if (one.opt("finished") == false) MaterialTheme.colorScheme.error else soft)
                    }
                }
                if (more > 0) item { Text(tr("%s older ones are not shown.").replace("%s", "$more"), Modifier.padding(vertical = 8.dp), color = soft) }
            }
        }
    })
}

/** When, how long, how much; only what the printer has told. */
@Composable
private fun about(one: JSONObject): String = listOfNotNull(
    if (one.isNull("when")) null else java.text.DateFormat.getDateTimeInstance(java.text.DateFormat.MEDIUM, java.text.DateFormat.SHORT).format(java.util.Date(one.optLong("when") * 1000)),
    if (one.opt("finished") == false) tr("not finished") else null,
    if (one.isNull("seconds")) null else one.optLong("seconds").let { if (it < 60) "$it s" else time(it) },
    if (!one.isNull("grams")) "${Math.round(one.optDouble("grams"))} g" else if (!one.isNull("millimeters")) "%.1f m".format(one.optDouble("millimeters") / 1000) else null,
    if (one.isNull("bytes")) null else "%.1f MB".format(one.optDouble("bytes") / 1_000_000)).joinToString("  ·  ")
