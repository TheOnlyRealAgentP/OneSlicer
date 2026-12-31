package org.orcaport.mobile.prepare

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import bench.model.Units
import org.json.JSONObject
import org.orcaport.mobile.AppState
import org.orcaport.mobile.engine.jobj
import org.orcaport.mobile.ui.DeskCheck
import org.orcaport.mobile.ui.DeskInput
import org.orcaport.mobile.ui.deskText
import org.orcaport.mobile.ui.tr

/** The panel behind "Arrange": gap, turning, one plate per color. The choices are kept for the next time. */
@Composable
fun ArrangeDialog(app: AppState, plate: Int, onClose: () -> Unit) {
    var o by remember { mutableStateOf<JSONObject?>(null) }
    LaunchedEffect(Unit) { app.call("arrange.options") { if (it is JSONObject) o = it } }
    val v = o ?: return
    var gap by remember { mutableStateOf(v.optDouble("gap").let { if (it == 0.0) "" else Units.short(it, 2) }) }
    val before = remember { gap }   // not touched: exactly what it was
    var turn by remember { mutableStateOf(v.optBoolean("turn")) }
    var byColor by remember { mutableStateOf(v.optBoolean("by_color")) }
    var spare by remember { mutableStateOf(v.optBoolean("spare")) }
    val colors = app.presets.optJSONArray("filaments")?.length() ?: 1
    // "Arrange all" moves the parts of every plate: where that matters, this plate stands first
    val choose = plate < 0 && app.platesInUse() > 1
    var every by remember { mutableStateOf(false) }
    // empty: the engine chooses the gap
    val mm = when (gap) { before -> v.optDouble("gap"); "" -> 0.0; else -> if (gap.isBlank()) 0.0 else Units.read(gap)?.takeIf { it in 0.0..100.0 } }
    DeskDialog(tr("Arrange"), onClose, {
        if (mm != null) {
            onClose()
            app.call("arrange.options", jobj("gap" to mm, "turn" to turn, "by_color" to byColor, "spare" to spare)) {
                val which = if (choose && !every) app.project.optInt("current_plate") else plate
                app.projectCall("arrange", if (which < 0) JSONObject() else jobj("plate" to which))
            }
        }
    }, okLabel = tr(if (choose) (if (every) "Arrange all plates" else "Arrange this plate") else "Arrange")) {
        if (choose) {
            org.orcaport.mobile.ui.DeskSwitch("This plate", "All plates", every) { every = it }
            if (every) Text(tr("Parts on every plate are moved."), style = deskText(13, color = org.orcaport.mobile.ui.desk().modified))
        }
        Text(tr("Gap between parts"), style = deskText(14))
        DeskInput(gap, true, !Units.inches, Modifier.fillMaxWidth(), Units.name, placeholder = tr("Automatic"), onType = { gap = it }) { gap = it }
        if (mm == null) Text("From 0 to ${Units.said(100, 0)}", style = deskText(13, color = org.orcaport.mobile.ui.desk().modified))
        @Composable fun row(label: String, on: Boolean, set: (Boolean) -> Unit) = Row(verticalAlignment = Alignment.CenterVertically) {
            DeskCheck(on) { set(it) }; Text(tr(label), Modifier.weight(1f).clickable { set(!on) }.padding(vertical = 10.dp), style = deskText(14))   // the words switch it too
        }
        row("Parts may be turned", turn) { turn = it }
        if (colors > 1) row("One plate per color", byColor) { byColor = it }
        if (app.newLook) { row("Use a different spot each time", spare) { spare = it }; Text(tr("Less wear: small prints go where the plate has been used least."), style = deskText(12, color = org.orcaport.mobile.ui.desk().textDim)) }
    }
}
