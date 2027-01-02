package bench.parts

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import bench.icons.Ico
import bench.icons.Icons
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Gap
import bench.theme.Side
import bench.theme.line

/** The well a value sits in. */
@Composable
private fun Modifier.well(edge: Color, on: Boolean): Modifier =
    background(Bench.colors.field, Corner.control).border(if (on) 1.5.dp else 1.dp, edge, Corner.control)

/**
 * A number. Tap to type; arrow keys go up and down by [step]. [onCommit] gets the text when it is done; what it does not
 * accept (returns false) stays, marked, with the last good value one Escape away.
 */
@Composable
fun NumberField(
    value: String, unit: String, name: String, onCommit: (String) -> Boolean, modifier: Modifier = Modifier, step: ((up: Boolean) -> Unit)? = null,
    enabled: Boolean = true, changed: Boolean = false, width: Dp? = 116.dp, height: Dp = 40.dp, style: TextStyle = Bench.type.strong, free: Boolean = false,
    /** Enter counts also when the number is the one that was there: a measured size becomes a wanted one */
    always: Boolean = false,
    /** the text goes out as it was typed: money is read with the signs of the country */
    asTyped: Boolean = false,
    /** what was typed counts also when the page is left with the field still open */
    keep: Boolean = false,
) {
    fun out(t: String) = t.trim().let { if (asTyped) it else it.replace(',', '.') }
    val c = Bench.colors
    val i = remember { MutableInteractionSource() }
    val focused by i.collectIsFocusedAsState()
    val over by i.collectIsHoveredAsState()
    val focus = LocalFocusManager.current
    val keys = androidx.compose.ui.platform.LocalInputModeManager.current
    var text by remember(value) { mutableStateOf(TextFieldValue(value, if (focused) TextRange(0, value.length) else TextRange.Zero)) }
    var wrong by remember(value) { mutableStateOf(false) }
    LaunchedEffect(focused) {
        if (focused) text = text.copy(selection = TextRange(0, text.text.length))
        else if (text.text != value) wrong = !onCommit(out(text.text))
    }
    if (keep) { val last by androidx.compose.runtime.rememberUpdatedState { if (focused && !wrong && text.text != value) onCommit(out(text.text)) }; androidx.compose.runtime.DisposableEffect(Unit) { onDispose { last() } } }
    val edge = when { !enabled -> c.line; wrong -> c.bad; focused -> c.signal; over -> c.ink2; else -> c.edge }
    // the text itself is a small thing to hit: a touch anywhere in the frame, also on the unit, means the field
    val into = remember { androidx.compose.ui.focus.FocusRequester() }
    val whole = if (enabled) Modifier.pointerInput(Unit) { detectTapGestures { into.requestFocus() } } else Modifier
    Row(modifier.room(0.dp).then(if (width != null) Modifier.width(width) else Modifier.fillMaxWidth()).then(whole).well(edge, focused || wrong).mark(changed && !focused, c.signal, Side.Start, 3.dp).heightIn(min = height), verticalAlignment = Alignment.CenterVertically) {
        // the first click takes the whole number, so that typing replaces it; the field itself would set its cursor there and end that. The next click sets it.
        val first = if (enabled && !focused) Modifier.pointerInput(Unit) { awaitEachGesture { awaitFirstDown(pass = PointerEventPass.Initial).consume(); waitForUpOrCancellation(PointerEventPass.Initial)?.let { it.consume(); into.requestFocus() } } } else Modifier
        BasicTextField(
            text, { text = it; wrong = false },
            Modifier.weight(1f).then(first).padding(start = 8.dp).focusRequester(into).semantics { contentDescription = if (unit.isEmpty()) name else "$name, $unit" }.onPreviewKeyEvent {
                when {
                    it.type != KeyEventType.KeyDown -> false
                    it.key == Key.DirectionUp && step != null -> { step(true); true }
                    it.key == Key.DirectionDown && step != null -> { step(false); true }
                    it.key == Key.Escape -> { text = TextFieldValue(value); wrong = false; focus.clearFocus(); true }
                    else -> false
                }
            },
            enabled = enabled, singleLine = true, interactionSource = i, cursorBrush = SolidColor(c.signal),
            textStyle = style.copy(color = if (enabled) c.ink else c.inkOff, textAlign = TextAlign.End),
            keyboardOptions = KeyboardOptions(keyboardType = if (free) KeyboardType.Text else KeyboardType.Decimal, imeAction = ImeAction.Done),
            // with a real keyboard the field stays where it is, ready for the next number; on glass it is done
            keyboardActions = KeyboardActions(onDone = {
                if (keys.inputMode == androidx.compose.ui.input.InputMode.Keyboard) { if (always || text.text != value) wrong = !onCommit(out(text.text)); text = text.copy(selection = TextRange(0, text.text.length)) }
                else { if (always && text.text == value) onCommit(value); focus.clearFocus() }
            }),
        )
        if (unit.isNotEmpty()) Txt(unit, Modifier.padding(start = 4.dp), Bench.type.small, c.ink3, 1)
        Spacer(Modifier.width(10.dp))
    }
}

/** A number with a key on each side: for values one nudges. */
@Composable
fun StepField(value: String, unit: String, name: String, onStep: (up: Boolean) -> Unit, onCommit: (String) -> Boolean, modifier: Modifier = Modifier, changed: Boolean = false, width: Dp = 172.dp) {
    val c = Bench.colors
    Row(modifier.room(0.dp).width(width).well(c.edge, false).mark(changed, c.signal, Side.Start, 3.dp).height(40.dp), verticalAlignment = Alignment.CenterVertically) {
        StepKey(Icons.Minus, "$name: less") { onStep(false) }
        Box(Modifier.weight(1f).fillMaxHeight().line(c.line, Side.Start, Side.End), Alignment.Center) {
            Row(verticalAlignment = Alignment.CenterVertically) { Num(value, unit, style = Bench.type.strong) }
        }
        StepKey(Icons.Plus, "$name: more") { onStep(true) }
    }
}

@Composable
private fun StepKey(icon: ImageVector, label: String, onClick: () -> Unit) =
    Box(Modifier.press(onClick, label = label, shape = Corner.mark).width(44.dp).fillMaxHeight(), Alignment.Center) { Ico(icon, size = 18.dp, color = Bench.colors.ink2) }

/** One of several values: shows the chosen one, opens the list. */
@Composable
fun Pick(value: String, onClick: () -> Unit, modifier: Modifier = Modifier, name: String? = null, changed: Boolean = false, enabled: Boolean = true, lead: (@Composable () -> Unit)? = null, note: String? = null, min: Dp = 40.dp, lines: Int = 1) {
    val c = Bench.colors
    Row(
        modifier.room(0.dp).press(onClick, label = name?.let { "$it: $value" }, enabled = enabled, fill = c.field, edge = if (enabled) c.edge else c.line).mark(changed, c.signal, Side.Start, 3.dp)
            .heightIn(min = min).padding(start = 10.dp, end = 8.dp, top = 4.dp, bottom = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (lead != null) { lead(); Spacer(Modifier.width(10.dp)) }
        Column(Modifier.weight(1f)) {
            Txt(value, style = if (lines > 1) Bench.type.table else Bench.type.strong, color = if (enabled) c.ink else c.inkOff, lines = lines)
            if (note != null) Txt(note, style = Bench.type.note, color = c.ink2, lines = 1)
        }
        Spacer(Modifier.width(Gap.xs))
        Ico(Icons.Down, size = 18.dp, color = c.ink3)
    }
}

/** A short text. It is taken when the field is left or with Enter, with [live] also while it is typed. [own]: the keyboard neither learns nor corrects it, and it is taken as it is. */
@Composable
fun TextField(value: String, name: String, onCommit: (String) -> Boolean, modifier: Modifier = Modifier, enabled: Boolean = true, changed: Boolean = false, hint: String = "Empty", live: Boolean = false, keep: Boolean = false, own: Boolean = false) {
    fun said(t: String) = if (own) t else t.trim()
    val c = Bench.colors
    val i = remember { MutableInteractionSource() }
    val focused by i.collectIsFocusedAsState()
    val focus = LocalFocusManager.current
    var text by if (live) remember { mutableStateOf(value) } else remember(value) { mutableStateOf(value) }
    LaunchedEffect(focused) { if (!focused && text != value && !onCommit(said(text))) text = value }
    if (keep) { val last by androidx.compose.runtime.rememberUpdatedState { if (focused && text != value) onCommit(said(text)) }; androidx.compose.runtime.DisposableEffect(Unit) { onDispose { last() } } }
    if (live) {
        // what comes back while somebody types is older than what is in the field
        LaunchedEffect(value, focused) { if (!focused) text = value }
        LaunchedEffect(text) { if (focused && text != value && text.isNotBlank()) { kotlinx.coroutines.delay(200); onCommit(said(text)) } }
    }
    Row(modifier.room(0.dp).well(if (focused) c.signal else if (enabled) c.edge else c.line, focused).mark(changed && !focused, c.signal, Side.Start, 3.dp).heightIn(min = 34.dp).padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.weight(1f), Alignment.CenterStart) {
            if (text.isEmpty() && !focused) Txt(hint, style = Bench.type.body, color = c.ink3, lines = 1)
            BasicTextField(text, { text = it }, Modifier.fillMaxWidth().semantics { contentDescription = name }, enabled = enabled, singleLine = true, interactionSource = i, textStyle = Bench.type.body.copy(color = if (enabled) c.ink else c.inkOff),
                cursorBrush = SolidColor(c.signal), keyboardOptions = if (own) KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Password, imeAction = ImeAction.Done) else KeyboardOptions(imeAction = ImeAction.Done), keyboardActions = KeyboardActions(onDone = { focus.clearFocus() }))
        }
    }
}

/** A field of a form with a button of its own: every key counts at once. */
@Composable
fun FormField(text: String, name: String, onText: (String) -> Unit, modifier: Modifier = Modifier, unit: String = "", number: Boolean = false, wrong: Boolean = false, hint: String = "") {
    val c = Bench.colors; val i = remember { MutableInteractionSource() }; val focused by i.collectIsFocusedAsState(); val into = remember { androidx.compose.ui.focus.FocusRequester() }; val focus = LocalFocusManager.current
    Row(modifier.room(0.dp).pointerInput(Unit) { detectTapGestures { into.requestFocus() } }.well(when { wrong -> c.bad; focused -> c.signal; else -> c.edge }, focused || wrong).heightIn(min = 40.dp).padding(horizontal = 10.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.weight(1f), if (number) Alignment.CenterEnd else Alignment.CenterStart) {
            if (text.isEmpty() && hint.isNotEmpty()) Txt(hint, style = Bench.type.body, color = c.ink3, lines = 1)
            BasicTextField(text, onText, Modifier.fillMaxWidth().focusRequester(into).semantics { contentDescription = if (unit.isEmpty()) name else "$name, $unit" }, singleLine = true, interactionSource = i, cursorBrush = SolidColor(c.signal),
                textStyle = Bench.type.strong.copy(color = c.ink, textAlign = if (number) TextAlign.End else TextAlign.Start), keyboardOptions = KeyboardOptions(keyboardType = if (number) KeyboardType.Decimal else KeyboardType.Text, imeAction = ImeAction.Done), keyboardActions = KeyboardActions(onDone = { focus.clearFocus() }))
        }
        if (unit.isNotEmpty()) Txt(unit, Modifier.padding(start = 4.dp), Bench.type.small, c.ink3, 1)
    }
}

@Composable
fun SearchField(text: String, onText: (String) -> Unit, hint: String, modifier: Modifier = Modifier, keys: String? = null, onClear: (() -> Unit)? = null) {
    val c = Bench.colors
    val i = remember { MutableInteractionSource() }
    val focused by i.collectIsFocusedAsState()
    Row(modifier.room(0.dp).well(if (focused) c.signal else c.edge, focused).heightIn(min = 40.dp).padding(start = 10.dp), verticalAlignment = Alignment.CenterVertically) {
        Ico(Icons.Search, size = 18.dp, color = c.ink3)
        Spacer(Modifier.width(Gap.s))
        Box(Modifier.weight(1f), Alignment.CenterStart) {
            if (text.isEmpty()) Txt(hint, style = Bench.type.body, color = c.ink3, lines = 1)
            BasicTextField(text, onText, Modifier.fillMaxWidth().semantics { contentDescription = hint }, singleLine = true, interactionSource = i,
                textStyle = Bench.type.body.copy(color = c.ink), cursorBrush = SolidColor(c.signal), keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search))
        }
        if (text.isNotEmpty() && onClear != null) IconBtn(Icons.Close, "Clear the search", onClear, size = 36.dp, color = c.ink2)
        else if (keys != null) { Keys(keys); Spacer(Modifier.width(Gap.s)) }
        else Spacer(Modifier.width(10.dp))
    }
}

/** A key on the keyboard. */
@Composable
fun Keys(text: String, modifier: Modifier = Modifier) = Txt(text, modifier.border(Bench.outline, Bench.colors.line, Corner.mark).padding(horizontal = 5.dp, vertical = 1.dp), Bench.type.small, Bench.colors.ink3, 1)

/** Text of several lines, for code and notes. */
@Composable
fun CodeField(text: String, onText: (String) -> Unit, name: String, modifier: Modifier = Modifier, numbers: Boolean = true) {
    val c = Bench.colors
    Row(modifier.well(c.edge, false).padding(vertical = Gap.s)) {
        if (numbers) Txt((1..text.count { it == '\n' } + 1).joinToString("\n"), Modifier.padding(start = 10.dp, end = 10.dp), Bench.type.code, c.ink3, align = TextAlign.End)
        BasicTextField(text, onText, Modifier.weight(1f).padding(end = 10.dp).semantics { contentDescription = name }, textStyle = Bench.type.code.copy(color = c.ink), cursorBrush = SolidColor(c.signal))
    }
}

/** Keys for a number on a touch screen: they cover less than the system's keyboard and know the unit. */
@Composable
fun NumberPad(value: String, unit: String, name: String, onKey: (String) -> Unit, onSet: () -> Unit, modifier: Modifier = Modifier, hint: String? = null, setText: String = "Set") {
    val c = Bench.colors
    Column(modifier.width(264.dp).background(c.raised, Corner.card).border(Bench.outline, c.edge, Corner.card).padding(Gap.m)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Txt(name, Modifier.weight(1f), Bench.type.strong)
            if (hint != null) Txt(hint, style = Bench.type.small, color = c.ink3)
        }
        Row(Modifier.padding(vertical = Gap.s).fillMaxWidth().well(c.signal, true).heightIn(min = 48.dp).padding(horizontal = Gap.m), horizontalArrangement = Arrangement.End, verticalAlignment = Alignment.CenterVertically) {
            Num(value, unit, style = Bench.type.read)
        }
        for (row in listOf("789÷", "456×", "123−", ".0⌫+")) Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            for (k in row) {
                val digit = k.isDigit() || k == '.'
                Box(
                    Modifier.weight(1f).padding(vertical = 2.dp).press({ onKey(k.toString()) }, label = when (k) { '⌫' -> "Delete"; '÷' -> "Divided by"; '×' -> "Times"; '−' -> "Minus"; '+' -> "Plus"; '.' -> "Point"; else -> null },
                        fill = if (digit) c.panel else Color.Transparent, edge = c.line).height(46.dp),
                    Alignment.Center,
                ) { if (k == '⌫') Ico(Icons.Back, size = 20.dp) else Txt(k.toString(), style = Bench.type.value, color = if (digit) c.ink else c.ink2) }
            }
        }
        Spacer(Modifier.height(Gap.s))
        MainAction(setText, onSet, Modifier.fillMaxWidth().widthIn(min = 100.dp))
    }
}

/** What is around it ends above the keyboard already, and scrolls. */
val LocalKeysMinded = androidx.compose.runtime.staticCompositionLocalOf { false }

/** A list that scrolls ends above the screen keyboard, wherever it ends itself: then the field one types in moves into sight. */
@Composable
fun Modifier.overKeys(): Modifier {
    if (LocalKeysMinded.current) return this
    val d = androidx.compose.ui.platform.LocalDensity.current
    val keys = WindowInsets.ime.getBottom(d)
    var under by remember { androidx.compose.runtime.mutableIntStateOf(0) }
    return onGloballyPositioned { var root = it; while (true) root = root.parentLayoutCoordinates ?: break; under = (root.size.height - it.positionInRoot().y - it.size.height).toInt() }
        .padding(bottom = with(d) { (keys - under).coerceAtLeast(0).toDp() })
}

/** The same for a box that hangs from its top and is only as tall as what is in it: it reaches down to the keyboard and no further. */
@Composable
fun Modifier.downToKeys(): Modifier {
    val d = androidx.compose.ui.platform.LocalDensity.current
    val keys = WindowInsets.ime.getBottom(d)
    var room by remember { androidx.compose.runtime.mutableIntStateOf(0) }
    val here = onGloballyPositioned { var root = it; while (true) root = root.parentLayoutCoordinates ?: break; room = (root.size.height - it.positionInRoot().y).toInt() }
    return if (keys > 0 && room > 0) here.heightIn(max = with(d) { (room - keys).coerceAtLeast(0).toDp() }) else here
}
