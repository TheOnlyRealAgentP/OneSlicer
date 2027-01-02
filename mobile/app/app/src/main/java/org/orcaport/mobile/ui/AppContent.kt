package org.orcaport.mobile.ui

import android.app.Activity
import androidx.compose.runtime.Composable
import org.orcaport.mobile.AppState
import org.orcaport.mobile.look.UpdateNotice

/** Everything in the window: the new look or Orca's own arrangement. The same on Android and on the desktop. */
@Composable
fun AppContent(app: AppState, activity: Activity) {
    Skin.on = app.newLook
    OrcaTheme {
        // the engine's dark_color_mode follows the system appearance (the 3D view, its web pages and dialogs)
        val dark = darkNow()
        androidx.compose.runtime.LaunchedEffect(dark, app.ready) {
            if (app.ready) app.call("app.appearance", org.orcaport.mobile.engine.jobj("dark" to dark)) { app.redraw() }
        }
        org.orcaport.mobile.look.LookTheme(app) {
            androidx.compose.foundation.layout.Box {
            when {
                !app.newLook -> MainScreen(app, activity)
                org.orcaport.mobile.look.isWide() && app.ready && app.look?.ownView == true -> MainScreen(app, activity, look = { org.orcaport.mobile.look.DesignLook(app) })   // with the pickers, dialogs and messages of the app
                org.orcaport.mobile.look.isWide() -> org.orcaport.mobile.look.WideLook(app) { MainScreen(app, activity) }
                app.classic -> org.orcaport.mobile.look.ClassicBar(app) { MainScreen(app, activity) }
                else -> MainScreen(app, activity, look = { org.orcaport.mobile.look.NewLook(app) })
            }
            if (app.examples.running == null && app.wizard == null) UpdateNotice(app)
            // the guide of an example lies over everything, in every arrangement
            if (app.examples.running != null) app.look?.let { st -> androidx.compose.runtime.CompositionLocalProvider(bench.platform.LocalPlatform provides androidx.compose.runtime.remember(st) { org.orcaport.mobile.look.AndroidPlatform(app, st) }) {
                bench.theme.BenchTheme(st.look) { org.orcaport.mobile.examples.GuideLayer(app) } } }
            }
        }
    }
}
