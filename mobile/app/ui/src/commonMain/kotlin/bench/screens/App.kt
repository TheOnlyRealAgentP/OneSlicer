package bench.screens

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import bench.model.Actions
import bench.model.Page
import bench.model.Step
import bench.model.UiState
import bench.parts.LessonCard
import bench.parts.LessonMark
import bench.parts.LessonPlaces
import bench.parts.LocalLessonPlaces
import bench.parts.onScene
import bench.platform.LocalPlatform
import bench.platform.Platform
import bench.scene.P3
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.ui.draw.clip
import bench.parts.solid
import bench.theme.Bench
import bench.theme.Corner
import bench.theme.Side
import bench.theme.line
import bench.theme.BenchTheme
import bench.theme.Frame
import bench.theme.Gap

/** The whole app: one state in, one list of actions out. */
@Composable
fun App(s: UiState, a: Actions, platform: Platform) = CompositionLocalProvider(LocalPlatform provides platform) {
    BenchTheme(s.look) {
        Box(Modifier.fillMaxSize().onPreviewKeyEvent { shortcut(it, s, a) }) {
            when (s.page) {
                Page.Path, Page.Command -> Steps(s, a)
                Page.LookOwn -> { if (!s.over) Steps(s, a); BuilderLayer(s, a) }
                Page.Welcome -> WelcomePage(s, a)
                Page.Sites -> SitesPage(s, a)
                Page.Site -> SitePage(s, a)
                Page.Learn -> LearnPage(s, a)
                Page.Look -> LookPage(s, a)
                Page.Cost -> CostPage(s, a)
                Page.Spools -> SpoolsPage(s, a)
                Page.Prints -> PrintsPage(s, a)
                Page.Compare -> ComparePage(s, a)
                Page.Plugins -> PluginsPage(s, a)
                Page.Calibration -> CalibrationPage(s, a)
                Page.Design -> s.cad?.let { CadPage(s, it, a) } ?: DesignPage(s, a)
                Page.Make -> MakerPage(s, s.make ?: bench.model.MakeState(), a)
            }
            if (s.lesson != null) LessonLayer(s, a)
            if (s.page == Page.Command) CommandLayer(s, a)
            s.ask?.let { AskLayer(it, s, a) }
        }
    }
}

@Composable
private fun Steps(s: UiState, a: Actions) = when (s.step) { Step.Model -> ModelStep(s, a); Step.Settings -> SettingsStep(s, a); Step.Preview -> PreviewStep(s, a); Step.Print -> PrintStep(s, a) }

/** The builder at the side of the program, or from below where it is narrow; what is beside it can be seen and not touched. */
@Composable
private fun BuilderLayer(s: UiState, a: Actions) = Window(open = true) { lanes, bars ->
    Box(Modifier.fillMaxSize().solid()) {
        val side = lanes.width >= 700.dp
        LookBuilder(s, a, if (side) Modifier.align(if (s.look.leftHanded) androidx.compose.ui.Alignment.CenterStart else androidx.compose.ui.Alignment.CenterEnd).width(384.dp + bars.end).fillMaxHeight().padding(top = bars.top, bottom = bars.bottom).line(Bench.colors.edge, if (s.look.leftHanded) Side.End else Side.Start)
            else Modifier.align(androidx.compose.ui.Alignment.BottomCenter).fillMaxWidth().fillMaxHeight(0.56f).clip(Corner.sheet).line(Bench.colors.edge, Side.Top).padding(bottom = bars.bottom))
    }
}

/** Keys that work everywhere: the four steps, undo, search, files. */
private fun shortcut(e: androidx.compose.ui.input.key.KeyEvent, s: UiState, a: Actions): Boolean {
    if (e.type != KeyEventType.KeyDown || !e.isCtrlPressed) return false
    when (e.key) {
        Key.K -> a.page(Page.Command); Key.Z -> a.undo(); Key.Y -> a.redo(); Key.S -> a.save(); Key.O -> a.open(); Key.N -> a.save("new"); Key.Enter -> a.main()
        Key.One -> a.go(Step.Model); Key.Two -> a.go(Step.Settings); Key.Three -> a.go(Step.Preview); Key.Four -> a.go(Step.Print)
        else -> return false
    }
    return true
}

/** The lesson over the page: the outline around what is meant, and the card beside it where there is room. */
@Composable
private fun LessonLayer(s: UiState, a: Actions) = Window(open = true) { lanes, bars ->
    val l = s.lesson ?: return@Window
    val step = l.steps.getOrNull(s.lessonStep) ?: return@Window
    val places = LocalLessonPlaces.current
    val d = LocalDensity.current
    // (what is scrolled out of its list is there with no size)
    fun place(id: String) = places.at[id]?.takeIf { it.width > 1f && it.height > 1f }
    // the open keys belong to what is meant: they stay bright and free
    val keys = place("keys")
    // once the tool is taken, the next thing is to be done in the picture: the card makes room there
    val taken = step.target == "tool:${s.cad?.pen?.tool ?: s.cad?.armed}"
    // what is scrolled out of the panel or of the row of tools comes into sight
    androidx.compose.runtime.DisposableEffect(step.target, taken) { places.wanted = step.target.takeIf { !taken }; onDispose { places.wanted = null } }
    val target = (if (taken) "hint" else step.target)?.let { t -> place(t) ?: if (t.startsWith("value:")) place("size:" + t.substringAfter(':')) else null }
    // (but not to a tool at the other end of a phone: the outline would go over everything between them)
    val at = if (keys != null && target != null && step.target?.startsWith("tool:") != true) Rect(minOf(keys.left, target.left), minOf(keys.top, target.top), maxOf(keys.right, target.right), maxOf(keys.bottom, target.bottom)) else keys ?: target
    Box(Modifier.fillMaxSize()) {
        if (at != null) LessonMark(at, what = "${s.lessonStep} ${if (taken) "hint" else step.target}")
        // beside the thing: over it when it lies low, under it when it lies high, never on it
        val w = with(d) { (lanes.width + bars.start + bars.end).toPx() }; val h = with(d) { (lanes.height + bars.top + bars.bottom).toPx() }
        // nothing is meant in particular: beside the bar over the part when it is there, else at the top, where hints are, and not on the part
        // (one button of the bar is meant: the card keeps off the whole bar)
        val r = (if (step.target?.startsWith("act:") == true && keys == null) places.at["bar"] else null) ?: at ?: places.at["bar"] ?: Rect(w * 0.42f, h * 0.1f, w * 0.58f, h * 0.12f)
        val gap = with(d) { 22.dp.toPx() }
        val card = with(d) { 360.dp.toPx() }
        val panel = with(d) { (lanes.width + bars.start - lanes.right).toPx() }
        val phone = lanes.frame == Frame.Phone
        // what is meant is in the picture: on a phone the card lies over the panel then, or it would hide the part
        val tools = if (phone && keys == null && r.center.y <= h * 0.5f) places.at.filterKeys { it.startsWith("tool:") }.values.filter { it.height > 1f }.minOfOrNull { it.top } else null
        val (p, ax, ay) = when {
            tools != null -> Triple(Offset(w / 2, tools - gap), 0.5f, 1f)
            phone -> if (r.center.y > h * 0.5f) Triple(Offset(w / 2, r.top - gap), 0.5f, 1f) else Triple(Offset(w / 2, r.bottom + gap), 0.5f, 0f)
            // (a field in the panel: beside the panel, or the card would lie on the names of the fields)
            minOf(r.left, panel) - gap > card -> Triple(Offset(minOf(r.left, panel) - gap, r.center.y), 1f, if (r.center.y > h * 0.7f) 1f else if (r.center.y < h * 0.3f) 0f else 0.5f)
            w - r.right - gap > card -> Triple(Offset(r.right + gap, r.center.y), 0f, if (r.center.y > h * 0.7f) 1f else if (r.center.y < h * 0.3f) 0f else 0.5f)
            // no room beside it, as on a phone that lies: over the panel too
            lanes.right > 0.dp && r.left < panel && r.center.y <= h / 2 -> Triple(Offset(w - gap, gap), 1f, 0f)
            r.center.y > h / 2 -> Triple(Offset(r.center.x, r.top - gap), 0.5f, 1f)
            else -> Triple(Offset(r.center.x, r.bottom + gap), 0.5f, 0f)
        }
        // with a drawing open the card keeps off its lines, the hint, the bar and the sizes in the panel: they are what the lesson is about
        val size = with(d) { Size(344.dp.toPx(), 196.dp.toPx()) }
        fun box(at: Offset, x: Float, y: Float) = Rect(Offset((at.x - size.width * x).coerceIn(0f, maxOf(0f, w - size.width)), (at.y - size.height * y).coerceIn(0f, maxOf(0f, h - size.height))), size)
        val free = listOfNotNull(places.at["drawing"], places.at["hint"], places.at["bar"], at) + places.at.filterKeys { it.startsWith("value:") }.values.map { Rect(minOf(panel, it.left), it.top, it.right, it.bottom) }
        fun covered(c: Rect) = free.sumOf { o -> (minOf(c.right, o.right) - maxOf(c.left, o.left)).coerceAtLeast(0f).toDouble() * (minOf(c.bottom, o.bottom) - maxOf(c.top, o.top)).coerceAtLeast(0f) }
        val (pp, px, py) = if (phone || places.at["drawing"] == null) Triple(p, ax, ay) else {
            val l0 = with(d) { (bars.start + lanes.left + Gap.m).toPx() }; val r0 = with(d) { (lanes.width + bars.start - lanes.right - Gap.m).toPx() }
            val low = with(d) { (bars.top + lanes.height - lanes.path - Gap.m).toPx() }; val high = with(d) { (bars.top + lanes.top + Gap.m).toPx() }
            (listOf(Triple(p, ax, ay)) + listOf(Triple(Offset(r0, low), 1f, 1f), Triple(Offset(l0, low), 0f, 1f), Triple(Offset((l0 + r0) / 2, low), 0.5f, 1f), Triple(Offset(r0, high), 1f, 0f), Triple(Offset(l0, high), 0f, 0f), Triple(Offset(w - gap, low), 1f, 1f)))
                .minBy { (o, x, y) -> covered(box(o, x, y)) }
        }
        LessonCard(l.name, s.lessonStep + 1, l.steps.size, step, if (step.waits) "Waiting for you" else null, { a.lesson(null) }, { a.lesson(l.id, s.lessonStep + 1) }, Modifier.onScene(pp, px, py).padding(horizontal = if (phone) Gap.m else 0.dp, vertical = bars.top).then(if (phone) Modifier.widthIn(max = 420.dp) else Modifier.width(344.dp)), onNext = if (step.waits) null else ({ a.lesson(l.id, s.lessonStep + 1) }))
    }
}

/** A place in the 3D view as a target for lessons: the smallest rectangle around a box in space. */
fun placeOf(s: UiState, spec: bench.scene.SceneSpec, lo: P3, hi: P3): Rect = spec.camera.around(lo, hi)
