package org.orcaport.mobile

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import org.orcaport.mobile.ui.covered
import org.orcaport.mobile.ui.onShortcutKey
import org.orcaport.mobile.ui.onKeyBeforeFocus

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        setTheme(R.style.Theme_Orca)   // Theme.Orca.Start was for the start screen
        super.onCreate(savedInstanceState)
        // the top bar is dark in both themes (Orca's topbar): light status bar icons always
        enableEdgeToEdge(statusBarStyle = androidx.activity.SystemBarStyle.dark(android.graphics.Color.TRANSPARENT))
        val app = (application as? OrcaApp)?.state ?: AppState(this).also { OrcaApp.fallback = it }
        // the station's notifications show that it is on, and ask before a print
        app.station.mayNotify = { if (android.os.Build.VERSION.SDK_INT >= 33 && checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS) != android.content.pm.PackageManager.PERMISSION_GRANTED) requestPermissions(arrayOf(android.Manifest.permission.POST_NOTIFICATIONS), 7) }
        if (app.cards == null) app.cards = org.orcaport.mobile.card.AndroidCards(applicationContext)
        app.tags = org.orcaport.mobile.printers.AndroidTags.of(this)
        if (!app.ready && app.startupError == null && !app.starting) { app.starting = true; app.start(this) }
        if (savedInstanceState == null) intent?.let { app.openIntent(this, it) }   // not again when Android brings the app back
        setContent {
            org.orcaport.mobile.ui.AppContent(app, this)
        }
    }

    /** Android may end the app in the background: the unsaved project is backed up now (restored at the next start) */
    override fun onStop() {
        super.onStop()
        (application as? OrcaApp)?.state?.let { app -> if (app.ready) { app.call("project.backup_now"); app.printers.sleep() } }
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode == 7) (application as? OrcaApp)?.state?.station?.show()
    }

    override fun onStart() {
        super.onStart()
        (application as? OrcaApp)?.state?.let { app -> if (app.ready) app.printers.wake() }
    }

    /**
     * A hardware keyboard (MainFrame's CHAR_HOOK, then the focused window): while a text field takes typing, only the
     * Ctrl / Alt shortcuts come before it and the rest after it; otherwise the 3D view has the keys, as on the desktop.
     */
    override fun dispatchKeyEvent(event: android.view.KeyEvent): Boolean {
        val app = (application as? OrcaApp)?.state ?: return super.dispatchKeyEvent(event)
        if (event.keyCode == android.view.KeyEvent.KEYCODE_SHIFT_LEFT || event.keyCode == android.view.KeyEvent.KEYCODE_SHIFT_RIGHT)
            org.orcaport.mobile.engine.Native.vpShift(event.action == android.view.KeyEvent.ACTION_DOWN)
        if (event.keyCode == android.view.KeyEvent.KEYCODE_CTRL_LEFT || event.keyCode == android.view.KeyEvent.KEYCODE_CTRL_RIGHT)
            app.ctrlHeld = event.action == android.view.KeyEvent.ACTION_DOWN
        // The setup, the settings editor and pages lie over the 3D view: it gets no key then, also while no field takes one.
        if (app.wizard != null || app.editing != null || app.webDialogs.isNotEmpty()) return super.dispatchKeyEvent(event)
        val typing = (getSystemService(INPUT_METHOD_SERVICE) as android.view.inputmethod.InputMethodManager).isAcceptingText
        // on a page Escape is the same as the back gesture, as it is on the desktop
        if (!typing && app.covered && event.keyCode == android.view.KeyEvent.KEYCODE_ESCAPE) { if (event.action == android.view.KeyEvent.ACTION_DOWN && event.repeatCount == 0) onBackPressedDispatcher.onBackPressed(); return true }
        if (!typing) return app.onShortcutKey(event) || super.dispatchKeyEvent(event)
        if (app.onKeyBeforeFocus(event)) return true
        return super.dispatchKeyEvent(event) || app.onShortcutKey(event)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        (application as? OrcaApp)?.state?.openIntent(this, intent)
    }
}
