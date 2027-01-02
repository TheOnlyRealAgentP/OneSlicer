package org.orcaport.mobile.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import bench.theme.Palette

/**
 * With the new look on, the screens and dialogs of before take their colors from its scheme too: every color they use
 * comes through [desk], [OrcaColors], [FrameColors] or the Material theme, and those ask here first. Off (null): as before.
 */
object Skin {
    var on by mutableStateOf(false)
    var scheme by mutableStateOf<Palette?>(null)
    /** corners, outlines and letters of the look */
    var form by mutableStateOf(bench.theme.Form())
    /** a corner that is [usual] in the screens of before */
    fun corner(usual: androidx.compose.ui.unit.Dp) = if (on) form.corner(usual) else usual
    val line get() = if (on) androidx.compose.ui.unit.Dp(form.line) else androidx.compose.ui.unit.Dp(1f)
    val textScale get() = if (on) form.text * (if (form.letters == "mono") 0.9f else 1f) else 1f
    val colors: Palette? get() = if (on) scheme else null
    val dark: Boolean? get() = colors?.let { it.ground.luminance() < 0.4f }
    /** the two bars at the top: every icon on them is one of ours, so they can be light as well */
    val bar: Palette? get() = if (on) scheme else null
}

val LocalDeskFont = compositionLocalOf<FontFamily?> { null }

/** Dark or light: what the scheme says, otherwise the system. */
@Composable
fun darkNow(): Boolean = Skin.dark ?: isSystemInDarkTheme()

/** The app's own drawings for the places where the present screens name one of Orca's files. */
val OWN_ICONS: Map<String, androidx.compose.ui.graphics.vector.ImageVector> by lazy {
    with(bench.icons.Icons) {
        mapOf(
            "topbar_file" to File, "topbar_dropdown" to Menu, "topbar_save" to Save, "topbar_undo" to Undo, "topbar_undo_inactive" to Undo, "topbar_redo" to Redo, "topbar_redo_inactive" to Redo, "calib_sf" to Gauge, "topbar_close" to Close, "sidebutton_dropdown" to Down,
            "tab_home_active" to Home, "tab_3d_active" to Box, "tab_preview_active" to Preview, "tab_monitor_active" to Printer, "tab_auxiliary_active" to Drawing, "tab_calibration_active" to Gauge, "topbar_store" to Globe,
            "toolbar_open" to Plus, "toolbar_add_plate" to Onplate, "toolbar_orient" to Fit, "toolbar_arrange" to Arrange, "instance_add" to Copies, "instance_remove" to Subtract, "split_objects" to Split, "split_parts" to Seq,
            "toolbar_variable_layer_height" to Layers, "toolbar_move" to Move, "toolbar_rotate" to Turn, "toolbar_scale" to Size, "toolbar_flatten" to Layflat, "toolbar_cut" to Cut, "toolbar_meshboolean" to Combine, "toolbar_support" to Supports, "toolbar_seam" to Seam,
            "toolbar_fuzzy_skin_paint" to Fuzzy, "param_ironing" to Surface, "mmu_segmentation" to Brush, "toolbar_texture_displacement" to Pattern, "toolbar_text" to Text, "toolbar_measure" to Measure, "toolbar_assembly" to Magnet, "toolbar_brimears" to Brim, "toolbar_assemble" to Package,
            "printer" to Printer, "filament" to Spool, "process" to Slice, "settings" to Gear, "monitor_signal_strong" to Wifi, "add_filament" to Plus, "delete_filament" to Minus, "delete_all_filaments" to Trash, "menu_filament" to More, "edit" to Pencil, "drop_down" to Down,
            "select_many" to Many, "design" to Sketch, "undo" to Reset, "save" to Save, "search" to Search, "cross" to Trash, "delete" to Trash, "add" to Plus, "param_add" to Plus, "open" to Folder, "lock_open" to Unlock, "lock_normal" to Lock, "revert_btn" to Reset, "warning" to Warn, "obj_warning" to Warn, "help" to Help, "icon_qusetion" to Help,
            "canvas_menu" to Eye, "canvas_zoom" to Fit, "canvas_section" to Cut, "canvas_section_active" to Cut, "im_visible" to Eye, "im_hidden" to Hidden, "im_fold" to Up, "im_unfold" to Down, "im_code" to Braces, "collapse_btn" to Left, "expand_btn" to Right, "printer_thumbnail" to Printer,
        )
    }
}

/** The corners of a button of Material. */
@Composable
fun keyShape(): androidx.compose.ui.graphics.Shape = if (Skin.on) androidx.compose.foundation.shape.RoundedCornerShape(Skin.corner(3.dp)) else androidx.compose.material3.ButtonDefaults.shape
