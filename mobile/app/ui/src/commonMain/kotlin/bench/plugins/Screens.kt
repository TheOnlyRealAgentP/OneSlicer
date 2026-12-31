package bench.plugins

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import bench.icons.Ico
import bench.icons.Icons
import bench.parts.*
import bench.platform.LocalPlatform
import bench.theme.*
import kotlinx.coroutines.launch

/** The pictures a plugin can choose, by the name in its title block. */
val PLUGIN_ICONS = linkedMapOf(
    "plugin" to Icons.Plugins, "pause" to Icons.Pause, "wave" to Icons.Fuzzy, "stamp" to Icons.Text, "list" to Icons.Steps, "eye" to Icons.Eye, "page" to Icons.File, "coin" to Icons.Coins, "grid" to Icons.Pattern,
    "layers" to Icons.Layers, "wall" to Icons.Wall, "infill" to Icons.Infill, "nozzle" to Icons.Nozzle, "box" to Icons.Box, "ruler" to Icons.Ruler, "magnet" to Icons.Magnet, "brush" to Icons.Brush, "timer" to Icons.Timer,
    "weight" to Icons.Weight, "star" to Icons.Star, "bulb" to Icons.Bulb, "bolt" to Icons.Bolt, "fan" to Icons.Fan, "thermo" to Icons.Thermo, "terminal" to Icons.Terminal,
)
private fun iconOf(name: String, kind: String) = PLUGIN_ICONS[name] ?: when (kind) { "slicing-pipeline" -> Icons.Layers; "script" -> Icons.Play; "pages" -> Icons.File; "resource-texture" -> Icons.Pattern; "printer-connection" -> Icons.Printer; else -> Icons.Plugins }

@Composable
fun PluginStudio(s: Studio, onClose: () -> Unit) {
    LaunchedEffect(s) { s.refresh() }
    BoxWithConstraints(Modifier.fillMaxSize().background(Bench.colors.ground).solid()) {
        val lanes = Lanes.of(maxWidth, maxHeight, androidx.compose.ui.platform.LocalDensity.current.fontScale)
        CompositionLocalProvider(LocalLanes provides lanes) {
            val m = s.maker
            Column(Modifier.fillMaxSize().padding(LocalPlatform.current.bars())) {
                if (m != null) MakerScreen(s, m, lanes) else if (s.choosing) Choose(s, lanes) else Shelf(s, lanes, onClose)
            }
            (m?.said ?: s.said)?.let { t -> Said(t, if (m?.said == null && s.undelete != null) ({ s.bringBack() }) else null) { m?.said = null; s.heard() } }
        }
    }
}

/** the main action in a bar: as wide as its words */
@Composable
internal fun Main(text: String, act: () -> Unit, icon: androidx.compose.ui.graphics.vector.ImageVector? = null) = MainAction(text, act, Modifier.width(IntrinsicSize.Max), icon = icon, height = 40.dp)

/** A sentence at the bottom that goes away. */
@Composable
private fun BoxScope.Said(text: String, undo: (() -> Unit)?, onGone: () -> Unit) {
    val c = Bench.colors
    LaunchedEffect(text) { kotlinx.coroutines.delay(if (undo != null) 9000 else 6000); onGone() }
    Row(Modifier.align(Alignment.BottomCenter).padding(Gap.l).imePadding().widthIn(max = 560.dp).floating(c.edge, raised = true).padding(start = Gap.l), verticalAlignment = Alignment.CenterVertically) {
        Txt(text, Modifier.weight(1f, false).padding(vertical = Gap.m)); if (undo != null) Btn("Bring it back", undo, kind = BtnKind.Quiet); IconBtn(Icons.Close, "Close", onGone, color = c.ink2)
    }
}

@Composable
private fun Bar(title: String, back: String, onBack: () -> Unit, note: String? = null, end: @Composable RowScope.() -> Unit = {}) {
    val c = Bench.colors
    Row(Modifier.fillMaxWidth().background(c.frame).line(c.line, Side.Bottom).heightIn(min = 52.dp).padding(end = Gap.xs), verticalAlignment = Alignment.CenterVertically) {
        IconBtn(Icons.Back, back, onBack)
        Column(Modifier.weight(1f).padding(start = Gap.xs)) { Txt(title, Modifier.semantics { heading() }, Bench.type.title, lines = 1); if (note != null) Txt(note, style = Bench.type.small, color = c.ink3, lines = 1) }
        end()
    }
}

// ---- the list ------------------------------------------------------------------------------------------------------------------

@Composable
private fun Shelf(s: Studio, lanes: Lanes, onClose: () -> Unit) {
    val c = Bench.colors; val wide = lanes.frame == Frame.Wide; val scope = rememberCoroutineScope()
    val pick = { scope.launch { s.host.pick()?.let { s.install(it.first, it.second) } }; Unit }
    val now = s.now
    if (!wide && now != null) { Bar(now.name, "All plugins", { s.open = null }); Detail(s, now, Modifier.weightless()); return }
    Bar("Plugins", "Close", onClose) {
        if (lanes.width > 560.dp) { Btn("Install a file", pick, kind = BtnKind.Quiet, icon = Icons.Folder); Spacer(Modifier.width(Gap.s)); Main("Make a plugin", { s.choosing = true }, Icons.Plus) }
        else { IconBtn(Icons.Folder, "Install a file", pick); IconBtn(Icons.Plus, "Make a plugin", { s.choosing = true }) }
    }
    Row(Modifier.fillMaxSize()) {
        Column(Modifier.weight(1f).fillMaxHeight().verticalScroll(rememberScrollState())) {
            for (n in s.notes) Notice(Tone.Warn, n.title, Modifier.padding(start = Gap.m, end = Gap.m, top = Gap.m), n.text, onClose = { s.noteDone(n) })
            if (s.trouble.isNotEmpty()) Notice(Tone.Bad, "Plugins do not work", Modifier.padding(Gap.m), s.trouble)
            val (mine, others) = s.list.partition { it.id != null }
            if (mine.isNotEmpty()) { Section("Made by you", Modifier.padding(start = Gap.l, top = Gap.l, bottom = Gap.xs)); for (e in mine) Line(s, e, wide) }
            if (others.isNotEmpty()) { Section("From others", Modifier.padding(start = Gap.l, top = Gap.l, bottom = Gap.xs)); for (e in others) Line(s, e, wide) }
            if (s.list.isEmpty()) Column(Modifier.fillMaxWidth().padding(Gap.xl), horizontalAlignment = Alignment.CenterHorizontally) {
                Ico(Icons.Plugins, size = 32.dp, color = c.ink3); Title("No plugins yet", Modifier.padding(top = Gap.m))
                Txt("A plugin teaches the slicer something new: a pause at a height, wavy walls, a page of your own. Start from a ready one and change its values.", Modifier.padding(vertical = Gap.s).widthIn(max = 420.dp), Bench.type.note, c.ink2, align = androidx.compose.ui.text.style.TextAlign.Center)
                Btn("Make a plugin", { s.choosing = true }, icon = Icons.Plus)
            }
            Spacer(Modifier.height(Gap.xxl))
        }
        if (wide) Box(Modifier.width(lanes.right).fillMaxHeight().background(c.panel).line(c.line, Side.Start)) {
            if (now != null) Detail(s, now, Modifier.fillMaxSize()) else if (s.list.isNotEmpty()) Empty(Icons.Plugins, "Pick a plugin", "Here you see what it does and what it can reach.")
        }
    }
}

private fun Modifier.weightless() = fillMaxSize()

@Composable
private fun Line(s: Studio, e: Entry, wide: Boolean) {
    val c = Bench.colors
    TableRow({ s.open = e.key }, on = wide && s.open == e.key, min = 60.dp) {
        Ico(iconOf(e.icon, e.kind), size = 22.dp, color = if (e.on) c.ink else c.ink3); Spacer(Modifier.width(Gap.m))
        Column(Modifier.weight(1f).padding(vertical = Gap.s, horizontal = 0.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Txt(e.name, Modifier.weight(1f, false), Bench.type.strong, lines = 1)
                if (e.used) { Spacer(Modifier.width(6.dp)); Tag("in use", signal = true) }
                if (e.draft) { Spacer(Modifier.width(6.dp)); Tag("not saved") }
                if (e.trouble != null || e.broken != null) { Spacer(Modifier.width(6.dp)); Ico(Icons.Warn, size = 16.dp, color = c.warn, label = "Has a problem") }
            }
            Txt(listOf(kindTitle(e.kind), if (e.id == null) e.author else "").filter { it.isNotEmpty() }.joinToString(" \u00b7 "), style = Bench.type.note, color = c.ink2, lines = 1)
        }
        val busy = e.loading || e.key in s.working
        if (busy) Txt("\u2026", Modifier.padding(end = Gap.s), Bench.type.strong, c.ink3)
        Box(Modifier.press({ s.turn(e, !e.on) }, enabled = !busy && e.broken == null, label = "${e.name} on or off", role = Role.Switch, state = if (e.on) "On" else "Off").heightIn(min = 48.dp).padding(horizontal = Gap.s), Alignment.Center) { Switch(e.on, enabled = !busy) }
    }
}

@Composable
private fun Detail(s: Studio, e: Entry, modifier: Modifier) {
    val c = Bench.colors
    var sure by remember(e.key) { mutableStateOf(false) }; var more by remember(e.key) { mutableStateOf(false) }
    Column(modifier.verticalScroll(rememberScrollState()).padding(bottom = Gap.xxl)) {
        Row(Modifier.fillMaxWidth().padding(start = Gap.l, end = Gap.l, top = Gap.l), verticalAlignment = Alignment.Top) {
            Ico(iconOf(e.icon, e.kind), size = 28.dp, color = c.ink); Spacer(Modifier.width(Gap.m))
            Column(Modifier.weight(1f)) { Title(e.name); Txt(listOf(if (e.version.isNotEmpty()) "Version ${e.version}" else "", if (e.author.isNotEmpty()) "by ${e.author}" else if (e.id == null) "author not given" else "").filter { it.isNotEmpty() }.joinToString(" "), style = Bench.type.note, color = c.ink2) }
        }
        if (e.about.isNotEmpty()) Txt(e.about, Modifier.padding(horizontal = Gap.l, vertical = Gap.m), color = c.ink2)
        val bad = e.broken ?: e.trouble?.text
        if (bad != null) Notice(Tone.Warn, if (e.broken != null) "This file cannot be used" else "It cannot be turned on", Modifier.padding(horizontal = Gap.m, vertical = Gap.xs), bad + (e.trouble?.line?.takeIf { it > 0 }?.let { " (line $it)" } ?: ""),
            fixes = listOfNotNull(if (e.id != null && e.trouble != null) bench.parts.Fix("Show the place", icon = Icons.Braces) { s.edit(e.id, e.key); s.maker?.let { m -> m.goLine(maxOf(1, e.trouble.line)) } } else null, if (e.trouble != null && e.trouble.detail != bad) bench.parts.Fix(if (more) "Hide the details" else "Details") { more = !more } else null))
        if (more) SelectionContainer(Modifier.padding(horizontal = Gap.l, vertical = Gap.s)) { Txt(e.trouble?.detail.orEmpty(), style = Bench.type.code, color = c.ink2) }
        FlowRow(Modifier.padding(horizontal = Gap.l, vertical = Gap.xs), Arrangement.spacedBy(Gap.s)) {
            if (e.id != null) Main("Edit", { s.edit(e.id, e.key) }, Icons.Pencil)
            if (e.on && e.parts.any { it.kind == "script" }) Btn("Run", { s.run(e) }, icon = Icons.Play, enabled = e.key !in s.working)
            e.parts.firstOrNull { it.page != null }?.let { p -> if (e.on) Btn("Open the page", { s.host.openPage(p.page!!) }, icon = Icons.Go) }
        }
        s.results[e.key]?.let { r ->
            Notice(if (r.good) Tone.Good else Tone.Bad, r.title, Modifier.padding(Gap.m), r.text.ifEmpty { null }, fixes = if (r.undo) listOf(bench.parts.Fix("Take the changes back", icon = Icons.Undo) { s.undoRun(e) }) else emptyList())
            Changes(r.changed, Modifier.padding(horizontal = Gap.l))
        }
        SwitchRow("On", e.on, { s.turn(e, it) }, enabled = e.key !in s.working && e.broken == null, note = if (e.loading) "Turning it on\u2026" else null)
        if (e.on && e.slicing) SwitchRow("Use it when slicing", e.used, { s.use(e, it) }, note = "Belongs to the process settings, like infill or walls", enabled = e.key !in s.working)
        if (e.allowed.isNotEmpty()) {
            Section("What you allowed it", Modifier.padding(start = Gap.l, top = Gap.m))
            for (a in e.allowed) Row(Modifier.fillMaxWidth().padding(start = Gap.l, end = Gap.xs), verticalAlignment = Alignment.CenterVertically) { Txt(a.text, Modifier.weight(1f)); IconBtn(Icons.Close, "Take back: ${a.text}", { s.takeBack(e, a) }, color = c.ink2) }
        }
        if (e.reach != null) { Hair(Modifier.padding(vertical = Gap.s)); ReachList(e.reach, Modifier.padding(horizontal = Gap.l)) }
        Hair(Modifier.padding(vertical = Gap.s))
        FlowRow(Modifier.padding(horizontal = Gap.l), Arrangement.spacedBy(Gap.s)) {
            if (e.id != null) { Btn("Share", { s.export(e.id)?.let { s.host.share(it) } }, icon = Icons.Share); Btn("Copy", { s.copy(e.id) }, icon = Icons.Copies) }
            else if (!e.wheel && e.broken == null) Btn("Make my own version", { s.change(e) }, icon = Icons.Pencil)
            Btn(if (e.id != null) "Delete" else "Remove", { sure = true }, kind = BtnKind.Danger, icon = Icons.Trash)
        }
        if (sure) Notice(Tone.Warn, if (e.id != null) "Delete “${e.name}”?" else "Remove “${e.name}”?", Modifier.padding(Gap.m), if (e.id != null) "All its versions go too. You can bring it back for a moment." else "You need its file to install it again.",
            fixes = listOf(bench.parts.Fix(if (e.id != null) "Delete" else "Remove", true) { sure = false; if (e.id != null) s.delete(e) else s.uninstall(e) }, bench.parts.Fix("Keep it") { sure = false }))
    }
}

/** settings a script changed: what they were and what they are */
@Composable
private fun Changes(l: List<Triple<String, String, String>>, modifier: Modifier) { if (l.isNotEmpty()) Column(modifier) { Section("Settings it changed"); for ((n, a, b) in l.take(20)) Txt("$n: $a \u2192 $b", Modifier.padding(vertical = 2.dp)) } }

/** What it can reach, by reading its text: the dangerous things first. */
@Composable
fun ReachList(r: Reach, modifier: Modifier = Modifier) {
    val c = Bench.colors
    Column(modifier) {
        Section("What it can reach", Modifier.padding(top = Gap.s, bottom = Gap.xs))
        for (k in r.kinds) Row(Modifier.fillMaxWidth().padding(vertical = 5.dp)) { Ico(Icons.Plugins, size = 20.dp, color = c.ink3); Spacer(Modifier.width(Gap.m)); Txt(k, style = Bench.type.strong) }
        for (l in r.lines) Row(Modifier.fillMaxWidth().padding(vertical = 5.dp)) {
            val color = when (l.weight) { "danger" -> c.bad; "care" -> c.warn; else -> c.ink3 }
            Ico(when (l.weight) { "danger" -> Icons.Bad; "care" -> Icons.Shield; else -> Icons.Check }, size = 20.dp, color = color, label = when (l.weight) { "danger" -> "Dangerous"; "care" -> "Needs your trust"; else -> "Usual" }); Spacer(Modifier.width(Gap.m))
            Txt(l.text, Modifier.weight(1f), if (l.weight == "normal") Bench.type.body else Bench.type.strong)
        }
        if (r.asks.isNotEmpty()) { Section("It asks for this itself", Modifier.padding(top = Gap.s, bottom = Gap.xs)); for (a in r.asks) Txt(a.text, Modifier.padding(vertical = 2.dp)) }
        if (r.hosts.isNotEmpty()) Txt("Addresses in it: " + r.hosts.joinToString(", "), Modifier.padding(vertical = Gap.xs), Bench.type.note, c.ink2)
        if (r.packages.isNotEmpty()) Txt("Fetches from the internet: " + r.packages.joinToString(", "), Modifier.padding(vertical = Gap.xs), Bench.type.note, c.ink2)
    }
}

// ---- a new one -----------------------------------------------------------------------------------------------------------------

@Composable
private fun Choose(s: Studio, lanes: Lanes) {
    val c = Bench.colors; val scope = rememberCoroutineScope()
    Bar("Make a plugin", "Back", { s.choosing = false }, "Start from one that works, then change it") { Btn("Open a file", { scope.launch { s.host.pick()?.let { s.choosing = false; s.bringIn(it.first, it.second) } } }, kind = BtnKind.Quiet, icon = Icons.Folder) }
    val columns = when { lanes.width > 1000.dp -> 3; lanes.width > 620.dp -> 2; else -> 1 }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(Gap.m)) {
        for (row in s.templates.chunked(columns)) Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min)) {
            for (t in row) Row(Modifier.weight(1f).fillMaxHeight().padding(Gap.xs).press({ s.make(t) }, label = t.title, edge = c.edge, fill = c.panel).padding(Gap.l)) {
                Ico(iconOf(t.icon, ""), size = 28.dp, color = c.ink); Spacer(Modifier.width(Gap.m))
                Column(Modifier.weight(1f)) { Txt(t.title, style = Bench.type.title); Txt(t.text, Modifier.padding(vertical = Gap.xs), Bench.type.note, c.ink2); Tag(t.kind) }
            }
            repeat(columns - row.size) { Spacer(Modifier.weight(1f)) }
        }
    }
}

// ---- the maker -----------------------------------------------------------------------------------------------------------------

@Composable
private fun ColumnScope.MakerScreen(s: Studio, m: Maker, lanes: Lanes) {
    val c = Bench.colors
    val wide = lanes.width >= 840.dp
    var menu by remember { mutableStateOf(false) }; var name by remember { mutableStateOf(false) }
    val title = m.head.text("name").ifEmpty { m.id }
    Bar(title, "All plugins", { s.closeMaker() }, if (m.changed) "Not saved" else "Saved") {
        IconBtn(Icons.Undo, "Undo", m::undo, enabled = m.canUndo)
        if (lanes.width > 420.dp) IconBtn(Icons.Redo, "Redo", m::redo, enabled = m.canRedo)
        if (lanes.width > 640.dp) { IconBtn(Icons.Search, "Find", { m.find("") }); Btn("Save", { if (m.save()) m.said = "Saved." }, kind = BtnKind.Quiet, icon = Icons.Save, enabled = m.changed) }
        Box {
            IconBtn(Icons.More, "More", { menu = true })
            Menu(menu, { menu = false }, listOfNotNull(
                if (lanes.width <= 640.dp) MenuItem("Save", Icons.Save, enabled = m.changed) { if (m.save()) m.said = "Saved." } else null,
                if (lanes.width <= 420.dp) MenuItem("Redo", Icons.Redo, enabled = m.canRedo) { m.redo() } else null,
                if (lanes.width <= 640.dp) MenuItem("Find", Icons.Search) { m.find("") } else null,
                MenuItem("Larger text", Icons.Plus, "Ctrl +") { m.size(1) }, MenuItem("Smaller text", Icons.Minus, "Ctrl -") { m.size(-1) }, MenuItem.LINE,
                MenuItem("Share as a file", Icons.Share) { if (m.save()) s.export(m.id)?.let { s.host.share(it) } },
                MenuItem("Make a copy", Icons.Copies) { if (m.save()) s.copy(m.id) }, MenuItem("Delete", Icons.Trash, danger = true) { name = true }))
        }
        if (m.running != null) Btn("Stop", m::stop, icon = Icons.Stop, kind = BtnKind.Danger)
        else { if (wide) { Btn("Check", { if (m.check() && m.problems.isEmpty()) m.said = "No mistakes found." }, icon = Icons.Check); Spacer(Modifier.width(Gap.s)) }; Main(if ("slicing-pipeline" in m.kinds) "Try" else "Run", m::run, Icons.Play) }
    }
    if (name) Notice(Tone.Warn, "Delete “$title”?", text = "All its versions go too. You can bring it back for a moment.", fixes = listOf(bench.parts.Fix("Delete", true) { name = false; s.list.firstOrNull { it.key == m.key }?.let { s.delete(it) } ?: s.delete(Entry(m.key, m.id, false, title, "", "", "", "", "")) }, bench.parts.Fix("Keep it") { name = false }))
    if (m.hadDraft) Notice(Tone.Info, "What you typed last was not saved", text = "It is still here. Undo brings back the saved text.", onClose = { m.hadDraft = false })
    if (m.finding != null) FindBar(m)
    if (wide) Row(Modifier.weight(1f)) {
        Column(Modifier.weight(1f)) { Editor(m, Modifier.weight(1f).fillMaxWidth()); ProblemList(m, 132.dp); if (WindowInsets.ime.getBottom(androidx.compose.ui.platform.LocalDensity.current) > 0) KeyRow(m, Modifier.imePadding()) }
        Column(Modifier.width(lanes.right).fillMaxHeight().background(c.panel).line(c.line, Side.Start)) {
            val tabs = listOf(Tab.Values, Tab.Result, Tab.Help, Tab.Versions, Tab.About)
            Tabs(tabs, if (m.tab == Tab.Code) Tab.Values else m.tab) { m.tab = it }
            Side(m, if (m.tab == Tab.Code) Tab.Values else m.tab, Modifier.weight(1f))
        }
    } else {
        Tabs(Tab.entries, m.tab) { m.tab = it }
        if (m.tab == Tab.Code) { Editor(m, Modifier.weight(1f).fillMaxWidth()); ProblemList(m, 96.dp); KeyRow(m, Modifier.imePadding()) } else Side(m, m.tab, Modifier.weight(1f).imePadding())
    }
}

@Composable
private fun Tabs(tabs: List<Tab>, now: Tab, onPick: (Tab) -> Unit) {
    val c = Bench.colors
    Row(Modifier.fillMaxWidth().background(c.frame).line(c.line, Side.Bottom).horizontalScroll(rememberScrollState())) {
        for (t in tabs) Box(Modifier.press({ onPick(t) }, role = Role.Tab, selected = t == now).mark(t == now, c.signal).heightIn(min = 44.dp).padding(horizontal = 14.dp), Alignment.Center) { Txt(t.title, style = Bench.type.strong, color = if (t == now) c.ink else c.ink2, lines = 1) }
    }
}

@Composable
private fun FindBar(m: Maker) {
    Row(Modifier.fillMaxWidth().background(Bench.colors.panel).line(Bench.colors.line, Side.Bottom).padding(horizontal = Gap.s, vertical = Gap.xs), verticalAlignment = Alignment.CenterVertically) {
        SearchField(m.finding.orEmpty(), { m.find(it) }, "Find in the text", Modifier.weight(1f).widthIn(max = 420.dp))
        Txt(if (m.found.isEmpty()) (if (m.finding.isNullOrEmpty()) "" else "none") else "${m.foundAt + 1} of ${m.found.size}", Modifier.padding(horizontal = Gap.s), Bench.type.note, Bench.colors.ink2)
        IconBtn(Icons.Up, "The one before", { m.next(-1) }, enabled = m.found.isNotEmpty()); IconBtn(Icons.Down, "The next one", { m.next(1) }, enabled = m.found.isNotEmpty()); IconBtn(Icons.Close, "Close", { m.find(null) })
    }
}

/** Mistakes under the text; a press goes there. */
@Composable
private fun ProblemList(m: Maker, high: Dp) {
    if (m.problems.isEmpty()) return
    val c = Bench.colors
    Column(Modifier.fillMaxWidth().heightIn(max = high).background(c.panel).line(c.line, Side.Top).verticalScroll(rememberScrollState())) {
        for (p in m.problems.take(30)) Row(Modifier.fillMaxWidth().press({ m.go(p.start) }, label = p.text).padding(horizontal = Gap.m, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
            Ico(if (p.level == "error") Icons.Bad else Icons.Warn, size = 18.dp, color = if (p.level == "error") c.bad else c.warn, label = if (p.level == "error") "Mistake" else "Hint"); Spacer(Modifier.width(Gap.s))
            Txt("Line ${p.line}", Modifier.widthIn(min = 56.dp), Bench.type.note, c.ink3, 1)
            Txt(p.text, Modifier.weight(1f), Bench.type.note)
            if (p.fix != null) Btn(p.fix.label, { m.fix(p.fix) }, kind = BtnKind.Quiet, icon = Icons.Bulb)
        }
    }
}

@Composable
private fun Side(m: Maker, tab: Tab, modifier: Modifier) = when (tab) {
    Tab.Values -> Values(m, modifier)
    Tab.Result, Tab.Code -> Result(m, modifier)
    Tab.Help -> Help(m, modifier)
    Tab.Versions -> Versions(m, modifier)
    Tab.About -> About(m, modifier)
}

/** The values at the top of the program as a form. */
@Composable
private fun Values(m: Maker, modifier: Modifier) = Column(modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(Gap.l)) {
    val c = Bench.colors
    if (m.head.text("description").isNotEmpty()) Txt(m.head.text("description"), Modifier.padding(bottom = Gap.m), color = c.ink2)
    if (m.knobs.isEmpty()) Txt("Lines like  HEIGHT_MM = 20  # how high (0 to 300)  at the top of the program show up here as fields.", style = Bench.type.note, color = c.ink3)
    for (k in m.knobs) Column(Modifier.fillMaxWidth().padding(vertical = Gap.s)) {
        val label = k.name.lowercase().replace('_', ' ').replaceFirstChar { it.uppercase() }
        if (k.kind == "switch") SwitchRow(label, k.value == true, { m.set(k, if (it) "true" else "false") }, note = k.note.ifEmpty { null })
        else {
            Txt(label, style = Bench.type.strong); if (k.note.isNotEmpty()) Txt(k.note.replaceFirstChar { it.uppercase() }, Modifier.padding(bottom = 6.dp), Bench.type.note, c.ink2)
            if (k.choices.isNotEmpty()) FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) { for (x in k.choices) Btn(x, { m.set(k, x) }, on = x == k.value.toString()) }
            else TextField(k.value.let { if (it is Double && it == it.toLong().toDouble()) it.toLong().toString() else it.toString() }, label, { v -> val before = m.text.text; m.said = null; m.set(k, v.replace(',', '.').takeIf { k.kind != "text" } ?: v); m.said == null || m.text.text != before }, Modifier.fillMaxWidth())
        }
    }
}

@Composable
private fun Result(m: Maker, modifier: Modifier) = Column(modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(Gap.m)) {
    val c = Bench.colors
    m.running?.let { MainBusy(it, 0, m::stop, Modifier.fillMaxWidth().padding(bottom = Gap.s)) }
    val o = m.outcome
    if (o != null) {
        Notice(if (o.good) Tone.Good else if (o.trouble?.stopped == true) Tone.Info else Tone.Bad, o.title, text = o.text.ifEmpty { null }, fixes = listOfNotNull(o.trouble?.line?.takeIf { it > 0 }?.let { n -> bench.parts.Fix("Go to line $n", true, Icons.Braces) { m.goLine(n) } }, o.page?.let { p -> bench.parts.Fix("Open the page", true, Icons.Go) { m.openPage(p) } }))
        if (o.numbers.isNotEmpty()) Column(Modifier.fillMaxWidth().padding(vertical = Gap.m)) {
            Row(Modifier.fillMaxWidth().padding(horizontal = Gap.s)) { Spacer(Modifier.weight(1f)); Section("before", Modifier.weight(1f)); Section("with it", Modifier.weight(1f)) }
            for ((name, a, b) in o.numbers) Row(Modifier.fillMaxWidth().line(c.line, Side.Bottom).padding(horizontal = Gap.s, vertical = 6.dp)) { Txt(name, Modifier.weight(1f), Bench.type.strong); Txt(a.ifEmpty { "\u2013" }, Modifier.weight(1f), color = c.ink2); Txt(b, Modifier.weight(1f), Bench.type.strong, if (a != b && a.isNotEmpty()) c.signalInk else c.ink) }
        }
        Changes(o.changed, Modifier.padding(vertical = Gap.s))
        if (o.file.isNotEmpty()) Txt(o.file, Modifier.padding(vertical = Gap.xs), Bench.type.strong)
        for (p in o.places) Column(Modifier.fillMaxWidth().padding(vertical = Gap.xs).background(c.field, Corner.control).padding(Gap.s)) {
            Txt("Line ${p.line}" + if (p.height.isEmpty()) "" else ", at ${p.height}", style = Bench.type.small, color = c.ink3)
            for (x in p.old.take(4)) Txt("- $x", style = Bench.type.code, color = c.bad, lines = 1); for (x in p.new.take(6)) Txt("+ $x", style = Bench.type.code, color = c.good, lines = 1)
        }
        if (o.undo) FlowRow(Modifier.padding(vertical = Gap.s), Arrangement.spacedBy(Gap.s)) { if (o.good && o.changed.isEmpty()) { Btn("Look at it", { m.openModel() }, icon = Icons.Preview); Btn("Keep using it", m::keep, icon = Icons.Check) }; Btn("Take it back", m::undoTry, icon = Icons.Undo) }
        if (o.trouble != null && o.trouble.detail.isNotEmpty() && o.trouble.detail != o.text) { var more by remember(o) { mutableStateOf(false) }; Btn(if (more) "Hide the details" else "Details", { more = !more }, kind = BtnKind.Quiet); if (more) SelectionContainer { Txt(o.trouble.detail, style = Bench.type.code, color = c.ink2) } }
    }
    if (m.output.isNotEmpty()) { Section("What it printed", Modifier.padding(top = Gap.m, bottom = Gap.xs)); SelectionContainer { Column(Modifier.fillMaxWidth().background(c.field, Corner.control).padding(Gap.s)) { for (l in m.output) Txt(l.text, style = Bench.type.code, color = if (l.error) c.bad else c.ink) } } }
    if (o == null && m.output.isEmpty() && m.running == null) Txt(if ("slicing-pipeline" in m.kinds) "Try slices the plate with this plugin and shows here what changed. Nothing stays unless you keep it." else "What the plugin does and prints shows up here.", Modifier.padding(Gap.s), Bench.type.note, c.ink3)
}

/** The functions a plugin can use, taken from the slicer itself. */
@Composable
private fun Help(m: Maker, modifier: Modifier) = Column(modifier.fillMaxWidth()) {
    val c = Bench.colors
    LaunchedEffect(m) { if (m.help.isEmpty()) m.help("") }
    SearchField(m.helpWords, m::help, "Find a function", Modifier.padding(Gap.m).fillMaxWidth(), onClear = { m.help("") })
    var open by remember { mutableStateOf<String?>(null) }; var topic by remember { mutableStateOf<String?>(null) }
    Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = Gap.m)) {
        for (t in m.help) {
            val title = t.text("title"); val shown = title.isEmpty() || topic == title
            if (title.isNotEmpty()) Row(Modifier.fillMaxWidth().press({ topic = if (shown) null else title }, label = title).heightIn(min = 44.dp), verticalAlignment = Alignment.CenterVertically) { Column(Modifier.weight(1f)) { Txt(title, style = Bench.type.strong); if (t.text("text").isNotEmpty()) Txt(t.text("text"), style = Bench.type.note, color = c.ink2) }; Ico(if (shown) Icons.Up else Icons.Down, size = 18.dp, color = c.ink3) }
            if (shown) for (i in t.all("items").take(120)) {
                val path = i.text("path")
                Column(Modifier.fillMaxWidth().press({ open = if (open == path) null else path }, label = path).padding(vertical = 6.dp, horizontal = Gap.s)) {
                    Txt((if (i.text("owner").isEmpty()) "" else i.text("owner") + " \u203a ") + (i["calls"].items().firstOrNull()?.toString() ?: i.text("name")), style = Bench.type.code)
                    if (i.text("text").isNotEmpty()) Txt(i.text("text"), style = Bench.type.note, color = c.ink2, lines = if (open == path) 30 else 1)
                    if (open == path) {
                        for (p in i.all("params")) Txt(p.text("name") + ": " + p.text("type") + (p["default"]?.let { ", $it when left out" } ?: ""), Modifier.padding(start = Gap.m), Bench.type.note)
                        if (i.text("gives").isNotEmpty()) Txt("Gives " + i.text("gives"), Modifier.padding(start = Gap.m), Bench.type.note)
                        if (i.text("value").isNotEmpty()) Txt("Value " + i.text("value"), Modifier.padding(start = Gap.m), Bench.type.note)
                        Btn("Put it into the text", { m.insert(i.text("insert")) }, kind = BtnKind.Quiet, icon = Icons.Plus)
                    }
                }
            }
        }
        if (m.help.all { it.all("items").isEmpty() }) Txt("Nothing found. Try another word.", Modifier.padding(Gap.s), Bench.type.note, c.ink3)
        Spacer(Modifier.height(Gap.xl))
    }
}

@Composable
private fun Versions(m: Maker, modifier: Modifier) = Column(modifier.fillMaxWidth().verticalScroll(rememberScrollState())) {
    val c = Bench.colors
    LaunchedEffect(m) { m.loadVersions() }
    var open by remember { mutableStateOf<Long?>(null) }
    Txt("Every save is kept. Going back never loses what is there now.", Modifier.padding(Gap.l), Bench.type.note, c.ink3)
    for (v in m.versions) Column(Modifier.fillMaxWidth().line(c.line, Side.Bottom)) {
        Row(Modifier.fillMaxWidth().press({ open = if (open == v.n) null else v.n }, label = "Version ${v.n}").heightIn(min = 48.dp).padding(horizontal = Gap.l), verticalAlignment = Alignment.CenterVertically) {
            Num("${v.n}", modifier = Modifier.width(36.dp)); Column(Modifier.weight(1f)) { Txt(ago(v.ms), style = Bench.type.strong); if (v.note.isNotEmpty()) Txt(v.note, style = Bench.type.note, color = c.ink2, lines = 1) }; if (v.keep) Ico(Icons.Star, size = 16.dp, color = c.signalInk, label = "Marked")
        }
        if (open == v.n) Column(Modifier.padding(horizontal = Gap.l).padding(bottom = Gap.m)) {
            TextField(v.note, "A name for this version", { m.mark(v, it, null); true }, Modifier.fillMaxWidth(), hint = "A name for this version")
            FlowRow(Modifier.padding(vertical = Gap.s), Arrangement.spacedBy(Gap.s)) { Btn("Go back to this", { m.restore(v) }, icon = Icons.History); Btn(if (v.keep) "Unmark" else "Mark", { m.mark(v, null, !v.keep) }, icon = Icons.Star, kind = BtnKind.Quiet) }
            Box(Modifier.fillMaxWidth().heightIn(max = 260.dp).background(c.field, Corner.control).verticalScroll(rememberScrollState()).horizontalScroll(rememberScrollState()).padding(Gap.s)) { Txt(remember(v.n) { m.textOf(v) }, style = Bench.type.code) }
        }
    }
}

private fun ago(ms: Long): String {
    val s = (kotlin.time.Clock.System.now().toEpochMilliseconds() - ms) / 1000
    fun n(x: Long, one: String) = if (x == 1L) "1 $one ago" else "$x ${one}s ago"
    return when { s < 60 -> "Just now"; s < 3600 -> n(s / 60, "minute"); s < 86400 -> n(s / 3600, "hour"); else -> n(s / 86400, "day") }
}

@Composable
private fun About(m: Maker, modifier: Modifier) = Column(modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(Gap.l)) {
    for ((key, name, hint) in listOf(Triple("name", "Name", "What it is called"), Triple("author", "Made by", "Your name, or a made-up one"), Triple("version", "Version", "1.0.0"), Triple("description", "What it does", "One sentence"))) {
        Txt(name, Modifier.padding(top = Gap.s, bottom = 4.dp), Bench.type.strong)
        TextField(m.head.text(key), name, { m.setHead(key, it); true }, Modifier.fillMaxWidth(), hint = hint)
    }
    Txt("Picture", Modifier.padding(top = Gap.l, bottom = 4.dp), Bench.type.strong)
    FlowRow { for ((n, i) in PLUGIN_ICONS) IconBtn(i, n, { m.setHead("icon", n) }, on = m.head.text("icon") == n, size = 44.dp) }
    Txt("Others see this when you give the plugin away.", Modifier.padding(top = Gap.m), Bench.type.note, Bench.colors.ink3)
}
