package org.orcaport.mobile.look

import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import bench.icons.Icons
import bench.parts.*
import bench.platform.LocalPlatform
import bench.theme.Bench
import bench.theme.BenchTheme
import bench.theme.Gap
import org.orcaport.mobile.AppState
import org.orcaport.mobile.BuildConfig
import org.orcaport.mobile.ui.tr

/** There is a newer version: a card at the top that stops nobody, in every arrangement of the screens. */
@Composable
fun BoxScope.UpdateNotice(app: AppState) {
    val u = app.updates; val f = u.found ?: return; val st = app.look ?: return
    val platform = remember(st) { AndroidPlatform(app, st) }; val wide = isWide()
    CompositionLocalProvider(LocalPlatform provides platform) { BenchTheme(st.look) {
        val c = Bench.colors; val name = bench.APP_NAME
        Column(Modifier.align(if (wide) Alignment.TopEnd else Alignment.TopCenter).padding(platform.bars()).padding(top = if (wide) 100.dp else 60.dp, start = Gap.m, end = Gap.m)
            .widthIn(max = 420.dp).floating(c.edge, raised = true).semantics { liveRegion = LiveRegionMode.Polite }) {
            Row(Modifier.padding(start = Gap.l, top = Gap.s, end = Gap.xs), verticalAlignment = Alignment.CenterVertically) {
                Txt(tr("%s is out").replace("%s", "$name ${f.optString("version")}"), Modifier.weight(1f), Bench.type.title)
                IconBtn(Icons.Close, tr("Later"), u::later, color = c.ink2)
            }
            Column(Modifier.padding(horizontal = Gap.l)) {
                Txt(tr("You have %1. The download is %2 MB. Your settings and presets stay.").replace("%1", BuildConfig.VERSION_NAME).replace("%2", "${f.optJSONObject("file")?.optInt("mb")}"), style = Bench.type.note, color = c.ink2)
                f.optJSONArray("points")?.let { l -> if (l.length() > 0) Spacer(Modifier.height(Gap.s)); for (i in 0 until l.length()) Row(Modifier.padding(top = 3.dp)) {
                    Txt("–", Modifier.width(16.dp), Bench.type.note, c.ink3); Txt(l.getString(i), Modifier.weight(1f), Bench.type.note)
                } }
                @OptIn(ExperimentalLayoutApi::class)
                FlowRow(Modifier.fillMaxWidth().padding(top = Gap.m), horizontalArrangement = Arrangement.spacedBy(Gap.s), verticalArrangement = Arrangement.spacedBy(Gap.xs)) {
                    FixButton(Fix(tr("Download"), main = true, act = u::download))
                    Btn(tr("What's new"), u::page)
                    Btn(tr("Skip this version"), u::skip, kind = BtnKind.Quiet)
                }
            }
            Hair(Modifier.padding(top = Gap.s))
            SwitchRow(tr("Look for a new version at every start"), u.on, u::look, Modifier.padding(vertical = Gap.xs), note = tr("Asks GitHub for the list of %s versions, nothing else").replace("%s", name), check = true)
        }
    } }
}
