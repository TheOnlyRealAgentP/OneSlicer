package bench.icons

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/**
 * The app's mark, "Sliced O": an O, cut once and shifted along the cut; one half is still lines, the other the finished
 * part in the main color. All its forms come from one drawing, lookkit/src/bin/logo.rs.
 */
private object Mark {
    private fun path(d: String): Path = PathParser().parsePathString(d).toPath()
    val full by lazy { path(MarkPaths.LINES) to path(MarkPaths.PART) }
    /** two broad lines: three would run together */
    val small by lazy { path(MarkPaths.SMALL_LINES) to path(MarkPaths.SMALL_PART) }
}

fun DrawScope.drawMark(ink: Color, lit: Color, at: Offset = Offset.Zero, side: Float = size.minDimension) {
    val (lines, part) = if (side < 40f) Mark.small else Mark.full
    withTransform({ translate(at.x, at.y); scale(side / 24f, side / 24f, Offset.Zero) }) { drawPath(lines, ink); drawPath(part, lit) }
}

/** On a light ground [ink] is dark; for one color give the same twice. */
@Composable
fun AppMark(modifier: Modifier = Modifier, size: Dp = 24.dp, ink: Color, lit: Color) = Canvas(modifier.size(size)) { drawMark(ink, lit) }
