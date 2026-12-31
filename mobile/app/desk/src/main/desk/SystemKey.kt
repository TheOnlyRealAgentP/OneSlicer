@file:Suppress("PackageDirectoryMismatch")
package org.orcaport.mobile.ui

import androidx.compose.ui.InternalComposeUiApi
import androidx.compose.ui.awt.awtEventOrNull
import androidx.compose.ui.input.key.KeyEvent

/** a key as Android tells it; what is no press of a key counts as let go */
fun systemKey(e: KeyEvent): android.view.KeyEvent =
    e.awtEventOrNull?.takeIf { it.id != java.awt.event.KeyEvent.KEY_TYPED }?.let { android.view.KeyEvent.from(it) } ?: android.view.KeyEvent(android.view.KeyEvent.ACTION_UP, 0, 0, 0)
