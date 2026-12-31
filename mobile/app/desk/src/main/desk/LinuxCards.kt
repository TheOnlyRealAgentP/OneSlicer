package desk

import android.net.Uri
import org.json.JSONObject
import org.orcaport.mobile.card.CardPlace
import org.orcaport.mobile.card.Cards
import java.io.File

/** The removable drives of this computer; finding them and writing safely is in deskkit (cards.rs). */
class LinuxCards : Cards {
    override val picks = false

    override fun places(): List<CardPlace> {
        val l = Kit.ask("cards").optJSONArray("cards") ?: return emptyList()
        return List(l.length()) { i -> l.getJSONObject(i).let { CardPlace(it.getString("name"), it.getString("dir"), if (it.isNull("free")) null else it.getLong("free")) } }
    }

    override fun write(place: CardPlace, file: File, name: String): Result<String> {
        val a: JSONObject = Kit.ask("card_save", "from" to file.absolutePath, "dir" to place.id, "name" to name)
        if (a.optBoolean("ok")) return Result.success(a.getString("name"))
        val why = a.optString("error", "failed")
        return Result.failure(Exception(if (why == "failed") "failed: " + a.optString("text") else why))
    }
}
