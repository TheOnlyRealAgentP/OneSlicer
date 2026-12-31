import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.*
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.unit.dp
import bench.PretendPlatform
import bench.parts.NumberField
import bench.platform.LocalPlatform
import bench.theme.BenchTheme
import bench.theme.Look
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * A number is mostly replaced: the first tap takes all of it, so typing replaces it. Who wants to change one digit taps again and has the cursor there.
 * (In 0.14.0 the first tap set the cursor, and typing was put in front of the old number.)
 */
@OptIn(ExperimentalTestApi::class)
class NumberFieldTest {
    private fun SemanticsNode.chosen() = config[SemanticsProperties.TextSelectionRange]
    private fun SemanticsNode.shown() = config[SemanticsProperties.EditableText].text

    private fun field(press: SemanticsNodeInteraction.(Float) -> Unit) = runComposeUiTest {
        var value by mutableStateOf("20.00")
        setContent { CompositionLocalProvider(LocalPlatform provides PretendPlatform()) { BenchTheme(Look()) { Column(Modifier.padding(20.dp)) { NumberField(value, "$", "Price", { t -> t.toDoubleOrNull()?.let { value = t } != null }) } } } }
        val f = onNodeWithContentDescription("Price, $")
        f.press(0.5f); waitForIdle()
        assertEquals(TextRange(0, 5), f.fetchSemanticsNode().chosen(), "the first tap takes the whole number")
        f.performTextInput("17.5"); waitForIdle(); assertEquals("17.5", f.fetchSemanticsNode().shown())
        // again: a tap where the cursor is wanted. Not everything is selected any more, and what is typed goes in between
        f.press(0.96f); waitForIdle(); mainClock.advanceTimeBy(600); waitForIdle()
        val at = f.fetchSemanticsNode().chosen(); assertTrue(at.collapsed, "the next tap sets the cursor: $at"); assertEquals(4, at.start, "at the end, where it was tapped")
        f.performTextInput("9"); waitForIdle(); assertEquals("17.59", f.fetchSemanticsNode().shown())
        f.performImeAction(); waitForIdle(); assertEquals("17.59", value)
    }

    @Test fun mouse() = field { x -> performMouseInput { click(Offset(width * x, height / 2f)) } }
    @Test fun finger() = field { x -> performTouchInput { click(Offset(width * x, height / 2f)) } }
}
