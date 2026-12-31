package bench.plugins

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.key.*
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.*
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.*
import androidx.compose.ui.unit.dp
import bench.parts.Txt
import bench.parts.press
import bench.theme.Bench
import bench.theme.Gap
import bench.theme.Palette
import bench.theme.Side
import bench.theme.line

/** Colors by kind of word (color.rs). */
private fun Palette.word(kind: Int): SpanStyle = when (kind) {
    0 -> SpanStyle(signalInk, fontWeight = FontWeight.W600)
    1 -> SpanStyle(good)
    2, 9 -> SpanStyle(info)
    3 -> SpanStyle(ink3, fontStyle = FontStyle.Italic)
    4 -> SpanStyle(ink, fontWeight = FontWeight.W600)
    5 -> SpanStyle(warn)
    7 -> SpanStyle(info, fontWeight = FontWeight.W600)
    8 -> SpanStyle(ink2, fontStyle = FontStyle.Italic)
    else -> SpanStyle(ink2)
}

/** The program text: line numbers, colors, marks under mistakes. All thinking about the text is done by [Maker]. */
@Composable
fun Editor(m: Maker, modifier: Modifier = Modifier) {
    val c = Bench.colors
    val style = Bench.type.code.let { it.copy(color = c.ink, fontSize = it.fontSize * m.zoom, lineHeight = it.lineHeight * m.zoom) }
    val down = rememberScrollState(); val aside = rememberScrollState()
    val measurer = rememberTextMeasurer(256)
    var laid by remember { mutableStateOf<TextLayoutResult?>(null) }
    var window by remember { mutableIntStateOf(0) }
    val focus = remember { FocusRequester() }
    val gap = with(androidx.compose.ui.platform.LocalDensity.current) { 10.dp.toPx() }

    // to a line, from a mistake or a search
    LaunchedEffect(m.jump) {
        val at = m.jump ?: return@LaunchedEffect
        val l = laid ?: return@LaunchedEffect
        val line = l.getLineForOffset(at.coerceIn(0, l.layoutInput.text.length))
        down.animateScrollTo((l.getLineTop(line) - window / 3f).toInt().coerceAtLeast(0))
        aside.animateScrollTo(0)
        if (m.jumpFocus) runCatching { focus.requestFocus() }
        m.jump = null
    }
    val colors = remember(m.spans, c) { m.spans.toStyles(c) }
    val look = remember(colors) {
        VisualTransformation { t -> TransformedText(AnnotatedString(t.text, colors.mapNotNull { r -> if (r.start < t.length) r.copy(end = minOf(r.end, t.length)) else null }), OffsetMapping.Identity) }
    }
    val digits = m.text.text.count { it == '\n' }.let { "${it + 1}".length }.coerceAtLeast(2)
    val numberWidth = remember(digits, style) { measurer.measure("0".repeat(digits), style).size.width }

    Row(modifier.background(c.field).onSizeChanged { window = it.height }.verticalScroll(down)) {
        val lineOf = { y: Float -> laid?.getLineForVerticalPosition(y) }
        Box(Modifier.width(with(androidx.compose.ui.platform.LocalDensity.current) { (numberWidth + 2 * gap).toDp() }).height(with(androidx.compose.ui.platform.LocalDensity.current) { (laid?.size?.height ?: 0).toDp() })
            .background(c.panel).line(c.line, Side.End)
            .pointerInput(m) { detectTapGestures { p -> lineOf(p.y - gap)?.let { m.selectLine(it) } } }
            .drawBehind {
                val l = laid ?: return@drawBehind
                val here = l.getLineForOffset(m.text.selection.end.coerceIn(0, l.layoutInput.text.length))
                val first = l.getLineForVerticalPosition(down.value - gap); val last = l.getLineForVerticalPosition(down.value + window.toFloat())
                for (i in first..last) {
                    val bad = m.problems.firstOrNull { it.line == i + 1 }
                    val top = l.getLineTop(i) + gap
                    if (bad != null) drawRect(if (bad.level == "error") c.bad else c.warn, Offset(0f, top), Size(3.dp.toPx(), l.getLineBottom(i) - l.getLineTop(i)))
                    val t = measurer.measure("${i + 1}", style.copy(color = if (bad?.level == "error") c.bad else if (i == here) c.ink else c.ink3))
                    drawText(t, topLeft = Offset(gap + numberWidth - t.size.width, top))
                }
            })
        Box(Modifier.weight(1f).heightIn(min = with(androidx.compose.ui.platform.LocalDensity.current) { window.toDp() }).horizontalScroll(aside)) {
            BasicTextField(
                m.text, m::typed,
                Modifier.widthIn(min = 240.dp).padding(start = 10.dp, end = 48.dp, top = 10.dp, bottom = 10.dp).focusRequester(focus)
                    .onPreviewKeyEvent { m.onKey(it) }.semantics { contentDescription = "Program text" }
                    .drawBehind { laid?.let { l -> marks(l, m, c, measurerHeight = down.value - gap, window = window) } },
                textStyle = style, cursorBrush = SolidColor(c.signal), visualTransformation = look, onTextLayout = { laid = it },
                keyboardOptions = KeyboardOptions(KeyboardCapitalization.None, autoCorrectEnabled = false, KeyboardType.Ascii),
            )
        }
    }
}

private fun IntArray.toStyles(c: Palette): List<AnnotatedString.Range<SpanStyle>> = (0 until size / 3).map { i -> AnnotatedString.Range(c.word(this[3 * i + 2]), this[3 * i], this[3 * i] + this[3 * i + 1]) }

/** the line of the cursor, what was found, and waves under mistakes */
private fun androidx.compose.ui.graphics.drawscope.DrawScope.marks(l: TextLayoutResult, m: Maker, c: Palette, measurerHeight: Float, window: Int) {
    val n = l.layoutInput.text.length
    val sel = m.text.selection
    if (sel.collapsed) l.getLineForOffset(sel.end.coerceIn(0, n)).let { drawRect(c.hover, Offset(-10.dp.toPx(), l.getLineTop(it)), Size(maxOf(size.width, 4000f), l.getLineBottom(it) - l.getLineTop(it))) }
    val top = l.getLineForVerticalPosition(measurerHeight); val bottom = l.getLineForVerticalPosition(measurerHeight + window)
    val from = l.getLineStart(top); val to = l.getLineEnd(bottom)
    for ((i, f) in m.found.withIndex()) if (f.last >= from && f.first <= to && f.last < n) drawPath(l.getPathForRange(f.first, f.last + 1), if (i == m.foundAt) c.signal.copy(alpha = 0.45f) else c.mainSoft)
    val step = 3.dp.toPx(); val high = 1.6.dp.toPx()
    for (p in m.problems) {
        if (p.end < from || p.start > to || p.start >= n) continue
        val line = l.getLineForOffset(p.start); val end = minOf(p.end, l.getLineEnd(line), n)
        val x0 = l.getHorizontalPosition(p.start, true); val x1 = maxOf(l.getHorizontalPosition(end, true), x0 + 2 * step); val y = l.getLineBottom(line) - high
        val wave = Path().apply { moveTo(x0, y); var x = x0; var up = true; while (x < x1) { x += step; lineTo(x, if (up) y - high else y); up = !up } }
        drawPath(wave, if (p.level == "error") c.bad else c.warn, style = Stroke(1.4.dp.toPx()))
    }
}

/** What a touch keyboard hides, and what could come next. */
@Composable
fun KeyRow(m: Maker, modifier: Modifier = Modifier) {
    val c = Bench.colors
    Column(modifier.background(c.panel).line(c.line, Side.Top)) {
        if (m.suggestions.isNotEmpty()) Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).line(c.line, Side.Bottom), verticalAlignment = Alignment.CenterVertically) {
            for (s in m.suggestions.take(24)) Column(Modifier.press({ m.accept(s) }, label = s.label).heightIn(min = 44.dp).padding(horizontal = 12.dp, vertical = 4.dp), Arrangement.Center) {
                Txt(s.label, style = Bench.type.code.copy(fontWeight = FontWeight.W600), lines = 1)
                if (s.detail.isNotEmpty()) Txt(s.detail, Modifier.widthIn(max = 220.dp), Bench.type.small, c.ink3, 1)
            }
        }
        Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState())) {
            for ((label, name, key) in KEYS) Box(Modifier.press({ m.press(key) }, label = name).defaultMinSize(44.dp, 44.dp).padding(horizontal = 6.dp), Alignment.Center) { Txt(label, style = Bench.type.code.copy(fontSize = Bench.type.value.fontSize), lines = 1) }
        }
    }
}

private val KEYS = listOf(Triple("\u21e5", "Indent", "tab"), Triple("\u21e4", "Indent less", "backtab"), Triple("(", "(", "("), Triple(")", ")", ")"), Triple(":", ":", ":"), Triple("=", "=", "="), Triple("\"", "Quote", "\""), Triple("#", "Note on or off", "comment"),
    Triple("_", "_", "_"), Triple(".", ".", "."), Triple(",", ",", ","), Triple("[", "[", "["), Triple("]", "]", "]"), Triple("{", "{", "{"), Triple("}", "}", "}"), Triple("'", "'", "'"), Triple("+", "+", "+"), Triple("-", "-", "-"), Triple("*", "*", "*"), Triple("/", "/", "/"),
    Triple("<", "<", "<"), Triple(">", ">", ">"), Triple("%", "%", "%"), Triple("\\", "\\", "\\"), Triple("@", "@", "@"))
