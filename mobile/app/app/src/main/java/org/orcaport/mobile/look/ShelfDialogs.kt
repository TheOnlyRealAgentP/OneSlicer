package org.orcaport.mobile.look

import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import bench.parts.SpoolDisc
import org.orcaport.mobile.AppState
import org.orcaport.mobile.prepare.DeskDialog
import org.orcaport.mobile.ui.desk
import org.orcaport.mobile.ui.deskText
import org.orcaport.mobile.ui.tr

/** Before a print, when a spool has not enough: what is missing, the spools that would do, and the way on. */
@Composable
fun SpoolWarningDialog(app: AppState, w: SpoolWarning) {
    val c = desk(); val picked = remember(w) { mutableStateMapOf<Int, String>().apply { w.short.forEach { s -> s.others.firstOrNull()?.let { put(s.slot, it.optString("id")) } } } }
    val close = { app.shelf.warning = null }; val some = picked.isNotEmpty()
    DeskDialog(tr("Not enough on the spool"), close, ok = { if (some) app.shelf.swap(picked.toMap()) else { close(); w.go() } }, okLabel = tr(if (some) w.changed else w.anyway), cancelLabel = tr(if (some) w.anyway else "Not now"), cancel = { close(); if (some) w.go() }) {
        for (s in w.short) Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text(s.text, style = deskText(14)); Text(tr(s.tip), style = deskText(13, color = c.textDim))
            for (o in s.others) { val id = o.optString("id"); val on = picked[s.slot] == id
                Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(org.orcaport.mobile.ui.Skin.corner(4.dp))).border(if (on) 2.dp else 1.dp, if (on) c.accent else c.border, RoundedCornerShape(org.orcaport.mobile.ui.Skin.corner(4.dp))).clickable { picked[s.slot] = id }.semantics(mergeDescendants = true) { role = Role.RadioButton; selected = on }.heightIn(min = 48.dp).padding(horizontal = 10.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                    SpoolDisc(colorOf(o.optString("color")) ?: androidx.compose.ui.graphics.Color.Gray, 1f, 30.dp); Spacer(Modifier.width(10.dp)); Text(o.optString("text"), Modifier.weight(1f), style = deskText(14, FontWeight.SemiBold))
                }
            }
        }
        Text(tr("When a spool runs out, many printers pause until a new one is in."), style = deskText(12, color = c.textDim))
    }
}
