package bench.parts

import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.focusable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.pointer.PointerIcon
import androidx.compose.ui.input.pointer.pointerHoverIcon
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import bench.theme.Bench
import bench.theme.Corner

/** The ring around what the keyboard is on. Never shown for a finger. */
fun Modifier.keyRing(on: Boolean, color: Color, inset: Dp = 2.dp, width: Dp = 2.dp, corner: Dp = 3.dp): Modifier = if (!on) this else drawWithContent {
    drawContent()
    val i = inset.toPx() + width.toPx() / 2
    drawRoundRect(color, Offset(i, i), Size(size.width - 2 * i, size.height - 2 * i), CornerRadius(corner.toPx()), style = Stroke(width.toPx()))
}

/**
 * Everything that can be pressed: colors for resting, under the pointer and pressed, a ring for the keyboard, a hand for
 * the mouse, and what screen readers say. [label] names it when it has no text of its own.
 */
@Composable
fun Modifier.press(
    onClick: () -> Unit,
    label: String? = null,
    role: Role = Role.Button,
    enabled: Boolean = true,
    selected: Boolean? = null,
    state: String? = null,
    fill: Color = Color.Transparent,
    hover: Color = Bench.colors.hover,
    pressed: Color = Bench.colors.press,
    edge: Color = Color.Transparent,
    edgeWidth: Dp = 1.dp,
    shape: Shape = Corner.control,
    ring: Color = Bench.colors.signal,
    onLong: (() -> Unit)? = null,
    interaction: MutableInteractionSource = remember { MutableInteractionSource() },
): Modifier {
    val isHovered by interaction.collectIsHoveredAsState()
    val isPressed by interaction.collectIsPressedAsState()
    val isFocused by interaction.collectIsFocusedAsState()
    val keys = LocalInputModeManager.current.inputMode == InputMode.Keyboard
    val target = when { !enabled -> fill; isPressed -> pressed; isHovered -> hover; else -> fill }
    val now by animateColorAsState(target, Bench.motion.quick())
    val base = this
        .keyRing(isFocused && keys, ring)
        .background(now, shape)
        .then(if (edge == Color.Transparent) Modifier else Modifier.border(edgeWidth * bench.theme.LocalForm.current.line, edge, shape))
        .pointerHoverIcon(if (enabled) PointerIcon.Hand else PointerIcon.Default)
    val touch = if (onLong == null) base.clickable(interaction, null, enabled, null, role, onClick)
    else base.combinedClickable(interaction, null, enabled, null, role, null, onLong, onClick = onClick)
    return touch.semantics {
        if (label != null) contentDescription = label
        if (selected != null) this.selected = selected
        if (state != null) stateDescription = state
    }
}

/** A thing that takes the keyboard without being a button (a scale, the 3D view). */
@Composable
fun Modifier.keyFocus(interaction: MutableInteractionSource = remember { MutableInteractionSource() }): Modifier {
    val focused by interaction.collectIsFocusedAsState()
    val keys = LocalInputModeManager.current.inputMode == InputMode.Keyboard
    return this.keyRing(focused && keys, Bench.colors.signal).focusable(interactionSource = interaction)
}
