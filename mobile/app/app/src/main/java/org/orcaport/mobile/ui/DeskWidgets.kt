package org.orcaport.mobile.ui

import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.contentDescription
import bench.model.Units
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** The desktop widget palette (StateColor / Label / ComboBox / TextInput / CheckBox, light and dark). */
data class DeskColors(
    val panel: Color, val header: Color, val border: Color, val borderFocus: Color, val text: Color, val textDim: Color,
    val textDisabled: Color, val field: Color, val fieldDisabled: Color, val selection: Color, val accent: Color, val modified: Color,
)

val DeskLight = DeskColors(Color.White, Color(0xFFF1F1F1), Color(0xFFDBDBDB), Color(0xFF009688), Color(0xFF262E30), Color(0xFF6B6A6A),
    Color(0xFFACACAC), Color.White, Color(0xFFF0F0F0), Color(0xFFBFE1DE), Color(0xFF009688), Color(0xFFF1754E))
val DeskDark = DeskColors(Color(0xFF2D2D31), Color(0xFF36363B), Color(0xFF4D4D54), Color(0xFF009688), Color(0xFFEFEFF0), Color(0xFFB2B3B5),
    Color(0xFF6B6B6F), Color(0xFF2D2D31), Color(0xFF36363B), Color(0xFF305C58), Color(0xFF009688), Color(0xFFF1754E))

@Composable
fun desk(): DeskColors = Skin.colors?.let { p -> DeskColors(p.panel, p.raised, p.edge, p.signal, p.ink, p.ink2, p.inkOff, p.field, p.raised, p.mainSoft, p.signal, p.warn) }
    ?: if (isSystemInDarkTheme()) DeskDark else DeskLight

/** Label::Body_14 etc. in Orca's font */
@Composable
fun deskText(size: Int = 14, weight: FontWeight = FontWeight.Normal, color: Color = desk().text) =
    TextStyle(fontFamily = LocalDeskFont.current ?: OrcaAssets.font, fontSize = (size * Skin.textScale).sp, fontWeight = weight, color = color)

/** Sidebar title bar: icon, title and the bordered tool buttons on the right (Plater Sidebar m_panel_*_title). */
@Composable
fun SectionTitle(icon: String, title: String, actions: @Composable RowScope.() -> Unit = {}) {
    val c = desk()
    Row(Modifier.fillMaxWidth().background(c.header).height(48.dp).padding(horizontal = 10.dp), verticalAlignment = Alignment.CenterVertically) {
        BoxedIcon(icon, null) {}
        Text(tr(title), Modifier.weight(1f).padding(start = 10.dp), style = deskText(15), maxLines = 1, overflow = TextOverflow.Ellipsis)
        actions()
    }
}

/** ScalableButton drawn in a rounded, bordered box (the sidebar's 32 px tool buttons). */
@Composable
fun BoxedIcon(icon: String, tooltip: String?, size: Dp = 34.dp, enabled: Boolean = true, onClick: () -> Unit) {
    val c = desk()
    Box(Modifier.padding(horizontal = 3.dp).size(size).clip(RoundedCornerShape(Skin.corner(4.dp))).background(c.panel)
        .border(Skin.line, c.border, RoundedCornerShape(Skin.corner(4.dp))).clickable(enabled = enabled, onClick = onClick).then(if (tooltip != null) Modifier.semantics { contentDescription = tooltip } else Modifier), Alignment.Center) {
        OrcaIcon(icon, size * 0.62f, alpha = if (enabled) 1f else 0.4f)
    }
}

/** ComboBox: the dropdown arrow on the left, as Orca's wx ComboBox draws it. */
@Composable
fun DeskCombo(
    text: String, modifier: Modifier = Modifier, enabled: Boolean = true, height: Dp = 36.dp, textColor: Color? = null,
    leading: (@Composable () -> Unit)? = null, onClick: () -> Unit,
) {
    val c = desk()
    Row(modifier.height(height).clip(RoundedCornerShape(Skin.corner(4.dp))).background(if (enabled) c.field else c.fieldDisabled)
        .border(Skin.line, c.border, RoundedCornerShape(Skin.corner(4.dp))).clickable(enabled = enabled, onClick = onClick).padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically) {
        OrcaIcon("drop_down", 12.dp, alpha = if (enabled) 0.8f else 0.4f)
        Spacer(Modifier.width(8.dp))
        if (leading != null) { leading(); Spacer(Modifier.width(6.dp)) }
        Text(text, Modifier.weight(1f), style = deskText(14, color = textColor ?: if (enabled) c.text else c.textDisabled), maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/** A ComboBox with its choices in a popup list. */
@Composable
fun DeskChoice(labels: List<String>, selected: Int, modifier: Modifier = Modifier, enabled: Boolean = true, display: String? = null, /** a small picture before each of them */ lead: (@Composable (Int) -> Unit)? = null, onSelect: (Int) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box(modifier) {
        DeskCombo(display ?: labels.getOrElse(selected) { "" }, Modifier.fillMaxWidth(), enabled) { open = true }
        DropdownMenu(open, { open = false }) {
            labels.forEachIndexed { i, l ->
                DropdownMenuItem(text = { Text(l, style = deskText(14, color = if (i == selected) desk().accent else desk().text)) }, onClick = { open = false; onSelect(i) }, leadingIcon = lead?.let { { it(i) } })
            }
        }
    }
}

/** ::CheckBox (check_on / check_off artwork) */
@Composable
fun DeskCheck(checked: Boolean, enabled: Boolean = true, onChange: (Boolean) -> Unit) {
    val icon = when { !enabled && checked -> "check_on_disabled"; !enabled -> "check_off_disabled"; checked -> "check_on"; else -> "check_off" }
    Box(Modifier.size(36.dp).clickable(enabled = enabled) { onChange(!checked) }, Alignment.Center) { OrcaIcon(icon, 20.dp, darkVariant = false) }
}

/** the cross at the end of a dialog's title */
@Composable
fun CloseKey(color: Color, onClose: () -> Unit) = Box(Modifier.size(44.dp).clip(RoundedCornerShape(Skin.corner(4.dp))).semantics { contentDescription = "Close" }.clickable(onClick = onClose), Alignment.Center) {
    bench.icons.Ico(bench.icons.Icons.Close, size = 20.dp, color = color)
}

/** What is typed into a field, for the keyboard: [Words] may be corrected; an address, a name of a printer or a user is taken [AsTyped]; a [Secret] is neither suggested nor learned. */
enum class Typed(val keys: KeyboardOptions) {
    Words(KeyboardOptions.Default), Address(KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Uri)), AsTyped(KeyboardOptions(autoCorrectEnabled = false)),
    Secret(KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Password))
}

/** A field for a password: dots, and an eye that shows it. */
@Composable
fun DeskPassword(value: String, enabled: Boolean, modifier: Modifier = Modifier, name: String? = null, onCommit: (String) -> Unit) {
    var shown by remember { mutableStateOf(false) }
    Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        DeskInput(value, enabled, false, Modifier.weight(1f), name = name, typed = Typed.Secret, dots = !shown, onCommit = onCommit)
        Box(Modifier.padding(start = 4.dp).size(44.dp).clip(RoundedCornerShape(Skin.corner(4.dp))).semantics { contentDescription = if (shown) "Hide the password" else "Show the password" }.clickable(enabled = enabled) { shown = !shown }, Alignment.Center) {
            bench.icons.Ico(if (shown) bench.icons.Icons.Hidden else bench.icons.Icons.Eye, size = 20.dp, color = desk().textDim)
        }
    }
}

/** TextInput: a bordered field with the unit (sidetext) inside on the right; commits on Done / focus loss. */
@Composable
fun DeskInput(
    value: String, enabled: Boolean, numeric: Boolean, modifier: Modifier = Modifier, sidetext: String? = null,
    singleLine: Boolean = true, mono: Boolean = false, placeholder: String? = null, onType: ((String) -> Unit)? = null, name: String? = null, typed: Typed = Typed.Words, dots: Boolean = false, onCommit: (String) -> Unit,
) {
    val c = desk()
    var text by remember(value) { mutableStateOf(value) }
    var focused by remember { mutableStateOf(false) }
    val focus = LocalFocusManager.current
    Row(modifier.heightIn(min = 36.dp).clip(RoundedCornerShape(Skin.corner(4.dp))).background(if (enabled) c.field else c.fieldDisabled)
        .border(Skin.line, if (focused) c.borderFocus else c.border, RoundedCornerShape(Skin.corner(4.dp))).padding(horizontal = 8.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically) {
        BasicTextField(text, { text = it; onType?.invoke(it) }, Modifier.weight(1f).then(if (name != null) Modifier.semantics { contentDescription = name } else Modifier).onFocusChanged {
            if (focused && !it.isFocused && text != value) onCommit(text)
            focused = it.isFocused
        }.onPreviewKeyEvent { e ->
            // a hardware Enter commits here and stops: otherwise its key up activates whatever takes the focus next
            if (singleLine && (e.key == Key.Enter || e.key == Key.NumPadEnter)) {
                if (e.type == KeyEventType.KeyUp) focus.clearFocus()   // on the key up: the up would otherwise reach the next focus
                true
            } else false
        }, enabled = enabled, singleLine = singleLine,
            textStyle = if (mono) monoStyle.copy(color = if (enabled) c.text else c.textDisabled) else deskText(14, color = if (enabled) c.text else c.textDisabled),
            cursorBrush = SolidColor(c.accent),
            visualTransformation = if (dots) androidx.compose.ui.text.input.PasswordVisualTransformation() else androidx.compose.ui.text.input.VisualTransformation.None,
            keyboardOptions = (if (numeric) KeyboardOptions(keyboardType = KeyboardType.Decimal) else typed.keys).copy(imeAction = if (singleLine) ImeAction.Done else ImeAction.Default),
            keyboardActions = KeyboardActions(onDone = { focus.clearFocus() }),
            decorationBox = { inner ->   // wxTextCtrl::SetHint
                Box {
                    if (text.isEmpty() && placeholder != null) Text(placeholder, style = deskText(14, color = c.textDim), maxLines = 1)
                    inner()
                }
            })
        if (!sidetext.isNullOrEmpty()) Text(sidetext, Modifier.padding(start = 4.dp), style = deskText(12, color = c.textDim), maxLines = 1)
    }
}

/**
 * A length: shown in the unit that is set, taken with any unit (25.4mm, 1in, 1 1/2), given back in mm. What is only looked
 * at or passed through is never sent. What is no length goes back to the last good value.
 */
@Composable
fun LengthInput(mm: Double, modifier: Modifier = Modifier, enabled: Boolean = true, places: Int = 2, short: Boolean = false, unit: Boolean = true, placeholder: String? = null, name: String? = null, onCommit: (Double) -> Unit) {
    val inches = Units.inches
    var again by remember { mutableIntStateOf(0) }
    key(again, inches) {
        DeskInput(if (short) Units.short(mm, places).replace('−', '-') else Units.field(mm, places), enabled, !inches, modifier, if (unit) Units.name else null, placeholder = placeholder, name = name?.let { "$it, ${Units.name}" }) { t ->
            // the text belongs to the unit it was typed in, also when the switch took the focus away
            val v = Units.read(t, inches)
            if (v == null) again++ else onCommit(v)
        }
    }
}

/** One tap from mm to inches and back, small enough for the head of a panel. */
@Composable
fun UnitChip(app: org.orcaport.mobile.AppState, modifier: Modifier = Modifier) {
    val c = desk()
    Box(modifier.size(36.dp, 32.dp).clip(RoundedCornerShape(Skin.corner(4.dp))).border(Skin.line, c.border, RoundedCornerShape(Skin.corner(4.dp)))
        .semantics { contentDescription = if (Units.inches) "Sizes in inches. Change to mm" else "Sizes in mm. Change to inches" }.clickable { app.inches(!Units.inches) }, Alignment.Center) {
        Text(Units.name, style = deskText(12, androidx.compose.ui.text.font.FontWeight.SemiBold))
    }
}

/** SwitchButton (Global | Objects in the process title bar) */
@Composable
fun DeskSwitch(left: String, right: String, rightSelected: Boolean, onChange: (Boolean) -> Unit) {
    val c = desk()
    Row(Modifier.height(30.dp).clip(RoundedCornerShape(if (Skin.on) Skin.corner(3.dp) else 15.dp)).background(c.selection.copy(alpha = 0.5f)).border(Skin.line, c.border, RoundedCornerShape(if (Skin.on) Skin.corner(3.dp) else 15.dp)).padding(2.dp)) {
        for ((i, l) in listOf(left, right).withIndex()) {
            val sel = (i == 1) == rightSelected
            Box(Modifier.fillMaxHeight().clip(RoundedCornerShape(if (Skin.on) Skin.corner(2.dp) else 13.dp)).background(if (sel) OrcaColors.fill else Color.Transparent)
                .clickable { onChange(i == 1) }.padding(horizontal = 12.dp), Alignment.Center) {
                Text(tr(l), style = deskText(12, color = if (sel) OrcaColors.onAccent else c.textDim))
            }
        }
    }
}

/** the settings group header: icon, bold title and a rule to the right (OptionsGroup / StaticLine) */
@Composable
fun GroupTitle(icon: String, title: String) {
    val c = desk()
    Row(Modifier.fillMaxWidth().padding(start = 8.dp, end = 8.dp, top = 12.dp, bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        if (icon.isNotEmpty() && !Skin.on) { OrcaIcon(icon, 22.dp); Spacer(Modifier.width(8.dp)) }
        Text(tr(title), style = if (Skin.on) deskText(12, FontWeight.SemiBold, desk().textDim) else deskText(14, FontWeight.Bold))
        Box(Modifier.padding(start = 10.dp).weight(1f).height(1.dp).background(c.border))
    }
}
