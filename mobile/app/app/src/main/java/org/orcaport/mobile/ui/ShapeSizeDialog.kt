package org.orcaport.mobile.ui

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusManager
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.engine.Ask
import org.orcaport.mobile.engine.jobj
import org.orcaport.mobile.prepare.DeskDialog

/** PrimitiveSizeDialog: how large a new shape is to be. */
@Composable
fun ShapeSizeAsk(ask: Ask) {
    val fields = remember(ask) { ask.request.optJSONArray("fields").let { a -> List(a?.length() ?: 0) { a!!.getJSONObject(it) } } }
    val values = remember(ask) { mutableStateListOf<Double>().apply { fields.forEach { add(it.optDouble("value")) } } }
    var together by remember(ask) { mutableStateOf(false) }
    var keep by remember(ask) { mutableStateOf(false) }
    var quiet by remember(ask) { mutableStateOf(false) }
    @Composable fun check(name: String, on: Boolean, set: (Boolean) -> Unit) = Row(verticalAlignment = Alignment.CenterVertically) { DeskCheck(on, onChange = set); Text(tr(name), Modifier.padding(start = 4.dp), style = deskText(14)) }
    // OK takes over what is still being typed: the field gives it out when it loses the focus
    var focus by remember(ask) { mutableStateOf<FocusManager?>(null) }
    val scope = rememberCoroutineScope()
    DeskDialog(ask.request.optString("title"), { ask.reply(JSONObject()) }, { focus?.clearFocus(); scope.launch { repeat(2) { withFrameNanos { } }; ask.reply(jobj("ok" to true, "values" to JSONArray(values.toList()), "keep" to keep, "quiet" to quiet)) } }) {
        focus = LocalFocusManager.current
        fields.forEachIndexed { i, f ->
            Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(f.optString("label"), Modifier.weight(1f), style = deskText(14))
                LengthInput(values[i], Modifier.width(140.dp), short = true) { typed ->
                    val v = typed.takeIf { it > 0 } ?: return@LengthInput
                    val by = v / values[i]
                    if (together) for (k in values.indices) values[k] = values[k] * by
                    values[i] = v
                }
            }
        }
        if (fields.size > 1) check("Uniform scale", together) { together = it }
        check("Save these settings as default", keep) { keep = it }
        check("Don't show again", quiet) { quiet = it }
    }
}
