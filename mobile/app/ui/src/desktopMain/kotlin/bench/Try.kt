package bench

import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Window
import androidx.compose.ui.window.application
import androidx.compose.ui.window.rememberWindowState
import bench.demo.Data
import bench.demo.PretendEngine
import bench.screens.App

/** To try the screens in a window: ./gradlew :ui:tryIt */
fun main() = application {
    Window(::exitApplication, rememberWindowState(width = 1366.dp, height = 768.dp), title = APP_NAME) {
        val scope = rememberCoroutineScope()
        val e = remember { PretendEngine(Data.base(), scope) }
        App(e.s, e, remember { PretendPlatform(wait = false) })
    }
}
