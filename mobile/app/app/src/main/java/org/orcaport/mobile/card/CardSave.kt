package org.orcaport.mobile.card

import android.net.Uri
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import org.orcaport.mobile.AppState
import org.orcaport.mobile.engine.jobj
import org.orcaport.mobile.prepare.DeskDialog
import org.orcaport.mobile.ui.desk
import org.orcaport.mobile.ui.deskText
import org.orcaport.mobile.ui.tr
import java.io.File

/** A card, a stick or the folder chosen for one. */
data class CardPlace(val name: String, val id: String, val free: Long? = null)

/** What the system offers: removable drives on Linux, a folder the system's picker gave on Android. */
interface Cards {
    /** there is a folder picker to ask (Android) */
    val picks: Boolean
    fun places(): List<CardPlace>
    fun remember(folder: Uri) {}
    fun forget() {}
    /** Writes and syncs; the name it got, or what went wrong: "gone", "full", "readonly", "failed: ...". */
    fun write(place: CardPlace, file: File, name: String): Result<String>
}

/** What the panel shows. */
sealed class CardState {
    class Choose(val places: List<CardPlace>) : CardState()
    object NoCard : CardState()
    class Saved(val name: String, val place: String) : CardState()
    class Failed(val why: String) : CardState()
}

/** The button: one place is used at once, several are asked about, none leads to the picker or says so. */
fun AppState.saveToCard(chosen: CardPlace? = null) {
    val cards = cards ?: return
    cardAsk = null
    val places = chosen?.let { listOf(it) } ?: cards.places()
    when {
        places.size > 1 -> cardAsk = CardState.Choose(places)
        places.size == 1 -> writeToCard(cards, places[0])
        cards.picks -> chooseCardFolder()
        else -> cardAsk = CardState.NoCard
    }
}

fun AppState.chooseCardFolder() {
    cardAsk = null
    openFolder { cards?.run { remember(it); saveToCard() } }
}

private fun AppState.writeToCard(cards: Cards, place: CardPlace) { val plate = project.optInt("current_plate"); shelf.guard(plate, "Save anyway", "Change the spool and save") { writeToCard(cards, place, plate) } }
private fun AppState.writeToCard(cards: Cards, place: CardPlace, plate: Int) = scope.launch {
    val ctx = appContext ?: return@launch
    progress = tr("Saving to the card") + "…"
    try {
        val info = engine.call("slice.card_file", jobj("plate" to plate)) as JSONObject
        val tmp = File(File(ctx.cacheDir, "export").apply { mkdirs() }, info.getString("name"))
        engine.call(info.getString("cmd"), jobj("plate" to plate, "path" to tmp.absolutePath, "name" to tmp.name))
        val done = withContext(Dispatchers.IO) { cards.write(place, tmp, tmp.name) }
        cardAsk = done.fold({ saves++; shelf.saved(plate, "card", it); CardState.Saved(it, place.name) }, { e ->
            val why = e.message.orEmpty()
            if (why == "gone") cards.forget()
            CardState.Failed(why)
        })
    } catch (e: Exception) { toast = e.message }
    progress = null
}

private fun size(bytes: Long) = if (bytes >= 1_000_000_000) "%.1f GB".format(bytes / 1e9) else "%d MB".format(bytes / 1_000_000)

@Composable
fun CardDialog(app: AppState, state: CardState, onClose: () -> Unit) {
    val picks = app.cards?.picks == true
    val another: () -> Unit = { if (picks) app.chooseCardFolder() else app.saveToCard() }
    when (state) {
        is CardState.Choose -> DeskDialog(tr("Save to which one?"), onClose, onClose, okLabel = tr("Cancel"), cancelLabel = null) {
            for (p in state.places) Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).clickable { app.saveToCard(p) }, verticalAlignment = Alignment.CenterVertically) {
                Text(p.name, Modifier.weight(1f), style = deskText(15, FontWeight.SemiBold))
                p.free?.let { Text(size(it) + " " + tr("free"), style = deskText(13, color = desk().textDim)) }
            }
        }
        is CardState.NoCard -> DeskDialog(tr("No card or stick found"), onClose, { app.saveToCard() }, okLabel = tr("Try again")) {
            Text(tr("Put a card or stick into the computer. If it is in already, open it once in the file manager."), style = deskText(14))
        }
        is CardState.Saved -> DeskDialog(tr("Saved"), onClose, onClose, okLabel = tr("OK"), cancelLabel = if (picks) tr("Another folder") else null, cancel = another) {
            Text(state.name, style = deskText(14, FontWeight.SemiBold))
            Text(tr("It is on") + " ${state.place}. " + tr("It can be taken out."), style = deskText(14))
        }
        is CardState.Failed -> DeskDialog(tr("Not saved"), onClose, another, okLabel = if (picks) tr("Choose again") else tr("Try again")) {
            Text(tr(when (state.why) {
                "gone" -> "The card or stick is not there any more. Put it in again."
                "full" -> "The card or stick is full."
                "readonly" -> "This card or stick cannot be written to. It may be write protected."
                else -> "It could not be written."
            }), style = deskText(14))
            state.why.removePrefix("failed: ").takeIf { state.why.startsWith("failed") }?.let { Text(it, style = deskText(13, color = desk().textDim)) }
        }
    }
}
