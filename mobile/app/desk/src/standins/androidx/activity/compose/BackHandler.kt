package androidx.activity.compose

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState

/** Back is the Escape key and the mouse's back button here; the handler that came last goes first. */
object BackKeys {
    class Entry(val on: () -> Boolean, val go: () -> Unit)
    private val list = mutableListOf<Entry>()
    fun add(e: Entry) { list += e }
    fun remove(e: Entry) { list -= e }
    val waits get() = list.any { it.on() }
    fun back(): Boolean { val e = list.lastOrNull { it.on() } ?: return false; e.go(); return true }
}

@Composable
fun BackHandler(enabled: Boolean = true, onBack: () -> Unit) {
    val on by rememberUpdatedState(enabled); val go by rememberUpdatedState(onBack)
    val e = remember { BackKeys.Entry({ on }, { go() }) }
    DisposableEffect(e) { BackKeys.add(e); onDispose { BackKeys.remove(e) } }
}
