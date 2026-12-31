package bench.demo

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import bench.model.*
import bench.theme.Look
import bench.theme.Palette
import bench.theme.SCHEMES
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** Answers the screens like the real engine would, without slicing anything. For pictures, tests, and to try the screens. */
class PretendEngine(start: UiState, private val scope: CoroutineScope? = null, private val palette: () -> Palette = { SCHEMES[0].dark }) : Actions {
    var s by mutableStateOf(start)
        private set
    private var job: Job? = null
    private var before = listOf<UiState>()

    /** a change of the project: it can be taken back, and what was sliced no longer holds */
    private fun change(f: (UiState) -> UiState) { before = (before + s).takeLast(50); s = f(s).copy(canUndo = true, canRedo = false, saved = false, sliced = null) }

    override fun look(look: Look) { s = s.copy(look = look) }
    override fun mode(mode: Mode) { s = s.copy(mode = mode) }
    override fun go(step: Step) { s = s.copy(step = step, page = Page.Path, tool = null) }
    override fun page(page: Page, about: String?) { s = s.copy(page = page, ask = null, site = if (page == Page.Site) about else s.site, search = if (page == Page.Command) about.orEmpty() else s.search, design = if (page == Page.Design) s.design ?: Data.design.copy(sketch = false, shape = "plate", selected = "e2", marker = 7, tool = null) else s.design) }
    override fun back() { s = s.copy(page = Page.Path, search = "") }
    override fun main() {
        when {
            s.step == Step.Print && s.running != null -> pause()
            s.step == Step.Print && s.sliced != null -> s = s.copy(running = Data.running.copy(percent = 0, layer = 1, minutesLeft = 112, minutesGone = 0))
            s.step == Step.Preview && s.sliced != null -> go(Step.Print)
            s.items.isEmpty() -> open()
            s.sliced != null -> go(Step.Preview)
            else -> slice()
        }
    }
    private fun slice() {
        s = s.copy(step = Step.Preview, slicing = 0, slicingText = "Cutting into layers")
        job?.cancel()
        job = scope?.launch { for (i in 1..50) { delay(60); s = s.copy(slicing = i * 2, slicingText = when { i < 9 -> "Cutting into layers"; i < 16 -> "Walls"; i < 30 -> "Infill and surfaces"; i < 42 -> "Supports"; else -> "Print file" }) }; finish() }
        if (scope == null) finish()
    }
    private fun finish() { val r = Data.sliced(palette()); s = s.copy(slicing = null, sliced = r, layer = r.layers) }
    override fun stop() { job?.cancel(); s = s.copy(slicing = null, running = null) }
    override fun pause() { s = s.copy(running = s.running?.let { it.copy(paused = !it.paused) }) }
    override fun open() { change { it.copy(items = listOf(Data.bracket), project = "Bearing bracket", step = Step.Model, page = Page.Path) } }
    override fun save(how: String) { if (how == "new") change { it.copy(items = emptyList(), project = "Untitled", step = Step.Model, page = Page.Path) } else s = s.copy(saved = true) }
    override fun undo() { before.lastOrNull()?.let { val now = s; s = it.copy(look = now.look, mode = now.mode, step = now.step, page = now.page, canRedo = true, canUndo = before.size > 1); before = before.dropLast(1) } }
    override fun tool(id: String?) { s = s.copy(tool = id) }
    override fun select(item: String?, piece: String?) { s = s.copy(items = s.items.map { i -> i.copy(selected = i.id == item, parts = i.parts.map { it.copy(selected = i.id == item && it.id == piece) }) }) }
    override fun item(id: String, what: String) {
        when {
            what == "trash" -> change { it.copy(items = it.items.filter { i -> i.id != id }) }
            what == "hide" -> s = s.copy(items = s.items.map { if (it.id == id) it.copy(shown = !it.shown) else it })
            what == "copy" -> change { it.copy(items = it.items.map { i -> if (i.id == id) i.copy(copies = i.copies + 1) else i }) }
            what == "fewer" -> change { it.copy(items = it.items.map { i -> if (i.id == id) i.copy(copies = (i.copies - 1).coerceAtLeast(1)) else i }) }
            what == "edit" -> page(Page.Design)
            what.startsWith("turn ") -> change { it.copy(items = it.items.map { i -> if (i.id == id) i.copy(turn = (i.turn + what.substringAfter(' ').toFloat() + 540f) % 360f - 180f) else i }) }
        }
    }
    override fun choosePrinter(id: String) { val p = (s.printers + Data.catalog).first { it.id == id }; change { it.copy(printer = p) } }
    override fun chooseMaterial(id: String, slot: Int) { change { it.copy(material = it.materials.first { m -> m.id == id }) } }

    // ---- settings: one store for all three modes, so that switching cannot lose anything
    private fun store(f: Map<String, Float>) = change { st ->
        val g = st.groups.map { g -> g.copy(settings = g.settings.map { x -> f[x.key]?.let { v -> x.copy(value = v) } ?: x }) }
        val texts = g.flatMap { it.settings }.associateBy { it.key }
        val raw = st.raw.map { r ->
            val x = texts[r.key]?.takeIf { it.key in f } ?: return@map r
            val v = when (x.kind) { Setting.Kind.Number -> number(x.value, x.decimals).trimEnd('0').trimEnd('.').ifEmpty { "0" }.let { if (x.decimals == 0) number(x.value, 0) else it }; Setting.Kind.Switch -> if (x.value > 0) "1" else "0"; Setting.Kind.Choice -> x.text() }
            val old = r.old ?: r.value
            r.copy(value = v, old = if (x.changed) old else null)
        }
        st.copy(groups = g, raw = raw, changes = g.flatMap { it.settings }.filter { it.changed }.map { Change(it.name, it.text(it.preset), it.text(), it.unit, it.key) })
    }
    override fun set(key: String, value: Float) = store(mapOf(key to value))
    override fun reset(key: String?) = store(s.groups.flatMap { it.settings }.filter { key == null || it.key == key }.associate { it.key to it.preset })
    override fun quality(id: String) { s = s.copy(quality = id); store(mapOf("layer_height" to Data.qualities.first { it.id == id }.layer)) ; s = s.copy(groups = s.groups.map { g -> g.copy(settings = g.settings.map { if (it.key == "layer_height") it.copy(preset = it.value) else it }) }); store(emptyMap()) }
    override fun strength(id: String) { val x = Data.profile.strengths.first { it.id == id }; store(mapOf("wall_loops" to x.walls.toFloat(), "sparse_infill_density" to x.infill.toFloat())); s = s.copy(profile = s.profile.copy(strengths = s.profile.strengths.map { it.copy(on = it.id == id) }, title = x.name, name = x.name)) }
    override fun extra(id: String, on: Boolean) { s = s.copy(profile = s.profile.copy(extras = s.profile.extras.map { if (it.id == id) it.copy(on = on) else it })) }
    override fun profileOpen(open: Boolean) { s = s.copy(profile = s.profile.copy(open = open)) }
    override fun supports(auto: Boolean) { store(mapOf("enable_support" to if (auto) 1f else 0f)); s = s.copy(supportsAuto = auto, notices = if (auto) emptyList() else listOf(Data.overhang), items = s.items.map { if (it.shape == "bracket") it.copy(supports = auto) else it }) }
    override fun setRaw(id: String, value: String): Boolean {
        val r = s.raw.firstOrNull { it.id == id } ?: return false; val key = r.key
        if (r.kind == RawKind.Number && value.toFloatOrNull() == null) return false
        val x = s.groups.flatMap { it.settings }.firstOrNull { it.key == key }
        if (x != null && r.kind == RawKind.Number) { store(mapOf(key to value.toFloat())); return true }
        change { it.copy(raw = it.raw.map { q -> if (q.key == key) q.copy(value = value, old = (q.old ?: q.value).takeIf { o -> o != value }) else q }) }
        return true
    }
    override fun resetRaw(id: String) { s.raw.firstOrNull { it.id == id }?.let { r -> r.old?.let { setRaw(id, it) } } }
    override fun showRaw(id: String) { val r = s.raw.first { it.id == id }; s = s.copy(mode = Mode.Pro, page = Page.Path, step = Step.Settings, rawTab = r.tab, rawPage = r.page, search = "", lit = id) }
    override fun slice(all: Boolean) = main()
    override fun print() = go(Step.Print)
    override fun ask(ask: Ask?) { s = s.copy(ask = ask) }
    override fun answer(what: String) {
        s = when {
            what == "edit" && (s.ask as? Ask.PrintOrEdit)?.mode == Mode.Pro -> s.copy(ask = Ask.Prepare("Bearing bracket", 84212, "It is closed. 31 flat faces and 14 round holes can be found."))
            what == "edit" || what.startsWith("prepare") -> { page(Page.Design); s.copy(ask = null) }
            what.startsWith("download") -> s.copy(ask = Ask.PrintOrEdit("Bearing bracket", "107 × 56 × 66 mm, 84,212 triangles", "bracket", Data.origin, s.mode))
            else -> s.copy(ask = null, page = Page.Path, step = Step.Model, items = s.items.ifEmpty { listOf(Data.bracket) })
        }
    }
    override fun fix(id: String) { when (id) { "supports-on" -> supports(true); "shrink", "cut", "other-printer", "lay-flat" -> s = s.copy(notices = emptyList(), items = s.items.map { it.copy(blocked = false) }) } }
    override fun group(id: String) { s = s.copy(group = id, open = s.groups.first { it.id == id }.settings.first().key) }
    override fun openSetting(key: String?) { s = s.copy(open = key) }
    override fun rawTab(tab: Tab) { s = s.copy(rawTab = tab, rawPage = "") }
    override fun rawPage(page: String) { s = s.copy(rawPage = page) }
    override fun search(text: String) { s = s.copy(search = text) }
    override fun onlyChanged(on: Boolean) { s = s.copy(onlyChanged = on) }
    override fun layer(to: Int) { s = s.copy(layer = to) }
    override fun fromLayer(from: Int) { s = s.copy(fromLayer = from) }
    override fun colorBy(by: ColorBy) { s = s.copy(colorBy = by) }
    override fun showKind(id: String) { s = s.copy(sliced = s.sliced?.let { r -> r.copy(kinds = r.kinds.map { k -> if (k.id == id) bench.parts.LineKind(k.id, k.name, k.color, k.minutes, k.grams, !k.shown) else k }) }) }
    override fun move(at: Float) { if (at >= 0) s = s.copy(move = at) }
    override fun slot(material: Int, slot: Int) { s = s.copy(slots = s.slots + (material to slot)) }
    override fun option(id: String, on: Boolean) { s = s.copy(options = s.options + (id to on)) }
    override fun lesson(id: String?, step: Int) { val l = s.lessons.firstOrNull { it.id == id }; s = s.copy(lesson = l?.takeIf { step < it.steps.size }, lessonStep = step, page = if (l == null) s.page else if (l.group == "Design") Page.Design else Page.Path); if (l?.group == "Design") page(Page.Design) }
    override fun plugin(id: String?, on: Boolean?) { s = if (on != null) s.copy(plugins = s.plugins.map { if (it.id == id) it.copy(on = on) else it }) else s.copy(plugin = id) }
    override fun welcome(step: Int) { s = if (step > 2) s.copy(page = Page.Path, step = Step.Model) else s.copy(welcome = step) }
    override fun welcomeSearch(text: String) { s = s.copy(welcomeSearch = text) }
    override fun design(what: String, about: String) {
        val d = s.design ?: return
        s = s.copy(design = when (what) {
            "tool" -> if (about == "sketch") d.copy(sketch = true, shape = "plate-solid", selected = "s2", marker = 5, tool = "line") else d.copy(tool = if (d.tool == about) null else about)
            "finish" -> d.copy(sketch = false, shape = "plate", selected = "e2", marker = 7, tool = null); "size" -> d.copy(sizeOpen = about, typed = "28"); "set" -> d.copy(sizeOpen = null)
            "key" -> d.copy(typed = if (about == "⌫") d.typed.dropLast(1) else d.typed + about); "step" -> d.copy(selected = about); else -> d
        })
    }
    override fun sheet() { s = s.copy(sheetLarge = !s.sheetLarge) }
    override fun plate(index: Int) { s = s.copy(plate = index) }
}
