package androidx.activity.compose

import androidx.activity.result.ActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState

class Launcher<I>(private val run: (I) -> Unit) { fun launch(input: I) = run(input) }

/** The system's file dialogs ([desk.FileDialogs]); the answer comes back on the user interface's thread. */
@Composable
fun <I, O> rememberLauncherForActivityResult(contract: ActivityResultContracts.Contract<I, O>, onResult: (O) -> Unit): Launcher<I> {
    val then by rememberUpdatedState(onResult)
    return remember(contract::class) { Launcher { i -> contract.run(i) { o -> javax.swing.SwingUtilities.invokeLater { then(o) } } } }
}
