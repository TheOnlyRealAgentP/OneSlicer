package org.orcaport.mobile.ui

import androidx.compose.foundation.border
import androidx.compose.ui.draw.drawBehind
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import bench.parts.lessonTarget
import org.orcaport.mobile.AppState
import org.orcaport.mobile.card.saveToCard
import org.orcaport.mobile.MainTab

/** The desktop's frame colours (BBLTopbar, MainFrame tab bar, SideButton). */
object FrameColors {
    val topbar get() = Skin.bar?.frame ?: Color(0xFF262E30)          // BBLTopbar
    val tabbar get() = Skin.bar?.panel ?: Color(0xFF3B4446)          // MainFrame tab panel / slice panel
    val tabSelected get() = Skin.bar?.mainSoft ?: Color(0xFF009688)     // selected tab
    val text get() = Skin.bar?.ink ?: Color(0xFFFFFFFF)
    val textDim get() = Skin.bar?.ink2 ?: Color(0xFF9DA6A8)
    val sliceNormal get() = Skin.colors?.main ?: Color(0xFF009688)
    val slicePressed get() = Skin.colors?.mainPress ?: Color(0xFF00897B)
    val sliceDisabled get() = Skin.bar?.raised ?: Color(0xFF5B6A6C)
}

/** BBLTopbar: File menu, the dropdown menu, save / undo / redo, calibration, and the project title. */
@Composable
fun TitleBar(app: AppState, compact: Boolean, onFile: () -> Unit, onMenu: () -> Unit) {
    val p = app.project
    Row(Modifier.fillMaxWidth().background(FrameColors.topbar).statusBarsPadding().height(40.dp).padding(horizontal = 6.dp),
        verticalAlignment = Alignment.CenterVertically) {
        if (Skin.on && !compact) bench.icons.AppMark(Modifier.padding(start = 6.dp, end = 4.dp), 26.dp, ink = FrameColors.text, lit = Skin.bar?.main ?: OrcaColors.accent)
        val tight = compact || androidx.compose.ui.platform.LocalConfiguration.current.screenWidthDp < 900   // the keys at the end keep their room
        TopbarTool("topbar_file", if (tight) null else tr("File"), tr("File"), onClick = onFile)
        TopbarTool("topbar_dropdown", null, tr("Menu"), onClick = onMenu)
        Box(Modifier.padding(horizontal = 6.dp).width(1.dp).height(20.dp).background(Color(0xFF5B6A6C)))
        TopbarTool("topbar_save", null, tr("Save Project")) { app.saveProject() }
        TopbarTool(if (p.optBoolean("can_undo")) "topbar_undo" else "topbar_undo_inactive", null, tr("Undo"), enabled = p.optBoolean("can_undo")) { app.projectCall("project.undo") }
        TopbarTool(if (p.optBoolean("can_redo")) "topbar_redo" else "topbar_redo_inactive", null, tr("Redo"), enabled = p.optBoolean("can_redo")) { app.projectCall("project.redo") }
        Box {
            var calibMenu by remember { mutableStateOf(false) }
            TopbarTool("calib_sf", if (tight) null else tr("Calibration"), tr("Calibration")) { calibMenu = true }
            CalibrationMenu(app, calibMenu) { calibMenu = false }
        }
        if (Skin.on && !compact) LookKeys(app)
        Box(Modifier.weight(1f), Alignment.Center) {
            val name = p.optString("project").ifEmpty { tr("Untitled") } + if (p.optBoolean("dirty")) "*" else ""
            Text(name, color = FrameColors.text, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

/** the head of the Home page */
@Composable
fun MarkAndName(modifier: Modifier = Modifier) = Row(modifier, verticalAlignment = Alignment.CenterVertically) {
    bench.icons.AppMark(size = 40.dp, ink = desk().text, lit = FrameColors.sliceNormal)
    Text("OneSlicer", Modifier.padding(start = 12.dp), style = deskText(22, androidx.compose.ui.text.font.FontWeight.SemiBold))
}

/** [name]: what a screen reader says where only the picture stands */
@Composable
private fun TopbarTool(icon: String, label: String?, name: String, enabled: Boolean = true, onClick: () -> Unit) {
    Row(Modifier.heightIn(min = 40.dp).clip(RoundedCornerShape(Skin.corner(4.dp))).clickable(enabled = enabled, onClick = onClick).then(if (label == null) Modifier.semantics { contentDescription = name } else Modifier).padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically) {
        OrcaIcon(icon, 22.dp, darkVariant = false)
        if (label != null) Text(label, Modifier.padding(start = 6.dp), color = FrameColors.text, fontSize = 13.sp)
    }
}

private val TAB_ICONS = mapOf(MainTab.Home to "tab_home_active", MainTab.Prepare to "tab_3d_active", MainTab.Preview to "tab_preview_active",
    MainTab.Device to "tab_monitor_active", MainTab.Project to "tab_auxiliary_active", MainTab.Calibration to "tab_calibration_active", MainTab.Models to "topbar_store")

/**
 * MainFrame's tab bar: Home (icon only), Prepare, Preview, Device, Project, then the slice and print / export buttons.
 * On a phone held upright the buttons don't fit next to the tabs: they get a row of their own under the tabs.
 */
@Composable
fun TabBar(app: AppState, compact: Boolean, onSlice: (all: Boolean) -> Unit, onExport: (String) -> Unit) {
    @Composable
    fun RowScope.Buttons(narrow: Boolean) {
        val bm = if (narrow) Modifier.weight(1f) else Modifier
        SplitButton(tr(if (app.sliceAll) "Slice all" else "Slice plate"), enabled = !app.slicing && app.hasObjects, modifier = bm.lessonTarget("slice"), fill = narrow,
            menu = listOf(tr("Slice all") to { app.sliceAll = true; onSlice(true) }, tr("Slice plate") to { app.sliceAll = false; onSlice(false) })) { onSlice(app.sliceAll) }
        Spacer(Modifier.width(10.dp))
        // MainFrame::available_print_actions (device.state): Print (send to the print host), the sliced file, the G-code
        val actions = app.device.optJSONArray("actions")
        val files = if (actions != null && actions.length() > 0) List(actions.length()) { i ->
            val a = actions.getJSONObject(i)
            a.optString("label") to when (a.optString("key")) { "send_gcode" -> "send"; "export_sliced_file" -> "plate_3mf"; else -> "gcode" }
        } else listOf(tr("Export G-code file") to "gcode")
        // our own connections (Device page) come first; without one, Print of the "other connection" keeps its place
        val own = app.printers.known.isNotEmpty(); val print = tr("Print")
        val menu = if (!own && files.any { it.first == print }) files else listOf(print to "print") + files.filter { it.first != print }
        val current = menu.firstOrNull { it.first == app.exportAction.ifEmpty { if (own) print else tr("Export G-code file") } } ?: menu.last()
        SplitButton(current.first, enabled = app.canExport, modifier = bm.lessonTarget("export"), fill = narrow,
            menu = menu.map { (label, what) -> label to { app.exportAction = label; onExport(what) } }) { onExport(current.second) }
        Spacer(Modifier.width(8.dp))
        CardButton(app)
    }
    BoxWithConstraints(Modifier.fillMaxWidth().background(FrameColors.tabbar)) {
        val narrow = maxWidth < 720.dp   // phones, small tablets held upright, half a screen
        // the tabs and the slice buttons share the row: less air first, then only the selected tab keeps its name
        val pad = if (maxWidth < 1360.dp) 14.dp else 28.dp
        val names = maxWidth >= 1050.dp
        if (narrow) Column(Modifier.fillMaxWidth()) {
            Row(Modifier.fillMaxWidth().height(48.dp).horizontalScroll(rememberScrollState()), verticalAlignment = Alignment.CenterVertically) {
                Tabs(app, compact)
            }
            Row(Modifier.fillMaxWidth().height(44.dp).padding(horizontal = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                Buttons(narrow = true)
            }
        } else Row(Modifier.fillMaxWidth().height(48.dp), verticalAlignment = Alignment.CenterVertically) {
            // the tabs scroll when the plugins' pages make them too wide: the slice and print buttons always keep their room
            Row(Modifier.weight(1f).fillMaxHeight().horizontalScroll(rememberScrollState()), verticalAlignment = Alignment.CenterVertically) {
                Tabs(app, compact, pad, names)
            }
            Spacer(Modifier.width(10.dp))
            Buttons(narrow = false)
            Spacer(Modifier.width(12.dp))
        }
    }
}

/** "Save to card or stick", beside Export: its whole name where there is room. */
@Composable
private fun CardButton(app: AppState) {
    val enabled = app.canExport
    val wide = androidx.compose.ui.platform.LocalConfiguration.current.screenWidthDp >= 1300
    val name = tr("Save to card or stick")
    Row(Modifier.height(if (Skin.on) 38.dp else 32.dp).clip(RoundedCornerShape(if (Skin.on) Skin.corner(3.dp) else 16.dp)).background(if (enabled) FrameColors.sliceNormal else FrameColors.sliceDisabled)
        .clickable(enabled = enabled) { app.saveToCard() }.semantics { contentDescription = name; role = androidx.compose.ui.semantics.Role.Button }.padding(horizontal = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        val ink = if (enabled) OrcaColors.onAccent else FrameColors.text.copy(alpha = 0.5f)
        androidx.compose.material3.Icon(bench.icons.Icons.Save, null, Modifier.size(18.dp), tint = ink)
        if (wide) Text(name, Modifier.padding(start = 8.dp), color = ink, fontSize = 14.sp, maxLines = 1)
    }
}

@Composable
private fun Tabs(app: AppState, compact: Boolean, pad: androidx.compose.ui.unit.Dp = 14.dp, names: Boolean = false) {
    for (tab in listOf(MainTab.Home, MainTab.Prepare, MainTab.Preview, MainTab.Device, MainTab.Project, MainTab.Models)) {
        val sel = app.tab == tab
        Row(Modifier.lessonTarget(if (tab == MainTab.Preview) "preview" else "tab:${tab.name}").fillMaxHeight().background(if (sel) (Skin.bar?.raised ?: FrameColors.tabSelected) else Color.Transparent).then(if (Skin.on && sel) Modifier.drawBehind { drawRect(Skin.bar!!.signal, androidx.compose.ui.geometry.Offset(0f, size.height - 3.dp.toPx()), androidx.compose.ui.geometry.Size(size.width, 3.dp.toPx())) } else Modifier)
            .semantics { contentDescription = tr(tab.label); selected = sel; role = androidx.compose.ui.semantics.Role.Tab }
            .clickable { app.tab = tab }.padding(horizontal = if (tab == MainTab.Home || compact) 14.dp else pad),
            verticalAlignment = Alignment.CenterVertically) {
            OrcaIcon(TAB_ICONS[tab]!!, 22.dp, darkVariant = false)
            if ((tab != MainTab.Home || Skin.on) && !compact && (names || sel))
                Text(tr(tab.label), Modifier.padding(start = 10.dp), color = FrameColors.text, fontSize = 14.sp,
                    fontWeight = if (sel) FontWeight.Bold else FontWeight.Normal)
        }
    }
    PluginPageTabs(app, compact)
}

/** SideButton + its dropdown half (MainFrame m_slice_btn / m_slice_option_btn). */
@Composable
fun SplitButton(label: String, enabled: Boolean, menu: List<Pair<String, () -> Unit>>, modifier: Modifier = Modifier, fill: Boolean = false, onClick: () -> Unit) {
    var open by remember { mutableStateOf(false) }
    val bg = if (enabled) FrameColors.sliceNormal else FrameColors.sliceDisabled
    Box(modifier) {
        Row((if (fill) Modifier.fillMaxWidth() else Modifier).height(if (Skin.on) 38.dp else 32.dp).clip(RoundedCornerShape(if (Skin.on) Skin.corner(3.dp) else 16.dp)).background(bg), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.fillMaxHeight().clickable { open = true }.padding(horizontal = 8.dp), Alignment.Center) {
                OrcaIcon("sidebutton_dropdown", 14.dp, darkVariant = false)
            }
            Box(Modifier.fillMaxHeight().width(1.dp).background(if (Skin.on) FrameColors.topbar else Color(0x55FFFFFF)))
            Box(Modifier.weight(1f, fill = fill).fillMaxHeight().clickable(enabled = enabled, onClick = onClick).padding(horizontal = 18.dp), Alignment.Center) {
                Text(label, color = if (enabled) OrcaColors.onAccent else Skin.bar?.inkOff ?: Color(0xFFB8C2C4), fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
        DropdownMenu(open, { open = false }) {
            for ((l, f) in menu) DropdownMenuItem(text = { Text(l) }, onClick = { open = false; f() })
        }
    }
}

/** The new look's keys in the title bar: how much is shown, and the colors. */
@Composable
private fun LookKeys(app: AppState) {
    val st = app.look ?: return
    val c = Skin.bar ?: return
    Spacer(Modifier.width(14.dp))
    Row(Modifier.height(32.dp).border(Skin.line, c.edge, RoundedCornerShape(Skin.corner(3.dp))), verticalAlignment = Alignment.CenterVertically) {
        for (m in bench.model.Mode.entries) {
            val on = st.mode == m
            Box(Modifier.fillMaxHeight().background(if (on) c.raised else Color.Transparent).drawBehind { if (on) drawRect(c.signal, androidx.compose.ui.geometry.Offset(0f, size.height - 2.dp.toPx()), androidx.compose.ui.geometry.Size(size.width, 2.dp.toPx())) }
                .semantics { selected = on; role = androidx.compose.ui.semantics.Role.Tab }.clickable { st.mode(m) }.padding(horizontal = 14.dp), Alignment.Center) {
                Text(m.title, style = deskText(13, if (on) FontWeight.SemiBold else FontWeight.Normal, if (on) c.ink else c.ink2), maxLines = 1)
            }
        }
    }
    Spacer(Modifier.width(10.dp))
    Row(Modifier.height(32.dp).border(Skin.line, c.edge, RoundedCornerShape(Skin.corner(3.dp))), verticalAlignment = Alignment.CenterVertically) {
        for ((inches, name) in listOf(false to "mm", true to "in")) {
            val on = bench.model.Units.inches == inches
            Box(Modifier.width(36.dp).fillMaxHeight().background(if (on) c.raised else Color.Transparent).drawBehind { if (on) drawRect(c.signal, androidx.compose.ui.geometry.Offset(0f, size.height - 2.dp.toPx()), androidx.compose.ui.geometry.Size(size.width, 2.dp.toPx())) }
                .semantics { selected = on; role = androidx.compose.ui.semantics.Role.RadioButton; contentDescription = if (inches) "Sizes in inches" else "Sizes in mm" }.clickable { app.inches(inches) }, Alignment.Center) {
                Text(name, style = deskText(13, if (on) FontWeight.SemiBold else FontWeight.Normal, if (on) c.ink else c.ink2), maxLines = 1)
            }
        }
    }
    Spacer(Modifier.width(2.dp))
    Box(Modifier.size(40.dp).semantics { contentDescription = "Look"; role = androidx.compose.ui.semantics.Role.Button }.clickable { st.page(bench.model.Page.Look) }, Alignment.Center) { bench.icons.Ico(bench.icons.Icons.Look, size = 20.dp, color = c.ink) }
}
