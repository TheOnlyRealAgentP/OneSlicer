package org.orcaport.mobile.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** OrcaSlicer's palette (GUI_App::update_label_colours, StateColor): teal accent, orange "modified" labels. */
object OrcaColors {
    val accent get() = Skin.colors?.signal ?: Color(0xFF009688)
    /** what is filled with the main color; text on it is [onAccent] */
    val fill get() = Skin.colors?.main ?: Color(0xFF009688)
    /** text on the fill */
    val onAccent get() = Skin.colors?.onMain ?: Color.White
    val accentDark get() = Skin.colors?.mainPress ?: Color(0xFF00675B)
    val modified get() = Skin.colors?.warn ?: Color(0xFFF1754E)
    val warning get() = Skin.colors?.warn ?: Color(0xFFFF6F00)
    val error get() = Skin.colors?.bad ?: Color(0xFFE14747)
}

@Immutable
data class OrcaExtraColors(
    val labelSys: Color,
    val labelModified: Color,
    val panel: Color,
    val panelAlt: Color,
    val divider: Color,
    val canvas: Color,
)

val LocalOrcaColors = staticCompositionLocalOf {
    OrcaExtraColors(Color(0xFF363636), OrcaColors.modified, Color.White, Color(0xFFF1F1F1), Color(0xFFDBDBDB), Color(0xFFEDEDED))
}

@OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)
@Composable
fun OrcaTheme(content: @Composable () -> Unit) {
    val dark = darkNow()
    val p = Skin.colors
    val scheme = if (p != null) (if (dark) darkColorScheme() else lightColorScheme()).copy(
        primary = p.main, onPrimary = p.onMain, secondary = p.main, onSecondary = p.onMain, tertiary = p.main, onTertiary = p.onMain,
        background = p.panel, surface = p.panel, surfaceVariant = p.raised, surfaceTint = Color.Transparent,
        surfaceContainerLowest = p.ground, surfaceContainerLow = p.panel, surfaceContainer = p.raised, surfaceContainerHigh = p.panel, surfaceContainerHighest = p.field,
        onBackground = p.ink, onSurface = p.ink, onSurfaceVariant = p.ink2, outline = p.edge, outlineVariant = p.line,
        primaryContainer = p.mainSoft, onPrimaryContainer = p.ink, secondaryContainer = p.mainSoft, onSecondaryContainer = p.ink, error = p.bad,
        // short messages (Snackbar)
        inverseSurface = p.raised, inverseOnSurface = p.ink, inversePrimary = p.main,
    ) else if (dark) darkColorScheme(
        primary = OrcaColors.accent, onPrimary = Color.White, secondary = OrcaColors.accent,
        background = Color(0xFF2D2D31), surface = Color(0xFF2B2B2B), surfaceVariant = Color(0xFF36363B),
        onBackground = Color(0xFFEFEFF0), onSurface = Color(0xFFEFEFF0), onSurfaceVariant = Color(0xFFB2B3B5),
        outline = Color(0xFF4D4D54), primaryContainer = Color(0xFF00544C), onPrimaryContainer = Color(0xFFE0F2F1),
        error = OrcaColors.error,
    ) else lightColorScheme(
        primary = OrcaColors.accent, onPrimary = Color.White, secondary = OrcaColors.accent,
        background = Color(0xFFF8F8F8), surface = Color.White, surfaceVariant = Color(0xFFF1F1F1),
        onBackground = Color(0xFF262E30), onSurface = Color(0xFF262E30), onSurfaceVariant = Color(0xFF6B6A6A),
        outline = Color(0xFFDBDBDB), primaryContainer = Color(0xFFD9F0EE), onPrimaryContainer = Color(0xFF00403A),
        error = OrcaColors.error,
    )
    val extra = if (p != null) OrcaExtraColors(p.ink2, p.warn, p.panel, p.raised, p.line, p.ground)
    else if (dark) OrcaExtraColors(Color(0xFFB2B3B5), OrcaColors.modified, Color(0xFF2B2B2B), Color(0xFF36363B), Color(0xFF4D4D54), Color(0xFF2D2D31))
    else OrcaExtraColors(Color(0xFF363636), OrcaColors.modified, Color.White, Color(0xFFF1F1F1), Color(0xFFDBDBDB), Color(0xFFEDEDED))
    // the letters and the corners of the new look
    val font = if (p != null) bench.theme.sansFamily(Skin.form.letters) else null
    val base = if (font == null) Typography() else Typography().run {
        copy(displayLarge.copy(fontFamily = font), displayMedium.copy(fontFamily = font), displaySmall.copy(fontFamily = font), headlineLarge.copy(fontFamily = font), headlineMedium.copy(fontFamily = font),
            headlineSmall.copy(fontFamily = font, fontSize = 18.sp, lineHeight = 24.sp, fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold), titleLarge.copy(fontFamily = font), titleMedium.copy(fontFamily = font), titleSmall.copy(fontFamily = font),
            bodyLarge.copy(fontFamily = font), bodyMedium.copy(fontFamily = font), bodySmall.copy(fontFamily = font), labelLarge.copy(fontFamily = font), labelMedium.copy(fontFamily = font), labelSmall.copy(fontFamily = font))
    }
    val corner = androidx.compose.foundation.shape.RoundedCornerShape(Skin.corner(4.dp))
    val shapes = if (p != null) androidx.compose.material3.Shapes(corner, corner, corner, corner, corner) else androidx.compose.material3.MaterialTheme.shapes
    val typo = base.copy(
        bodyMedium = base.bodyMedium.copy(fontSize = 14.sp),
        bodySmall = base.bodySmall.copy(fontSize = 12.sp),
        labelMedium = base.labelMedium.copy(fontSize = 13.sp),
    )
    androidx.compose.runtime.CompositionLocalProvider(LocalOrcaColors provides extra, LocalDeskFont provides font, androidx.compose.foundation.gestures.LocalBringIntoViewSpec provides bench.theme.keepRoom()) {
        MaterialTheme(colorScheme = scheme, typography = typo, shapes = shapes, content = content)
    }
}

val monoStyle = TextStyle(fontFamily = androidx.compose.ui.text.font.FontFamily.Monospace, fontSize = 13.sp)
