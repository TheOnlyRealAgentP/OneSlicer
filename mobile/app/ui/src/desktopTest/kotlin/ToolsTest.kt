import androidx.compose.ui.graphics.Color
import bench.model.Load
import bench.model.Material
import bench.model.Mode
import bench.scene.P3
import bench.model.Printer
import bench.model.UiState
import bench.screens.toolsFor
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The bar of a phone's plate has the tools the web page has, in each mode. */
class ToolsTest {
    private fun ids(m: Mode) = toolsFor(UiState(mode = m, printer = Printer("p", "P", 0.4f, P3(200f, 200f, 200f), Load.entries[0]), material = Material("m", "PLA", "x", Color.Gray, "grey", 210, 60, ""))).flatten().map { it.id }

    @Test fun aQuarterTurnOverIsThereForEveryone() {
        assertEquals(listOf("add", "turn", "tip", "size", "layflat", "copies", "arrange"), ids(Mode.Easy))
    }

    @Test fun splitAndMirrorFromIntermediateOn() {
        for (id in listOf("split", "mirror")) {
            assertTrue(id !in ids(Mode.Easy), id)
            assertTrue(id in ids(Mode.Intermediate) && id in ids(Mode.Pro), id)
        }
    }
}
