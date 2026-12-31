package org.orcaport.mobile.ui

import androidx.compose.ui.input.key.KeyEvent

/** the system's own key event behind Compose's (the desktop has another one) */
fun systemKey(e: KeyEvent): android.view.KeyEvent = e.nativeKeyEvent
