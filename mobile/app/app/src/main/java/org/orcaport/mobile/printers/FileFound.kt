package org.orcaport.mobile.printers

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import bench.model.Units
import org.json.JSONObject
import org.orcaport.mobile.ui.tr

/**
 * What the look through the finished print file found (core, FileCheck.cpp), on the card before it is sent. Nothing when there is nothing: a good
 * file is not praised, and the card stays as it was.
 */
@Composable
internal fun FileFound(check: JSONObject?) {
    val (stop, look) = check?.optJSONArray("troubles").objects().partition { it.optBoolean("stop") }
    val open = check?.optString("not_checked").orEmpty()
    if (stop.isEmpty() && look.isEmpty() && open.isEmpty()) return
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        if (stop.isNotEmpty()) Text(tr("Don't print this yet"), color = MaterialTheme.colorScheme.error, fontWeight = FontWeight.SemiBold)
        for (t in stop) Text(Units.inText(t.optString("text")), color = MaterialTheme.colorScheme.error)
        for (t in look) Text(Units.inText(t.optString("text")), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
        if (open.isNotEmpty()) Text(open, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
    }
}
