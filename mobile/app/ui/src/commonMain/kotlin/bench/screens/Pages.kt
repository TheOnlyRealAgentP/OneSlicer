package bench.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import bench.APP_NAME
import bench.icons.AppMark
import bench.icons.Ico
import bench.icons.Icons
import bench.model.Actions
import bench.model.Lesson
import bench.model.Mode
import bench.model.Page
import bench.model.Plugin
import bench.model.Printer
import bench.model.UiState
import bench.model.number
import bench.parts.Btn
import bench.parts.BtnKind
import bench.parts.Check
import bench.parts.Hair
import bench.parts.IconBtn
import bench.parts.LessonProgress
import bench.parts.MainAction
import bench.parts.Num
import bench.parts.Pick
import bench.parts.SearchField
import bench.parts.Section
import bench.parts.Segments
import bench.parts.Stand
import bench.parts.Station
import bench.parts.Swatch
import bench.parts.Switch
import bench.parts.SwitchRow
import bench.parts.TableRow
import bench.parts.Tag
import bench.parts.Title
import bench.parts.Tone
import bench.parts.Txt
import bench.parts.Upright
import bench.parts.mark
import bench.parts.numbers
import bench.parts.press
import bench.platform.LocalPlatform
import bench.platform.WebControl
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Frame
import bench.theme.Gap
import bench.theme.Lanes
import bench.theme.Light
import bench.theme.LocalLanes
import bench.theme.Look
import bench.theme.Palette
import bench.theme.SCHEMES
import bench.theme.Side
import bench.theme.line

// ---- first start ---------------------------------------------------------------------------------------------------------

private val WELCOME = listOf("Printer" to "Which printer do you have?", "Material" to "What do you print with?", "Look" to "How much do you want to see?")

/** The first start asks three things, each on one page. It uses the same bar as the path, so the way of moving on is known. */
@Composable
fun WelcomePage(s: UiState, a: Actions) = Window { lanes, bars ->
    val c = Bench.colors
    val step = s.welcome.coerceIn(0, 2)
    val ok = when (step) { 0 -> s.printer.id.isNotEmpty(); else -> true }
    @Composable fun next(m: Modifier) = MainAction(if (step < 2) "Continue" else "Start", { a.welcome(step + 1) }, m, end = numbers(when (step) { 0 -> s.printer.name; 1 -> s.material.type; else -> s.mode.title } to "", quiet = c.onMain), enabled = ok)
    val stations = WELCOME.mapIndexed { i, w -> w.first to when (i) { 0 -> s.printer.name; 1 -> if (step >= 1) s.materials.filter { it.id in s.options.keys.filter { k -> s.options[k] == true }.map { k -> k.removePrefix("have:") } }.joinToString { it.type }.ifEmpty { s.material.type } else "–"; else -> if (step >= 2) s.mode.title else "–" } }
    val low = lanes.frame == Frame.Low
    Column(Modifier.fillMaxSize().background(c.panel)) {
        Row(Modifier.fillMaxWidth().background(c.frame).padding(top = bars.top).line(c.line, Side.Bottom).heightIn(min = 48.dp).padding(start = bars.start + Gap.l, end = bars.end + Gap.s), verticalAlignment = Alignment.CenterVertically) {
            AppMark(size = 24.dp, ink = c.ink, lit = c.main); Spacer(Modifier.width(Gap.m)); Txt(APP_NAME, Modifier.weight(1f), Bench.type.title, lines = 1); Btn("Skip", { a.welcome(3) }, kind = BtnKind.Quiet)
        }
        Column(Modifier.weight(1f).fillMaxWidth().padding(start = bars.start, end = bars.end), horizontalAlignment = Alignment.CenterHorizontally) {
            Column(Modifier.widthIn(max = 1080.dp).fillMaxWidth().padding(horizontal = if (lanes.frame == Frame.Phone) Gap.l else Gap.xl)) {
                Title(WELCOME[step].second, Modifier.padding(top = if (low) Gap.m else Gap.xl, bottom = if (low) Gap.s else Gap.l), Bench.type.read)
                when (step) { 0 -> ChoosePrinter(s, a, lanes); 1 -> ChooseMaterials(s, a, lanes); else -> ChooseMode(s, a, lanes) }
            }
        }
        Column(Modifier.fillMaxWidth().background(c.frame).line(c.line, Side.Top).padding(start = bars.start, end = bars.end, bottom = bars.bottom)) {
            if (lanes.frame == Frame.Phone) { Box(Modifier.fillMaxWidth().padding(horizontal = Gap.m, vertical = Gap.s)) { next(Modifier.fillMaxWidth()) }; WelcomeBar(stations, step, a, Modifier.fillMaxWidth().height(lanes.path), true) }
            else Row(Modifier.fillMaxWidth().height(72.dp * lanes.textScale.coerceAtMost(1.6f))) { WelcomeBar(stations, step, a, Modifier.weight(1f).fillMaxHeight(), low); Box(Modifier.width(if (lanes.right > 0.dp) lanes.right else 260.dp).fillMaxHeight().padding(horizontal = 10.dp), Alignment.Center) { next(Modifier.fillMaxWidth()) } }
        }
    }
}

@Composable
private fun WelcomeBar(st: List<Pair<String, String>>, now: Int, a: Actions, modifier: Modifier, tight: Boolean) {
    val c = Bench.colors
    Row(modifier) {
        st.forEachIndexed { i, (n, v) ->
            val on = i == now
            Column(Modifier.weight(1f).fillMaxHeight().press({ a.welcome(i) }, role = Role.Tab, selected = on, enabled = i <= now, fill = if (on) c.panel else Color.Transparent, shape = RectangleShape).mark(true, if (on) c.signal else if (i < now) c.ink3 else c.line, Side.Top, if (on) 3.dp else 2.dp).padding(horizontal = if (tight) 9.dp else Gap.l), Arrangement.Center) {
                Row(verticalAlignment = Alignment.CenterVertically) { Txt(n, style = if (tight) Bench.type.small else Bench.type.strong, color = if (i <= now) c.ink else c.ink2, lines = 1); if (i < now) { Spacer(Modifier.width(5.dp)); Ico(Icons.Check, size = 14.dp, color = c.ink3) } }
                Txt(v, style = if (tight) Bench.type.small else Bench.type.note, color = c.ink3, lines = 1)
            }
        }
    }
}

@Composable
private fun ColumnScope.ChoosePrinter(s: UiState, a: Actions, lanes: Lanes) {
    val c = Bench.colors
    Row(Modifier.fillMaxWidth().padding(bottom = Gap.m), Arrangement.spacedBy(Gap.s), Alignment.CenterVertically) {
        SearchField(s.welcomeSearch, a::welcomeSearch, "Name or maker", Modifier.weight(1f), onClear = { a.welcomeSearch("") })
        Btn(if (lanes.frame == Frame.Phone) "On my network" else "Look on my network", { a.fix("find-printers") }, icon = Icons.Wifi)
    }
    val list = s.printers.filter { it.name.contains(s.welcomeSearch, true) || it.via.contains(s.welcomeSearch, true) }
    val cols = when { lanes.width < 600.dp -> 1; lanes.width < 1000.dp -> 2; else -> 3 }
    if (list.isEmpty()) bench.parts.Empty(Icons.Printer, "Not in the list", "Set it up by hand: size of the plate, nozzle and start code.", Modifier.weight(1f)) { Btn("Set it up by hand", { a.fix("own-printer") }) }
    else Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
        for (row in list.chunked(cols)) Row(Modifier.fillMaxWidth().padding(bottom = Gap.s), Arrangement.spacedBy(Gap.s)) { for (p in row) PrinterCard(p, p.id == s.printer.id, { a.choosePrinter(p.id) }, Modifier.weight(1f)); repeat(cols - row.size) { Spacer(Modifier.weight(1f)) } }
        Spacer(Modifier.height(Gap.l))
    }
}

@Composable
private fun PrinterCard(p: Printer, on: Boolean, onClick: () -> Unit, modifier: Modifier) {
    val c = Bench.colors
    Row(modifier.press(onClick, role = Role.RadioButton, selected = on, fill = if (on) c.mainSoft else c.field, edge = if (on) c.signal else c.line, edgeWidth = if (on) 1.5.dp else 1.dp).heightIn(min = 76.dp).padding(horizontal = Gap.l, vertical = Gap.m), verticalAlignment = Alignment.CenterVertically) {
        Ico(if (p.build == bench.model.Load.Closed) Icons.Printer else Icons.Printeropen, size = 34.dp, color = if (on) c.ink else c.ink2); Spacer(Modifier.width(Gap.l))
        Column(Modifier.weight(1f)) { Txt(p.name, style = Bench.type.strong, lines = 1); Txt(p.via, style = Bench.type.note, color = c.ink3, lines = 1); Txt(numbers(sizeText(p.size) to bench.model.Units.name), style = Bench.type.note, color = c.ink2, lines = 1) }
        if (on) Ico(Icons.Check, size = 20.dp, color = c.signal)
    }
}

@Composable
private fun ColumnScope.ChooseMaterials(s: UiState, a: Actions, lanes: Lanes) {
    val c = Bench.colors
    val wide = lanes.width >= 700.dp
    Txt("Tick what you have. More can be added at any time.", Modifier.padding(bottom = Gap.m), color = c.ink2)
    Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
        Column(Modifier.border(1.dp, c.line, Corner.control)) {
            if (wide) Row(Modifier.fillMaxWidth().line(c.line, Side.Bottom).padding(horizontal = Gap.l, vertical = 6.dp)) { Spacer(Modifier.width(36.dp)); for ((n, w) in listOf("Material" to 1f, "Good for" to 2.2f)) Section(n, Modifier.weight(w)); for (n in listOf("Nozzle", "Plate")) Txt(n, Modifier.width(80.dp), Bench.type.small, c.ink3, 1, androidx.compose.ui.text.style.TextAlign.End) }
            for (m in s.materials) {
                val on = s.options["have:${m.id}"] ?: false
                TableRow({ a.option("have:${m.id}", !on) }) {
                    Check(on); Spacer(Modifier.width(Gap.l))
                    if (wide) { Txt(m.type, Modifier.weight(1f), Bench.type.strong, lines = 1); Txt(m.traits, Modifier.weight(2.2f), Bench.type.body, c.ink2, 1) }
                    else Column(Modifier.weight(1f).padding(vertical = 6.dp)) { Txt(m.type, style = Bench.type.strong, lines = 1); Txt(m.traits, style = Bench.type.note, color = c.ink2) }
                    for (v in listOf(m.nozzle, m.bed)) Num("$v", "°C", Modifier.width(if (wide) 80.dp else 62.dp), Bench.type.strong, align = androidx.compose.ui.text.style.TextAlign.End)
                }
            }
        }
        Spacer(Modifier.height(Gap.l))
    }
}

@Composable
private fun ColumnScope.ChooseMode(s: UiState, a: Actions, lanes: Lanes) {
    val c = Bench.colors
    val text = mapOf(
        Mode.Easy to ("Five choices and one button" to listOf("Printer, material, quality, strength, supports", "Says what is wrong and offers the fix")),
        Mode.Intermediate to ("The settings people really change" to listOf("About 40 settings in plain words", "A drawing shows what each one does")),
        Mode.Pro to ("Everything the engine can do" to listOf("All ${s.raw.size.coerceAtLeast(600)} settings with a search", "Settings for single parts, code, plugins")))
    val wide = lanes.width >= 700.dp
    @Composable fun card(m: Mode, modifier: Modifier) {
        val on = m == s.mode; val (head, points) = text.getValue(m)
        Column(modifier.press({ a.mode(m) }, role = Role.RadioButton, selected = on, fill = if (on) c.mainSoft else c.field, edge = if (on) c.signal else c.line, edgeWidth = if (on) 1.5.dp else 1.dp).padding(Gap.l)) {
            Row(verticalAlignment = Alignment.CenterVertically) { Txt(m.title, Modifier.weight(1f), Bench.type.title); if (on) Ico(Icons.Check, size = 20.dp, color = c.signal) }
            Txt(head, Modifier.padding(top = 2.dp, bottom = if (wide) Gap.m else 0.dp), color = c.ink2)
            if (wide && lanes.frame != Frame.Low) for (p in points) Row(Modifier.padding(top = Gap.s)) { Box(Modifier.padding(top = 8.dp, end = 10.dp).size(5.dp).background(c.ink3)); Txt(p, style = Bench.type.note, color = c.ink2) }
        }
    }
    Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
        if (wide) Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(Gap.m)) { for (m in Mode.entries) card(m, Modifier.weight(1f)) } else Column(verticalArrangement = Arrangement.spacedBy(Gap.s)) { for (m in Mode.entries) card(m, Modifier.fillMaxWidth()) }
        Txt("This can be changed at any time. No value is lost by it.", Modifier.padding(top = Gap.m), Bench.type.note, c.ink2)
        Section("Colors", Modifier.padding(top = Gap.xl, bottom = Gap.s))
        SchemeStrip(s, a, lanes)
        Spacer(Modifier.height(Gap.l))
    }
}

// ---- colors and layout -----------------------------------------------------------------------------------------------------

@Composable
private fun schemes(s: UiState): List<Triple<String, String, Pair<Palette, Palette>>> {
    val p = LocalPlatform.current
    val dev = p.deviceColors(true)
    fun own(d: Boolean) = p.schemes.from(s.look.own.toArgb(), null, false, d)
    fun device(d: Boolean) = dev?.let { p.schemes.from(it.main.toArgb(), it.gray?.toArgb(), it.strong, d) }
    val own = remember(s.look.own) { own(true) to own(false) }
    val device = remember(dev) { device(true) to device(false) }
    return SCHEMES.map { Triple(it.id, it.name, it.dark to it.light) } + listOfNotNull(
        if (device.first != null && device.second != null) Triple(Look.DEVICE, "Match my device", device.first!! to device.second!!) else null,
        if (own.first != null && own.second != null) Triple(Look.OWN, "My color", own.first!! to own.second!!) else null)
}

/** A scheme as a small piece of the app itself, half dark, half light. */
@Composable
fun SchemePicture(dark: Palette, light: Palette, modifier: Modifier = Modifier) = Row(modifier) {
    for (p in listOf(dark, light)) Column(Modifier.weight(1f).fillMaxHeight().background(p.sceneGround)) {
        Box(Modifier.fillMaxWidth().height(7.dp).background(p.frame))
        Row(Modifier.weight(1f).fillMaxWidth()) {
            Box(Modifier.weight(1f).fillMaxHeight(), Alignment.Center) { Box(Modifier.size(30.dp, 20.dp).background(p.scenePlate).border(1.dp, p.sceneRim), Alignment.Center) { Box(Modifier.size(12.dp, 10.dp).background(p.sceneModel).border(1.5.dp, p.sceneSelect)) } }
            Column(Modifier.weight(0.8f).fillMaxHeight().background(p.panel).padding(5.dp), Arrangement.spacedBy(4.dp)) { Box(Modifier.fillMaxWidth(0.9f).height(3.dp).background(p.ink)); Box(Modifier.fillMaxWidth(0.6f).height(3.dp).background(p.ink3)); Box(Modifier.fillMaxWidth().height(9.dp).background(p.mainSoft).mark(true, p.signal, Side.Start)) }
        }
        Row(Modifier.fillMaxWidth().height(12.dp).background(p.frame).padding(2.dp)) { Spacer(Modifier.weight(1f)); Box(Modifier.weight(0.8f).fillMaxHeight().background(p.main)) }
    }
}

@Composable
private fun SchemeCard(id: String, name: String, p: Pair<Palette, Palette>, on: Boolean, a: Actions, s: UiState, modifier: Modifier, picture: Dp) {
    val c = Bench.colors
    Column(modifier.press({ a.look(s.look.copy(scheme = id)) }, role = Role.RadioButton, selected = on, fill = if (on) c.mainSoft else c.field, edge = if (on) c.signal else c.line, edgeWidth = if (on) 1.5.dp else 1.dp).padding(1.5.dp)) {
        SchemePicture(p.first, p.second, Modifier.fillMaxWidth().height(picture))
        Row(Modifier.fillMaxWidth().heightIn(min = 40.dp).padding(horizontal = 10.dp), verticalAlignment = Alignment.CenterVertically) { Txt(name, Modifier.weight(1f), Bench.type.strong, lines = 1); if (on) Ico(Icons.Check, size = 18.dp, color = c.signal) }
    }
}

@Composable
private fun SchemeStrip(s: UiState, a: Actions, lanes: Lanes) {
    val cols = if (lanes.width < 600.dp) 2 else 4
    Column(verticalArrangement = Arrangement.spacedBy(Gap.s)) { for (row in schemes(s).take(if (cols == 2) 4 else 8).chunked(cols)) Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(Gap.s)) { for (x in row) SchemeCard(x.first, x.second, x.third, x.first == s.look.scheme, a, s, Modifier.weight(1f), 64.dp); repeat(cols - row.size) { Spacer(Modifier.weight(1f)) } } }
}

@Composable
fun LookPage(s: UiState, a: Actions) = PageFrame("Colors and layout", a::back) { lanes ->
    val c = Bench.colors
    val cols = when { lanes.width < 600.dp -> 2; lanes.width < 1100.dp -> 4; else -> 4 }
    @Composable fun cards(m: Modifier) = Column(m, Arrangement.spacedBy(Gap.m)) {
        Segments(listOf("As the device", "Dark", "Light"), s.look.light.ordinal, { a.look(s.look.copy(light = Light.entries[it])) }, Modifier.widthIn(max = 420.dp).fillMaxWidth())
        for (row in schemes(s).chunked(cols)) Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(Gap.m)) { for (x in row) SchemeCard(x.first, x.second, x.third, x.first == s.look.scheme, a, s, Modifier.weight(1f), if (cols == 2) 72.dp else 96.dp); repeat(cols - row.size) { Spacer(Modifier.weight(1f)) } }
        if (s.look.scheme == Look.OWN || lanes.frame == Frame.Wide) OwnColor(s, a)
    }
    @Composable fun switches(m: Modifier) = Column(m) {
        Section("Units", Modifier.padding(start = Gap.l, top = Gap.l, bottom = Gap.xs))
        Row(Modifier.fillMaxWidth().heightIn(min = 56.dp).padding(horizontal = Gap.l), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f).padding(end = Gap.m)) { Txt("Size of things", style = Bench.type.strong); Txt("Layer heights, nozzles and speeds stay in mm: printers and presets use them", style = Bench.type.note, color = c.ink2) }
            bench.parts.UnitSwitch({ a.option("inches", it) })
        }
        Section("Layout", Modifier.padding(start = Gap.l, top = Gap.l, bottom = Gap.xs))
        SwitchRow("Settings on the other side", s.look.leftHanded, { a.look(s.look.copy(leftHanded = it)) }, note = "Where the column with printer, filament and settings stands")
        SwitchRow("Narrow rows", s.look.dense, { a.look(s.look.copy(dense = it)) }, note = "For a mouse, more on one screen")
        SwitchRow("No motion", s.look.still, { a.look(s.look.copy(still = it)) }, note = "Always off when the system asks for that")
        if (bench.model.Has.Classic in s.has) SwitchRow("New look (preview)", true, { a.classic("off") }, note = "Off: the screens as they were before")
        Section("Reading", Modifier.padding(start = Gap.l, top = Gap.l, bottom = Gap.xs))
        Txt("The size of the text follows the setting of your device, up to twice as large.", Modifier.padding(horizontal = Gap.l), Bench.type.note, c.ink2)
        Txt("Every scheme is measured: text has a contrast of at least 4.5 to 1, High contrast at least 7 to 1.", Modifier.padding(horizontal = Gap.l).padding(top = Gap.s), Bench.type.note, c.ink2)
    }
    if (lanes.frame == Frame.Wide) Row(Modifier.fillMaxSize()) {
        cards(Modifier.weight(1f).fillMaxHeight().background(c.ground).verticalScroll(rememberScrollState()).padding(Gap.xl))
        switches(Modifier.width(lanes.right).fillMaxHeight().line(c.line, Side.Start).verticalScroll(rememberScrollState()))
    } else Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) { cards(Modifier.padding(Gap.l)); switches(Modifier); Spacer(Modifier.height(Gap.xl)) }
}

/** The hues side by side; a scheme is made from any of them, its lightness is set by rule. */
@Composable
private fun OwnColor(s: UiState, a: Actions) {
    val c = Bench.colors
    Column(Modifier.fillMaxWidth().background(c.panel, Corner.control).border(1.dp, c.line, Corner.control).padding(Gap.l)) {
        Row(verticalAlignment = Alignment.CenterVertically) { Swatch(s.look.own, size = 28.dp); Spacer(Modifier.width(Gap.m)); Column(Modifier.weight(1f)) { Txt("My color", style = Bench.type.strong); Txt("Pick any color. The rest of the scheme is made to fit it.", style = Bench.type.note, color = c.ink2) } }
        Spacer(Modifier.height(Gap.m))
        val hues = remember { List(24) { Color.hsv(it * 15f, 0.72f, 0.92f) } }
        Row(Modifier.fillMaxWidth().height(40.dp).border(1.dp, c.edge, Corner.control).padding(1.dp)) {
            for ((i, h) in hues.withIndex()) { val on = i == hues.indices.minBy { kotlin.math.abs(hue(hues[it]) - hue(s.look.own)) }; Box(Modifier.weight(1f).fillMaxHeight().background(h).press({ a.look(s.look.copy(scheme = Look.OWN, own = h)) }, label = "Color ${i + 1}", selected = on, hover = h, pressed = h, fill = h, shape = RectangleShape).then(if (on) Modifier.border(2.dp, c.panel).padding(2.dp).border(2.dp, c.ink) else Modifier)) }
        }
    }
}

private fun hue(c: Color): Float { val mx = maxOf(c.red, c.green, c.blue); val mn = minOf(c.red, c.green, c.blue); val d = mx - mn; if (d < 1e-4f) return 0f; val h = when (mx) { c.red -> (c.green - c.blue) / d % 6; c.green -> (c.blue - c.red) / d + 2; else -> (c.red - c.green) / d + 4 }; return (h * 60 + 360) % 360 }

// ---- the five model sites ----------------------------------------------------------------------------------------------------

@Composable
fun SitesPage(s: UiState, a: Actions) = PageFrame("Find a model", a::back) { lanes ->
    val c = Bench.colors
    val wide = lanes.frame == Frame.Wide || lanes.frame == Frame.Tall
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), horizontalAlignment = Alignment.CenterHorizontally) {
        Column(Modifier.widthIn(max = 920.dp).fillMaxWidth().padding(if (lanes.frame == Frame.Phone) Gap.l else Gap.xl)) {
            Txt("Each site opens here with its own pages. Sign in there if you like. A model you download comes straight onto the plate.", color = c.ink2)
            Spacer(Modifier.height(Gap.l))
            Column(Modifier.border(1.dp, c.line, Corner.control)) {
                for (x in s.sites) TableRow({ a.page(Page.Site, x.id) }, min = 64.dp) {
                    Box(Modifier.size(40.dp).background(c.field, Corner.control).border(1.dp, c.edge, Corner.control), Alignment.Center) { Txt(x.name.take(2), style = Bench.type.strong) }
                    Spacer(Modifier.width(Gap.l))
                    Column(Modifier.weight(1f).padding(vertical = Gap.s)) { Txt(x.name, style = Bench.type.strong, lines = 1); Txt(if (wide) x.host else x.note, style = Bench.type.note, color = if (wide) c.ink3 else c.ink2) }
                    if (wide) Txt(x.note, Modifier.weight(1.6f).padding(horizontal = Gap.m), Bench.type.body, c.ink2, 2)
                    Ico(Icons.Right, size = 20.dp, color = c.ink3)
                }
            }
            Section("Or by link", Modifier.padding(top = Gap.xl, bottom = Gap.xs))
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(Gap.s), Alignment.CenterVertically) { SearchField("", {}, "Address of a model", Modifier.weight(1f)); Btn("Get it", { a.fix("link") }, icon = Icons.Download) }
            Txt("“Open in slicer” buttons of these sites also lead here, from any browser on this device.", Modifier.padding(top = Gap.s), Bench.type.note, c.ink2)
        }
    }
}

/** A site in its own window: a thin bar with where one is, the page below it as the site made it. */
@Composable
fun SitePage(s: UiState, a: Actions) = Window { lanes, bars ->
    val c = Bench.colors
    val site = s.site1 ?: return@Window
    val control = remember { WebControl() }
    val narrow = lanes.width < 700.dp
    Column(Modifier.fillMaxSize().background(c.ground)) {
        Row(Modifier.fillMaxWidth().background(c.frame).padding(top = bars.top).line(c.line, Side.Bottom).heightIn(min = 48.dp).padding(start = bars.start, end = bars.end + Gap.xs), verticalAlignment = Alignment.CenterVertically) {
            IconBtn(Icons.Close, "Back to the plate", { a.go(bench.model.Step.Model) }); if (!narrow) Upright(24.dp)
            IconBtn(Icons.Back, "Page before", { control.back() })
            if (!narrow) IconBtn(Icons.Refresh, "Load again", { control.reload() })
            Row(Modifier.weight(1f).padding(horizontal = Gap.xs).height(36.dp).background(c.field, Corner.control).border(1.dp, c.line, Corner.control).padding(horizontal = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                Ico(Icons.Lock, size = 14.dp, color = c.ink3, label = "Safe connection"); Spacer(Modifier.width(Gap.s)); Txt(site.host, style = Bench.type.strong, lines = 1); if (!narrow) Txt("/model/bearing-bracket", style = Bench.type.body, color = c.ink3, lines = 1)
            }
            // ads of the sites: hidden with one switch, on small screens an icon that is on or off
            val hide = s.options["hideads"] ?: false
            if (narrow) IconBtn(Icons.Shield, "Hide ads", { a.option("hideads", !hide) }, on = hide)
            else Row(Modifier.press({ a.option("hideads", !hide) }, role = Role.Switch, state = if (hide) "On" else "Off").heightIn(min = 48.dp).padding(horizontal = Gap.s), verticalAlignment = Alignment.CenterVertically) { Txt("Hide ads", style = Bench.type.strong); Spacer(Modifier.width(Gap.s)); Switch(hide) }
            if (!narrow) IconBtn(Icons.Out, "Open in the browser", {})
            IconBtn(Icons.Globe, "Other sites", { a.page(Page.Sites) })
        }
        LocalPlatform.current.web.Page(site.start, {}, { a.answer("download:${it.url}") }, control, Modifier.weight(1f).fillMaxWidth().padding(start = bars.start, end = bars.end))
        if (bars.bottom > 0.dp) Spacer(Modifier.fillMaxWidth().height(bars.bottom).background(c.frame))
    }
}

// ---- learning ------------------------------------------------------------------------------------------------------------------

@Composable
fun LearnPage(s: UiState, a: Actions) = PageFrame("Learn", a::back) { lanes ->
    val c = Bench.colors
    val cols = when { lanes.width < 640.dp -> 1; lanes.width < 1100.dp -> 2; else -> 3 }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), horizontalAlignment = Alignment.CenterHorizontally) {
        Column(Modifier.widthIn(max = 1180.dp).fillMaxWidth().padding(if (cols == 1) Gap.l else Gap.xl)) {
            Txt("A lesson points at the next thing to touch and waits until it is done. What you are working on is put aside and comes back afterwards.", color = c.ink2)
            s.lessons.firstOrNull { it.done in 1 until it.steps.size }?.let { l ->
                Row(Modifier.fillMaxWidth().padding(top = Gap.l).background(c.mainSoft, Corner.control).mark(true, c.signal, Side.Start, 3.dp).padding(start = Gap.l, end = Gap.m, top = Gap.s, bottom = Gap.s), verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) { Txt(l.name, style = Bench.type.strong); Txt("You left at step ${l.done + 1} of ${l.steps.size}", style = Bench.type.note, color = c.ink2) }
                    Btn("Go on", { a.lesson(l.id, l.done) }, icon = Icons.Play)
                }
            }
            for ((g, list) in s.lessons.groupBy { it.group }) {
                Section(g, Modifier.padding(top = Gap.xl, bottom = Gap.s))
                for (row in list.chunked(cols)) Row(Modifier.fillMaxWidth().padding(bottom = Gap.s), Arrangement.spacedBy(Gap.s)) { for (l in row) LessonTile(l, a, Modifier.weight(1f)); repeat(cols - row.size) { Spacer(Modifier.weight(1f)) } }
            }
        }
    }
}

@Composable
private fun LessonTile(l: Lesson, a: Actions, modifier: Modifier) {
    val c = Bench.colors
    val finished = l.done >= l.steps.size
    Column(modifier.press({ a.lesson(l.id, if (finished) 0 else l.done) }, fill = c.field, edge = c.line).padding(Gap.l)) {
        Row(verticalAlignment = Alignment.CenterVertically) { Ico(l.icon, color = c.ink2); Spacer(Modifier.width(Gap.m)); Txt(l.name, Modifier.weight(1f), Bench.type.strong, lines = 1); if (finished) Ico(Icons.Check, size = 18.dp, color = c.good, label = "Done") }
        Txt(l.about, Modifier.padding(top = Gap.xs, bottom = Gap.m).heightIn(min = 36.dp), Bench.type.note, c.ink2, 2)
        Row(verticalAlignment = Alignment.CenterVertically) { LessonProgress(l.done + if (finished) 1 else 0, l.steps.size, Modifier.weight(1f)); Spacer(Modifier.width(Gap.m)); Num("${l.minutes}", "min", style = Bench.type.small, color = c.ink2) }
    }
}

// ---- plugins -------------------------------------------------------------------------------------------------------------------

@Composable
fun PluginsPage(s: UiState, a: Actions) = PageFrame("Plugins", a::back, end = { Btn("Add from a file", { a.plugin("+") }, kind = BtnKind.Quiet, icon = Icons.Folder); if (LocalLanes.current.width > 560.dp) Btn("Make a plugin", { a.plugin("new") }, icon = Icons.Braces) }) { lanes ->
    val c = Bench.colors
    val wide = lanes.frame == Frame.Wide
    val now = s.plugins.firstOrNull { it.id == s.plugin }
    @Composable fun list(m: Modifier) = Column(m.verticalScroll(rememberScrollState())) {
        if (wide) Row(Modifier.fillMaxWidth().line(c.line, Side.Bottom).padding(horizontal = Gap.l, vertical = 6.dp)) { Section("Plugin", Modifier.weight(1.5f)); Section("Author", Modifier.weight(0.8f)); Section("Reaches", Modifier.weight(1.4f)); Section("On", Modifier.width(38.dp)) }
        for (p in s.plugins) TableRow({ a.plugin(p.id) }, on = wide && p.id == s.plugin, min = 60.dp) {
            Column(Modifier.weight(1.5f).padding(vertical = Gap.s)) {
                Row(verticalAlignment = Alignment.CenterVertically) { Txt(p.name, Modifier.weight(1f, false), Bench.type.strong, lines = 1); if (p.problem != null) { Spacer(Modifier.width(6.dp)); Ico(Icons.Warn, size = 16.dp, color = c.warn, label = p.problem) } }
                Txt(p.what, Modifier.padding(end = Gap.m), Bench.type.note, c.ink2, if (wide) 1 else 2)
                if (!wide) Txt(p.author, style = Bench.type.note, color = c.ink3, lines = 1)
            }
            if (wide) { Txt(p.author, Modifier.weight(0.8f), Bench.type.body, c.ink2, 1); Reaches(p, Modifier.weight(1.4f)) }
            Box(Modifier.press({ a.plugin(p.id, !p.on) }, label = "${p.name} on or off", role = Role.Switch, state = if (p.on) "On" else "Off").heightIn(min = 48.dp).padding(horizontal = 4.dp), Alignment.Center) { Switch(p.on) }
        }
        if (s.plugins.isEmpty()) bench.parts.Empty(Icons.Plugins, "No plugins yet", "Add one from a file, or make your own.")
        else Txt("A plugin is a small program by someone else. It gets only what you allow here.", Modifier.padding(Gap.l), Bench.type.note, c.ink3)
    }
    if (wide) Row(Modifier.fillMaxSize()) { list(Modifier.weight(1f).fillMaxHeight()); Column(Modifier.width(lanes.right).fillMaxHeight().line(c.line, Side.Start)) { if (s.plugins.isEmpty()) { } else if (now != null) PluginDetail(now, a) else bench.parts.Empty(Icons.Plugins, "No plugin chosen", "Choose one to see what it does and what it can reach.") } }
    else if (now != null) PluginDetail(now, a, Modifier.fillMaxSize(), back = true) else list(Modifier.fillMaxSize())
}

@Composable
private fun Reaches(p: Plugin, modifier: Modifier) = Row(modifier, Arrangement.spacedBy(Gap.xs)) { for (r in p.reach.take(2)) Tag(r.title, tone = if (r.strong) Tone.Warn else null, icon = if (r.strong) Icons.Shield else null); if (p.reach.size > 2) Tag("+${p.reach.size - 2}") }

@Composable
private fun PluginDetail(p: Plugin, a: Actions, modifier: Modifier = Modifier, back: Boolean = false) {
    val c = Bench.colors
    Column(modifier.verticalScroll(rememberScrollState())) {
        Row(Modifier.fillMaxWidth().padding(start = if (back) 0.dp else Gap.l, end = Gap.l, top = Gap.m), verticalAlignment = Alignment.CenterVertically) {
            if (back) IconBtn(Icons.Back, "All plugins", { a.plugin(null) })
            Column(Modifier.weight(1f)) { Title(p.name); Txt("${p.version} by ${p.author}", style = Bench.type.note, color = c.ink2, lines = 1) }
        }
        Txt(p.what, Modifier.padding(horizontal = Gap.l, vertical = Gap.m), color = c.ink2)
        if (p.problem != null) bench.parts.Notice(Tone.Warn, "It stopped with an error", Modifier.padding(horizontal = Gap.m).padding(bottom = Gap.m), p.problem, listOf(bench.parts.Fix("Show the place", icon = Icons.Braces) { a.plugin("edit:${p.id}") }))
        Hair()
        Section("What it can reach", Modifier.padding(start = Gap.l, top = Gap.l, bottom = Gap.xs))
        for (r in p.reach) Row(Modifier.fillMaxWidth().heightIn(min = 52.dp).padding(horizontal = Gap.l), verticalAlignment = Alignment.CenterVertically) {
            Ico(if (r.strong) Icons.Shield else Icons.Check, size = 20.dp, color = if (r.strong) c.warn else c.ink3, label = if (r.strong) "Needs your trust" else "Harmless"); Spacer(Modifier.width(Gap.m)); Column { Txt(r.title, style = Bench.type.strong); Txt(r.note, style = Bench.type.note, color = c.ink2) }
        }
        SwitchRow("On", p.on, { a.plugin(p.id, it) })
        Row(Modifier.padding(horizontal = Gap.l, vertical = Gap.s), Arrangement.spacedBy(Gap.s)) { if (p.own) Btn("Edit", { a.plugin("edit:${p.id}") }, icon = Icons.Braces); Btn("Remove", { a.plugin("remove:${p.id}") }, kind = BtnKind.Danger, icon = Icons.Trash) }
    }
}

// ---- calibration ---------------------------------------------------------------------------------------------------------

/** Test prints that find one value each, in the order in which they build on one another. */
@Composable
fun CalibrationPage(s: UiState, a: Actions) = PageFrame("Calibration", a::back) { lanes ->
    val c = Bench.colors
    val wide = lanes.frame == Frame.Wide || lanes.frame == Frame.Low
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        Column(Modifier.widthIn(max = 1080.dp).fillMaxWidth()) {
            Txt("Each test prints a small part that shows one value. Go from top to bottom: each builds on the one before. The plate is cleared for a test.", Modifier.padding(horizontal = Gap.l, vertical = Gap.m), color = c.ink2)
            Row(Modifier.fillMaxWidth().line(c.line, Side.Top, Side.Bottom).padding(horizontal = Gap.l, vertical = Gap.m), verticalAlignment = Alignment.CenterVertically) {
                Txt("For", style = Bench.type.note, color = c.ink2); Spacer(Modifier.width(Gap.m))
                Txt("${s.printer.name}, ${s.material.type}", Modifier.weight(1f), Bench.type.strong, lines = 1); Txt(s.material.maker, style = Bench.type.note, color = c.ink2, lines = 1)
            }
            s.calibrations.forEachIndexed { n, x ->
                TableRow({ a.calibrate(x.id) }, min = if (wide) 60.dp else 72.dp) {
                    Num("${n + 1}", "", Modifier.width(28.dp), Bench.type.value, c.ink3)
                    Ico(x.icon, size = 24.dp, color = c.ink2); Spacer(Modifier.width(Gap.m))
                    if (wide) {
                        Txt(x.name, Modifier.weight(1f), Bench.type.strong, lines = 2); Txt(x.finds, Modifier.weight(1.8f).padding(end = Gap.m), Bench.type.note, c.ink2, 2); Txt(x.lands, Modifier.weight(1f), Bench.type.note, c.ink3, 2)
                    } else Column(Modifier.weight(1f).padding(vertical = Gap.s)) { Txt(x.name, style = Bench.type.strong); Txt(x.finds, style = Bench.type.note, color = c.ink2); Txt(x.lands, style = Bench.type.small, color = c.ink3) }
                    Ico(Icons.Right, size = 20.dp, color = c.ink3)
                }
            }
        }
    }
}

/** The tests of the engine, with what they find and where the result belongs. */
val CALIBRATIONS = listOf(
    bench.model.Calibration("temp", "Temperature", "A tower printed hotter from floor to floor. Take the one with clean overhangs and firm layers.", "Material, nozzle temperature", Icons.Thermo),
    bench.model.Calibration("max_flowrate", "Highest flow", "How much plastic the nozzle melts in a second before lines get thin.", "Material, highest volumetric speed", Icons.Drop),
    bench.model.Calibration("pa", "Pressure advance", "Sharp corners and even lines when the head slows down and speeds up.", "Material, pressure advance", Icons.Gauge),
    bench.model.Calibration("flowrate", "Flow ratio", "Closed surfaces: no gaps between lines, no ridges.", "Material, flow ratio", Icons.Surface),
    bench.model.Calibration("retraction", "Retraction", "How far the material is pulled back so that no threads hang between two parts.", "Printer, nozzle, retraction length", Icons.Undo),
    bench.model.Calibration("cornering", "Cornering", "How fast the head may take a corner before it swings.", "Print, speed, jerk or junction deviation", Icons.Square),
    bench.model.Calibration("is_freq", "Input shaping, frequency", "Ripples behind sharp edges: the frequency at which the printer swings.", "Printer firmware", Icons.Steps),
    bench.model.Calibration("is_damp", "Input shaping, damping", "The same with the frequency found before: how fast the swing dies down.", "Printer firmware", Icons.Level),
    bench.model.Calibration("vfa", "Fine upright lines", "A tower printed faster from floor to floor. Shows the speeds at which the motors leave marks.", "Print, speed of the outer wall", Icons.Ruler),
)
