package bench.parts

import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import bench.theme.Bench

/** A text. With [lines] set it ends in an ellipsis; the tests fail when that happens where nobody planned it. */
@Composable
fun Txt(
    text: String, modifier: Modifier = Modifier, style: TextStyle = Bench.type.body, color: Color = Bench.colors.ink,
    lines: Int = Int.MAX_VALUE, align: TextAlign = TextAlign.Unspecified,
) = BasicText(text, modifier, style.copy(color = color, textAlign = align), overflow = if (lines == Int.MAX_VALUE) TextOverflow.Clip else TextOverflow.Ellipsis, maxLines = lines)

/** The same for numbers with units (see [numbers]): units get their size here, two thirds of the number and never under 12 sp. */
@Composable
fun Txt(
    text: AnnotatedString, modifier: Modifier = Modifier, style: TextStyle = Bench.type.body, color: Color = Bench.colors.ink,
    lines: Int = Int.MAX_VALUE, align: TextAlign = TextAlign.Unspecified,
) {
    val sized = remember(text, style.fontSize) {
        val units = text.getStringAnnotations(UNIT, 0, text.length)
        if (units.isEmpty()) text else buildAnnotatedString { append(text); for (u in units) addStyle(SpanStyle(fontSize = maxOf(style.fontSize.value * 0.64f, minOf(12f, style.fontSize.value)).sp), u.start, u.end) }
    }
    BasicText(sized, modifier, style.copy(color = color, textAlign = align), overflow = if (lines == Int.MAX_VALUE) TextOverflow.Clip else TextOverflow.Ellipsis, maxLines = lines)
}

/** The name of a page or a panel, found by screen readers as a heading. */
@Composable
fun Title(text: String, modifier: Modifier = Modifier, style: TextStyle = Bench.type.title, color: Color = Bench.colors.ink) =
    Txt(text, modifier.semantics { heading() }, style, color)

/** The name of a section inside a panel. */
@Composable
fun Section(text: String, modifier: Modifier = Modifier) = Txt(text, modifier.semantics { heading() }, Bench.type.small.copy(fontWeight = FontWeight.W600), Bench.colors.ink3)

private const val STICK = "\u00A0"
private const val UNIT = "unit"

/** A number with its unit: the number counts, the unit is small and quiet. Several pairs: "1" to "h", "52" to "min". */
@Composable
fun numbers(vararg parts: Pair<String, String>, quiet: Color = Bench.colors.ink3): AnnotatedString {
    val unit = SpanStyle(fontWeight = FontWeight.W500, color = quiet, letterSpacing = 0.em)
    return buildAnnotatedString {
        parts.forEachIndexed { i, (n, u) ->
            if (i > 0) append(if (parts[i - 1].second.isEmpty() || parts[i - 1].second.length > 2) " " else STICK)
            append(n)
            if (u.isNotEmpty()) { pushStringAnnotation(UNIT, u); withStyle(unit) { append(if (n.isEmpty()) u else STICK + u) }; pop() }
        }
    }
}

@Composable
fun Num(value: String, unit: String = "", modifier: Modifier = Modifier, style: TextStyle = Bench.type.value, color: Color = Bench.colors.ink, quiet: Color = Bench.colors.ink3, align: TextAlign = TextAlign.Unspecified) =
    Txt(numbers(value to unit, quiet = quiet), modifier, style, color, 1, align)

/** A time in minutes as people say it: 47 min, 1 h 52 min, 2 d 3 h. */
fun timeParts(minutes: Int): Array<Pair<String, String>> = when {
    minutes < 60 -> arrayOf("$minutes" to "min")
    minutes < 24 * 60 -> arrayOf("${minutes / 60}" to "h", (minutes % 60).toString().padStart(2, '0') to "min")
    else -> arrayOf("${minutes / 1440}" to "d", "${minutes % 1440 / 60}" to "h")
}

fun timeText(minutes: Int) = timeParts(minutes).joinToString(" ") { "${it.first} ${it.second}" }

@Composable
fun Time(minutes: Int, modifier: Modifier = Modifier, style: TextStyle = Bench.type.value, color: Color = Bench.colors.ink, quiet: Color = Bench.colors.ink3) =
    Txt(numbers(*timeParts(minutes), quiet = quiet), modifier, style, color, 1)
