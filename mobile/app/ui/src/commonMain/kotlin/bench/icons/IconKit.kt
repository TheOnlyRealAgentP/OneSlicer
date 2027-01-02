package bench.icons

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.VectorPath
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.graphics.vector.rememberVectorPainter
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import bench.theme.Bench
import bench.theme.LocalForm

/** An icon from its outlines: "f" filled (the part), "s" line with sharp corners (what is done to it), "l" line of an ordinary icon. */
internal fun icon(name: String, vararg parts: String): Lazy<ImageVector> = lazy(LazyThreadSafetyMode.NONE) {
    val any = SolidColor(Color.Black)   // painted over with the color of the place
    ImageVector.Builder(name, 24.dp, 24.dp, 24f, 24f).apply {
        for (p in parts) {
            val nodes = addPathNodes(p.substring(2))
            when (p[0]) {
                'f' -> addPath(nodes, pathFillType = PathFillType.EvenOdd, fill = any)
                's' -> addPath(nodes, stroke = any, strokeLineWidth = 1.75f, strokeLineCap = StrokeCap.Butt, strokeLineJoin = StrokeJoin.Miter)
                'l' -> addPath(nodes, stroke = any, strokeLineWidth = 1.6f, strokeLineCap = StrokeCap.Square, strokeLineJoin = StrokeJoin.Round)
                else -> error("icon $name: unknown part ${p[0]}")
            }
        }
    }.build()
}

private val weighed = HashMap<Pair<ImageVector, Float>, ImageVector>()
/** The same icon with thinner or bolder strokes; what is filled stays. */
private fun weighed(icon: ImageVector, weight: Float): ImageVector = if (weight == 1f) icon else weighed.getOrPut(icon to weight) {
    ImageVector.Builder(icon.name, icon.defaultWidth, icon.defaultHeight, icon.viewportWidth, icon.viewportHeight).apply {
        for (n in icon.root) if (n is VectorPath) addPath(n.pathData, n.pathFillType, n.name, n.fill, n.fillAlpha, n.stroke, n.strokeAlpha, n.strokeLineWidth * weight, n.strokeLineCap, n.strokeLineJoin, n.strokeLineMiter)
    }.build()
}

/** An icon. [label] says what it means when no text next to it does; leave it out beside a text. */
@Composable
fun Ico(icon: ImageVector, modifier: Modifier = Modifier, size: Dp = 24.dp, color: Color = Bench.colors.ink, label: String? = null) =
    Image(rememberVectorPainter(weighed(icon, LocalForm.current.icons)), label, modifier.size(size), colorFilter = ColorFilter.tint(color))
