package android.view

import android.content.Context
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

/** A part of the screen that isn't made of Compose on Android; here it draws itself with Compose too. */
open class View(val context: Context) {
    var tag: Any? = null
    var layoutParams: ViewGroup.LayoutParams? = null
    var parent: Any? = null
    var width = 0; var height = 0
    fun post(r: Runnable): Boolean { javax.swing.SwingUtilities.invokeLater(r); return true }
    fun removeCallbacks(r: Runnable) {}   // a notice that came twice does no harm
    fun getLocationOnScreen(at: IntArray) { at[0] = 0; at[1] = 0 }   // menus are laid out inside the window here
    protected open fun onConfigurationChanged(c: android.content.res.Configuration) {}
    open fun onTouchEvent(e: MotionEvent) = false
    open fun onGenericMotionEvent(e: MotionEvent) = false
    @Composable open fun Draw(modifier: Modifier) {}
    open fun gone() {}
}

open class ViewGroup(c: Context) : View(c) {
    fun removeView(v: View) {}
    class LayoutParams(val width: Int, val height: Int) { companion object { const val MATCH_PARENT = -1; const val WRAP_CONTENT = -2 } }
}

class ViewConfiguration { val scaledTouchSlop = 4; companion object { fun get(c: Context) = ViewConfiguration() } }
