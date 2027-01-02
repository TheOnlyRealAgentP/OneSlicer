package desk

import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.awt.ComposeWindow
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import org.json.JSONObject
import org.orcaport.mobile.AppState
import java.awt.Robot
import java.awt.event.InputEvent
import java.io.File
import javax.swing.SwingUtilities

/**
 * The tests' hands and eyes (-Dapp.test): commands from standard input, one per line, an answer line for each. Clicks and
 * keys are real ones, made with java.awt.Robot on the private display; texts are found through the screens' semantics.
 */
object Remote {
    private val robot by lazy { Robot().apply { autoDelay = 15 } }
    private fun window() = java.awt.Window.getWindows().filterIsInstance<ComposeWindow>().first { it.isShowing }
    private fun <T> ui(f: () -> T): T { var r: Result<T>? = null; SwingUtilities.invokeAndWait { r = runCatching(f) }; return r!!.getOrThrow() }

    @OptIn(ExperimentalComposeUiApi::class, androidx.compose.runtime.tooling.ComposeToolingApi::class)
    private fun whole(name: String): String? = ui {
        val w = window(); var why: String? = "it is not there"
        fun walk(n: SemanticsNode) {
            if (n.config.getOrNull(SemanticsProperties.Text)?.any { it.text == name } == true && n.boundsInWindow.width > 0) {
                val l = ArrayList<androidx.compose.ui.text.TextLayoutResult>(); n.config.getOrNull(SemanticsActions.GetTextLayoutResult)?.action?.invoke(l); val b = n.positionInWindow.let { p -> Rect(p, androidx.compose.ui.geometry.Size(n.size.width.toFloat(), n.size.height.toFloat())) }
                why = when { l.any { it.lineCount > 1 } -> "broken into ${l.first().lineCount} lines"; l.any { it.multiParagraph.maxIntrinsicWidth > it.size.width + 1 } -> "cut off"; n.boundsInWindow.width < b.width - 1 -> "partly covered"; b.left < 0 || b.right > w.contentPane.width -> "outside: $b"; else -> null }
            }
            n.children.forEach(::walk)
        }
        w.semanticsOwners.forEach { walk(it.rootSemanticsNode) }; why
    }

    @OptIn(ExperimentalComposeUiApi::class, androidx.compose.runtime.tooling.ComposeToolingApi::class)
    private fun flaws(): List<String> = ui {
        val w = window(); val out = LinkedHashSet<String>(); val scale = w.graphicsConfiguration.defaultTransform.scaleX.toFloat(); val wide = w.contentPane.width * scale; val high = w.contentPane.height * scale
        fun name(n: SemanticsNode): String = (n.config.getOrNull(SemanticsProperties.Text)?.joinToString(" ") { it.text } ?: n.config.getOrNull(SemanticsProperties.ContentDescription)?.joinToString(" ") ?: n.children.joinToString(" ") { name(it) }).take(50).replace("\n", " ")
        fun walk(n: SemanticsNode, scrolls: Boolean) {
            val s = scrolls || n.config.getOrNull(SemanticsProperties.VerticalScrollAxisRange) != null || n.config.getOrNull(SemanticsProperties.HorizontalScrollAxisRange) != null
            val b = n.boundsInWindow; val p = n.positionInWindow; val full = Rect(p, androidx.compose.ui.geometry.Size(n.size.width.toFloat(), n.size.height.toFloat()))
            if (b.width > 0 && b.height > 0) {
                val l = ArrayList<androidx.compose.ui.text.TextLayoutResult>(); n.config.getOrNull(SemanticsActions.GetTextLayoutResult)?.action?.invoke(l)
                for (r in l) {
                    if (r.lineCount == 1 && r.multiParagraph.maxIntrinsicWidth > r.size.width + 1 || r.multiParagraph.didExceedMaxLines || r.multiParagraph.height > r.size.height + 3 || (0 until r.lineCount).any { r.isLineEllipsized(it) }) out += "cut off: ${name(n)}"
                    // a word broken in the middle: the column is too narrow for it
                    else if ((0 until r.lineCount - 1).any { val e = r.getLineEnd(it); val t = r.layoutInput.text.text; e in 1 until t.length && t[e - 1].isLetterOrDigit() && t[e].isLetterOrDigit() }) out += "broken: ${name(n)}"
                }
                if (!s && (full.left < -1 || full.right > wide + 1 || full.top < -1 || full.bottom > high + 1)) out += "outside: ${name(n)}"
                else if (l.isNotEmpty() && b.width < full.width - 2 && !s) out += "covered: ${name(n)}"
                val press = n.config.getOrNull(SemanticsActions.OnClick) != null && n.config.getOrNull(SemanticsProperties.Disabled) == null
                if (press && !s && minOf(n.size.width, n.size.height) < 30 * scale) out += "small, ${(n.size.width / scale).toInt()} x ${(n.size.height / scale).toInt()}: ${name(n)}"
                if (press && name(n).isBlank()) out += "no name: a button at ${(b.left / scale).toInt()}, ${(b.top / scale).toInt()}"
            }
            n.children.forEach { walk(it, s) }
        }
        w.semanticsOwners.forEach { walk(it.rootSemanticsNode, false) }; out.toList()
    }

    @OptIn(ExperimentalComposeUiApi::class, androidx.compose.runtime.tooling.ComposeToolingApi::class)
    private fun nodes(): List<Pair<String, Rect>> = ui {
        val out = mutableListOf<Pair<String, Rect>>()
        fun walk(n: SemanticsNode) {
            val t = (n.config.getOrNull(SemanticsProperties.Text)?.joinToString(" ") { it.text }).orEmpty().ifEmpty { n.config.getOrNull(SemanticsProperties.EditableText)?.text.orEmpty() }
                .ifEmpty { n.config.getOrNull(SemanticsProperties.ContentDescription)?.joinToString(" ").orEmpty() }
            // the narrow spaces between a number and its unit are spaces here
            if (t.isNotBlank() && n.boundsInWindow.width > 0) out += t.replace(Regex("[\\u00A0\\u2009\\u202F]"), " ") to n.boundsInWindow
            n.children.forEach(::walk)
        }
        window().semanticsOwners.forEach { walk(it.unmergedRootSemanticsNode) }
        out
    }
    private fun find(what: String, nth: Int = 0): Rect? { val l = nodes(); return (l.filter { it.first == what }.ifEmpty { l.filter { what in it.first } }).getOrNull(nth)?.second }
    /** all of it is to be seen, and not only its edge at the end of a list */
    @OptIn(ExperimentalComposeUiApi::class, androidx.compose.runtime.tooling.ComposeToolingApi::class)
    private fun inSight(what: String, share: Float = 1f): Boolean = ui {
        val end = window().contentPane.height * window().graphicsConfiguration.defaultTransform.scaleY * share
        fun walk(n: SemanticsNode): Boolean {
            val said = listOfNotNull(n.config.getOrNull(SemanticsProperties.Text)?.joinToString(" ") { it.text }, n.config.getOrNull(SemanticsProperties.ContentDescription)?.joinToString(" "))
            val r = n.boundsInWindow
            if (said.any { what in it } && r.width > 0 && r.height > 0 && r.height >= n.size.height - 1 && r.top > 40 && r.bottom < end - 6) return true
            return n.children.any(::walk)
        }
        window().semanticsOwners.any { walk(it.rootSemanticsNode) }
    }
    /** something that can be pressed, by what is written on it or what it is called */
    @OptIn(ExperimentalComposeUiApi::class, androidx.compose.runtime.tooling.ComposeToolingApi::class)
    private fun pressable(name: String): Rect? = ui {
        // the smallest of that name: what lies behind a sheet and closes it can be called like the button on the sheet
        val all = ArrayList<Rect>()
        fun walk(n: SemanticsNode) {
            val said = listOf(n.config.getOrNull(SemanticsProperties.Text)?.joinToString(" ") { it.text }, n.config.getOrNull(SemanticsProperties.ContentDescription)?.joinToString(" "))
            if (n.config.getOrNull(SemanticsActions.OnClick) != null && n.boundsInWindow.width > 0 && name in said) all += n.boundsInWindow
            n.children.forEach(::walk)
        }
        window().semanticsOwners.forEach { walk(it.rootSemanticsNode) }
        all.minByOrNull { it.width * it.height }
    }
    /** a field one can type in, by its name ("Width" is also "Width, mm") */
    @OptIn(ExperimentalComposeUiApi::class, androidx.compose.runtime.tooling.ComposeToolingApi::class)
    /** all of the text in that field is selected */
    private fun allChosen(name: String): Boolean = ui {
        fun walk(n: SemanticsNode): Boolean? {
            val d = n.config.getOrNull(SemanticsProperties.ContentDescription)?.joinToString(" ").orEmpty(); val t = n.config.getOrNull(SemanticsProperties.EditableText); val r = n.config.getOrNull(SemanticsProperties.TextSelectionRange)
            if (t != null && r != null && (d == name || d.startsWith("$name, ")) && n.boundsInWindow.width > 0) return r.min == 0 && r.max == t.length
            return n.children.firstNotNullOfOrNull(::walk)
        }
        window().semanticsOwners.firstNotNullOfOrNull { walk(it.unmergedRootSemanticsNode) } ?: true
    }
    @OptIn(ExperimentalComposeUiApi::class, androidx.compose.runtime.tooling.ComposeToolingApi::class)
    private fun field(name: String): Pair<Rect, String>? = ui {
        fun walk(n: SemanticsNode): Pair<Rect, String>? {
            val d = n.config.getOrNull(SemanticsProperties.ContentDescription)?.joinToString(" ").orEmpty()
            val t = n.config.getOrNull(SemanticsProperties.EditableText)
            if (t != null && (d == name || d.startsWith("$name, ")) && n.boundsInWindow.width > 0) return n.boundsInWindow to t.text
            return n.children.firstNotNullOfOrNull(::walk)
        }
        window().semanticsOwners.firstNotNullOfOrNull { walk(it.unmergedRootSemanticsNode) }
    }
    private fun at(x: Float, y: Float) { val (p, s) = ui { window().contentPane.locationOnScreen to window().graphicsConfiguration.defaultTransform.scaleX }; robot.mouseMove(p.x + (x / s).toInt(), p.y + (y / s).toInt()); robot.waitForIdle() }

    private fun place(app: AppState, w: List<String>): androidx.compose.ui.geometry.Offset? {
        val l = app.look ?: return null; val (x, y, z) = w.take(3).map { it.toFloat() }
        val p = bench.scene.SceneSpec(l.eye ?: return null, l.free).camera.at(bench.scene.P3(x, y, z)); return p.takeIf { l.free.contains(it) }
    }
    private fun screen(): java.awt.image.BufferedImage { robot.waitForIdle(); val r = ui { val p = window().contentPane; java.awt.Rectangle(p.locationOnScreen, p.size) }; return robot.createScreenCapture(r) }
    private var view: java.awt.image.BufferedImage? = null
    private val views = HashMap<String, java.awt.image.BufferedImage>()
    /** the 3D view without what lies over it at its sides, as soon as two pictures of it in a row are the same */
    private fun still(app: AppState): java.awt.image.BufferedImage? {
        val end = System.currentTimeMillis() + 20_000; var last: java.awt.image.BufferedImage? = null
        while (System.currentTimeMillis() < end) {
            val f = app.look?.free ?: return null
            val now = screen().getSubimage(f.left.toInt() + 2, f.top.toInt() + 2, f.width.toInt() - 4, f.height.toInt() - 4)
            if (last != null && last.width == now.width && last.height == now.height && unlike(last, now) == 0.0) return now
            last = now; Thread.sleep(400)
        }
        return null
    }
    /** how many of 100 points are another color */
    private fun unlike(a: java.awt.image.BufferedImage, b: java.awt.image.BufferedImage): Double {
        if (a.width != b.width || a.height != b.height) return 100.0
        var n = 0; for (y in 0 until a.height) for (x in 0 until a.width) { val p = a.getRGB(x, y); val q = b.getRGB(x, y); if (p != q && intArrayOf(16, 8, 0).any { kotlin.math.abs((p shr it and 255) - (q shr it and 255)) > 8 }) n++ }
        return 100.0 * n / (a.width * a.height)
    }
    private fun button(b: String) = when (b) { "right" -> InputEvent.BUTTON3_DOWN_MASK; "middle" -> InputEvent.BUTTON2_DOWN_MASK; else -> InputEvent.BUTTON1_DOWN_MASK }

    private val known = HashSet<String>()
    private val heard = ArrayList<String>()   // what the engine answered
    private var remembered = ""

    /** What lies behind a page: settings, parts and what is chosen, tool, tab, the camera, and every word there is, so an open menu too. */
    private fun behind(app: AppState) = listOf(
        "settings" to app.presets.toString(), "project" to app.project.toString(), "tool" to "${app.gizmo}", "tab" to app.tab.name,
        "camera" to org.orcaport.mobile.engine.Native.vpCamera().joinToString(" ") { "%.3f".format(it) }, "words" to nodes().map { it.first }.sorted().joinToString(" | "))
    private var kept = emptyList<Pair<String, String>>()

    /** a phone that can read tags: what is held against it comes from the script */
    private var listening: ((org.orcaport.mobile.printers.TagSeen) -> Unit)? = null
    private class Phone(override val on: Boolean) : org.orcaport.mobile.printers.TagReader {
        override fun start(found: (org.orcaport.mobile.printers.TagSeen) -> Unit) { listening = found }
        override fun stop() { listening = null }
        override fun settings() {}
    }

    private fun run(app: AppState, desk: Desk, line: String): String {
        val cmd = line.substringBefore(' '); val rest = line.substringAfter(' ', ""); val w = rest.split(' ')
        when (cmd) {
            "ready" -> { val end = System.currentTimeMillis() + (rest.toLongOrNull() ?: 120) * 1000; while (!app.ready && app.startupError == null && System.currentTimeMillis() < end) Thread.sleep(200); return if (app.ready) "ok" else "not ready: ${app.startupError ?: app.startup}" }
            // "nfc on", "nfc off"; then "tag 04A1B2C3 message=BASE64" or memory=BASE64 or nothing more
            "nfc" -> java.awt.EventQueue.invokeAndWait { app.tags = Phone(rest == "on") }
            "tag" -> { val bytes = { key: String -> w.find { it.startsWith("$key=") }?.substringAfter('=')?.let { java.util.Base64.getDecoder().decode(it) } }
                (listening ?: return "not there: nobody waits for a tag")(org.orcaport.mobile.printers.TagSeen(w[0], bytes("message"), bytes("memory"))) }
            "texts" -> return nodes().joinToString(" | ") { it.first.replace("\n", " ") }
            "where" -> return find(rest)?.toString() ?: "not there"
            // "what 505 115": what lies there by its name, the smallest first. For writing a script: a name stays right when the place changes
            "what" -> { val p = androidx.compose.ui.geometry.Offset(w[0].toFloat(), w[1].toFloat()); return nodes().filter { it.second.contains(p) }.sortedBy { it.second.width * it.second.height }.take(4).joinToString(" | ") { it.first }.ifEmpty { "nothing with a name" } }
            "click" -> { val n = Regex("#(\\d+)$").find(rest); val r = find(rest.removeSuffix(n?.value ?: "").trim(), n?.groupValues?.get(1)?.toInt() ?: 0) ?: return "not there: $rest"; at(r.center.x, r.center.y); robot.mousePress(button("")); robot.mouseRelease(button("")) }
            // a real button of that name, where the same words are a heading too
            "press" -> { val r = pressable(rest) ?: return "not there: $rest"; at(r.center.x, r.center.y); robot.mousePress(button("")); robot.mouseRelease(button("")) }
            "clickat" -> { at(w[0].toFloat(), w[1].toFloat()); val b = button(w.getOrElse(2) { "left" }); robot.mousePress(b); robot.mouseRelease(b) }
            // a finger that rests: press, wait, let go
            "hold" -> { at(w[0].toFloat(), w[1].toFloat()); robot.mousePress(button("")); Thread.sleep(900); robot.mouseRelease(button("")) }
            "double" -> { at(w[0].toFloat(), w[1].toFloat()); repeat(2) { robot.mousePress(button("")); robot.mouseRelease(button("")); robot.delay(60) } }
            "drag" -> { val (a, b, c, d) = w.take(4).map { it.toFloat() }; val m = button(w.getOrElse(4) { "left" }); at(a, b); robot.mousePress(m); for (i in 1..12) { at(a + (c - a) * i / 12, b + (d - b) * i / 12); robot.delay(16) }; robot.mouseRelease(m) }
            "wheel" -> { at(w[0].toFloat(), w[1].toFloat()); robot.mouseWheel(w[2].toInt()) }
            // "reach 190 700 More for this part": turns the wheel over that place until the words (or the button of that name) are in sight, however much stands
            // above them by now: first down to the end, then up
            "reach" -> { val t = rest.split(' ').drop(2).joinToString(" "); val (x, y) = w.take(2).map { it.toFloat() }
                // not only in sight but away from the lower edge, where a guide or a sheet may lie over it, as far as the list goes
                fun there(low: Boolean) = inSight(t, if (low) 1f else 0.68f)
                for (turn in listOf(3, -3)) { var was = ""; for (i in 0..60) { if (there(false)) { Thread.sleep(350); if (there(false)) return "ok" }; at(x, y); robot.mouseWheel(turn); robot.waitForIdle(); Thread.sleep(160); val now = nodes().joinToString { "${it.first}${it.second.top}" }; if (now == was) break; was = now }
                    if (there(true)) return "ok" }
                return "not there: $t" }
            "key" -> { val k = rest.split('+').map { val f = java.awt.event.KeyEvent::class.java.getField("VK_" + it.uppercase()); f.getInt(null) }; k.forEach(robot::keyPress); k.reversed().forEach(robot::keyRelease) }
            "type" -> ProcessBuilder("xdotool", "type", "--delay", "25", rest).inheritIO().start().waitFor()
            "shot" -> { javax.imageio.ImageIO.write(screen(), if (rest.endsWith(".jpg")) "jpg" else "png", File(rest)) }
            "size" -> ui { window().minimumSize = java.awt.Dimension(200, 200); window().setLocation(0, 0); window().setSize(w[0].toInt(), w[1].toInt()) }
            "files" -> FileDialogs.answers += if (rest.isEmpty()) emptyList() else rest.split('|').map(::File)
            // a slow computer: every event of that kind takes so long to arrive. "slow 400 cad", "slow 0" ends it
            "slow" -> { val ms = w[0].toLong(); val kind = w.getOrElse(1) { "" }; org.orcaport.mobile.engine.Host.tap = if (ms == 0L) null else { k, _ -> if (k == kind) Thread.sleep(ms) } }
            // the model is really in the picture: "seen 5 300 200 400 300" waits until at least 5 % of that part of the window are as bright as a model
            "seen" -> { val n = w.map { it.toInt() }; val end = System.currentTimeMillis() + 30_000; var part = 0
                do { Thread.sleep(300); val i = screen().getSubimage(n[1], n[2], n[3], n[4]); var c = 0; for (y in 0 until i.height) for (x in 0 until i.width) { val v = i.getRGB(x, y); if ((v shr 16 and 255) + (v shr 8 and 255) + (v and 255) > 3 * 85) c++ }; part = c * 100 / (i.width * i.height) } while (part < n[0] && System.currentTimeMillis() < end)
                return if (part >= n[0]) "ok" else "not seen: only $part %" }
            // the 3D picture as it is now, when nothing moves in it any more; "changes": a while after something was pressed it is another one (and that is
            // the one to compare with from then on), without a touch on it; "picture NAME" keeps it, "same NAME": it is that one again
            "picture" -> { view = still(app) ?: return "not there: a picture that stands still"; views[rest] = view!! }
            "changes", "same" -> { val was = (if (cmd == "same") views[rest] else view) ?: return "not there: a picture to compare with"; val end = System.currentTimeMillis() + 8_000; var far: Double
                do { view = still(app) ?: return "not there: a picture that stands still"; far = unlike(was, view!!) } while ((far < 0.1) == (cmd == "changes") && System.currentTimeMillis() < end)
                return if ((far < 0.1) != (cmd == "changes")) "ok" else if (cmd == "changes") "not seen: the picture is as before" else "not seen: %.2f %% of the picture are different".format(far) }
            // "fill Width = 60": clicks into the field, types over what is there, Enter
            "fill" -> { val name = rest.substringBefore(" = "); val new = rest.substringAfter(" = "); val r = field(name)?.first ?: return "not there: $name"; at(r.center.x, r.center.y); robot.mousePress(button("")); robot.mouseRelease(button("")); robot.waitForIdle(); Thread.sleep(150)
                run(app, desk, "key CONTROL+A"); val end = System.currentTimeMillis() + 5000; while (!allChosen(name) && System.currentTimeMillis() < end) Thread.sleep(50)   // a busy computer shows it later; no person types that fast
                run(app, desk, "type $new"); robot.waitForIdle()
                field(name)?.second.let { if (it != new) return "never came: \"$new\" into $name, there is \"$it\"" }; run(app, desk, "key ENTER"); Thread.sleep(300) }
            // a click at a place of the design, in millimeters: "touch 0 0 10"; "pull 0 0 10 0 0 25" drags from one to the other
            "touch" -> { val p = place(app, w) ?: return "not there: outside the view"; at(p.x, p.y); robot.mousePress(button("")); robot.mouseRelease(button("")) }
            "pull" -> { val p = place(app, w) ?: return "not there: outside the view"; val q = place(app, w.drop(3)) ?: return "not there: outside the view"; return run(app, desk, "drag ${p.x} ${p.y} ${q.x} ${q.y}") }
            // the tool of that name on the left; the same word may be somewhere else too
            // (or behind "More" at the end of the row)
            "tool" -> { val seen = nodes().firstOrNull { it.first == rest && it.second.left < 75 }?.second
                val r = seen ?: run {
                    val more = nodes().firstOrNull { it.first == "More" && it.second.left < 75 }?.second ?: return "not there: $rest"
                    at(more.center.x, more.center.y); robot.mousePress(button("")); robot.mouseRelease(button("")); Thread.sleep(700)
                    nodes().lastOrNull { it.first == rest }?.second ?: return "not there: $rest"
                }
                at(r.center.x, r.center.y); robot.mousePress(button("")); robot.mouseRelease(button("")) }
            "maybe" -> { find(rest)?.let { at(it.center.x, it.center.y); robot.mousePress(button("")); robot.mouseRelease(button("")) } }   // a click where it is there
            "idle" -> { val end = System.currentTimeMillis() + (rest.toLongOrNull() ?: 60) * 1000; Thread.sleep(300); while (app.progress != null && System.currentTimeMillis() < end) Thread.sleep(100); Thread.sleep(300); return app.progress?.let { "busy: $it" } ?: "ok" }
            // that word stands there whole, in one line and inside the window (a button that is too narrow breaks it or cuts it off)
            "whole" -> { val end = System.currentTimeMillis() + 10_000; var why = whole(rest); while (why != null && System.currentTimeMillis() < end) { Thread.sleep(200); why = whole(rest) }; return why?.let { "not seen: $rest, $it" } ?: "ok" }
            // what a person would stumble over on this page: words that are cut off, things outside the window, small targets
            "flaws" -> { val new = flaws().filter { known.add(it) }; return new.ifEmpty { listOf("none") }.joinToString(" | ") }   // each of them once
            // opens what is far down in the menus: "set about true", "set calibration temp", "do openPrinterHost", "page Spools"
            "set" -> { val m = app.javaClass.declaredMethods.firstOrNull { it.name.startsWith("set" + w[0].replaceFirstChar(Char::uppercase)) && it.parameterCount == 1 } ?: return "unknown: ${w[0]}"; m.isAccessible = true
                val t = rest.substringAfter(' ', ""); val v: Any? = when (m.parameterTypes[0]) { Boolean::class.java -> t == "true"; Int::class.java, Integer::class.java -> if (t == "null") null else t.toInt(); JSONObject::class.java -> if (t == "null") null else JSONObject(t); org.orcaport.mobile.MainTab::class.java -> org.orcaport.mobile.MainTab.valueOf(t); else -> t.takeIf { it != "null" } }; ui { m.invoke(app, v) } }
            "do" -> { val m = app.javaClass.declaredMethods.firstOrNull { it.name == rest && it.parameterCount == 0 } ?: return "unknown: $rest"; m.isAccessible = true; ui { m.invoke(app) } }
            // "Back to 0.5 mm", whatever the number is
            "backto" -> { val r = nodes().firstOrNull { it.first.startsWith("Back to ") }?.second ?: return "not there: Back to"; at(r.center.x, r.center.y); robot.mousePress(button("")); robot.mouseRelease(button("")) }
            // the engine's last answer: this setting is as in the preset ("v" and "p" are the same)
            "own" -> { val v = Regex("\"p\":(\\[[^\\]]*\\]),\"v\":(\\[[^\\]]*\\])").find(heard.lastOrNull().orEmpty()); return if (v != null && v.groupValues[1] == v.groupValues[2]) "ok" else "not seen: the preset's value in ${heard.lastOrNull()?.take(200)}" }
            // a guided example by its name in the engine, and out of it again
            "example" -> ui { app.examples.open(rest, true) }
            "leave" -> ui { app.examples.leave() }
            // it looks for updates at every start: "looks true"
            "looks" -> { val end = System.currentTimeMillis() + 5_000; while (app.updates.on != (rest == "true") && System.currentTimeMillis() < end) Thread.sleep(50); return if (app.updates.on == (rest == "true")) "ok" else "not seen: looks $rest" }
            // a question that is still on its way when the person asks too: "update_slow FILE" answers after 3 seconds, and by hand it is asked in between
            "update_slow" -> { val end = System.currentTimeMillis() + 60_000; while (app.updates.busy && System.currentTimeMillis() < end) Thread.sleep(50)
                ui { app.appContext!!.getSharedPreferences("updates", 0).edit().remove("asked").apply(); app.updates.read = { _, _ -> Thread.sleep(3000); File(w[0]).readText() }; app.updates.check(false) }; Thread.sleep(300); ui { app.updates.check(true) } }
            // the last page that was handed to the browser is this one
            "sent" -> { val u = desk.shown.lastOrNull { it.first == "url" }?.second; return if (u == rest) "ok" else "not seen: $rest, but $u" }
            // "update FILE" at a start, "update FILE later" at one more than an hour later, "update FILE hand" from the menu: GitHub's answer is that file ("-": no network)
            "update" -> { val end = System.currentTimeMillis() + 60_000; while (app.updates.busy && System.currentTimeMillis() < end) Thread.sleep(50)   // the program's own look at the start
                ui { if (w.getOrNull(1) == "later") app.appContext!!.getSharedPreferences("updates", 0).edit().remove("asked").apply()
                app.updates.read = { _, _ -> if (w[0] == "-") throw java.io.IOException("no network") else File(w[0]).readText() }; app.updates.check(w.getOrNull(1) == "hand") } }
            // a useful object by its name in the engine, onto a free plate
            "object" -> ui { app.examples.print(rest) }
            "page" -> { val p = bench.model.Page.entries.firstOrNull { it.name == rest } ?: return "unknown: $rest"; ui { app.look?.page(p) } }
            "gone" -> { val end = System.currentTimeMillis() + 10_000; while (find(rest) != null && System.currentTimeMillis() < end) Thread.sleep(200); return if (find(rest) == null) "ok" else "not seen: that it is gone: $rest" }
            "until" -> { // 90 seconds without any change on the screen, and never longer than five minutes: a busy computer takes its time as long as something goes on
                val last = System.currentTimeMillis() + 300_000; var end = System.currentTimeMillis() + 90_000; var was = ""
                while (find(rest) == null) { if (System.currentTimeMillis() > minOf(end, last)) return "never came: $rest"; Thread.sleep(200)
                    val now = nodes().joinToString("|") { it.first }; if (now != was) { was = now; end = System.currentTimeMillis() + 90_000 } }
                return "ok" }   // (one look decides: a list that closes between two looks was a failure)
            "engine" -> { val c = w[0]; // on the engine's own thread, as the program does it
                val r = kotlinx.coroutines.runBlocking { runCatching { app.engine.call(c, JSONObject(rest.substringAfter(' ', "{}"))) } }; heard += JSONObject().put(if (r.isSuccess) "ok" else "error", r.getOrElse { it.message } ?: JSONObject.NULL).toString().take(9000); return heard.last() }
            // the engine's last answer is another one than the answer before / the same
            "other" -> return if (heard.size > 1 && heard.last() != heard[heard.size - 2]) "ok" else "not seen: another answer"
            "answered" -> return if (rest in heard.lastOrNull().orEmpty()) "ok" else "not seen: $rest in the engine's answer"
            "same" -> return if (heard.size > 1 && heard.last() == heard[heard.size - 2]) "ok" else "not seen: the same answer"
            // "remember" keeps the engine's last answer, "asbefore" compares the last one with it; "noquestion": the engine waits for no answer
            "remember" -> remembered = heard.last()
            "asbefore" -> { val (was, now) = remembered to heard.last(); val i = was.zip(now).indexOfFirst { (a, b) -> a != b }
                return if (was == now) "ok" else "not seen: the answer from before; from there on it was ${was.drop(maxOf(0, i - 60)).take(160)}, now ${now.drop(maxOf(0, i - 60)).take(160)}" }
            "noquestion" -> return app.engine.host.asks.value.size.let { if (it == 0) "ok" else "not seen: that no question is open, there are $it" }
            // "before" remembers what lies behind a page, "untouched" tells what is different now
            "before" -> kept = behind(app)
            "untouched" -> { val now = behind(app); val i = now.indices.firstOrNull { now[it] != kept.getOrNull(it) } ?: return "ok"
                val (was, new) = kept[i].second.split(" | ") to now[i].second.split(" | "); return "not seen: that nothing changed, ${now[i].first}: ${((new - was.toSet()) + (was - new.toSet()).map { "no more $it" }).joinToString(", ").take(300)}" }
            "state" -> return JSONObject().put("tab", app.tab.name).put("toast", app.toast).put("progress", app.progress).put("gizmo", app.gizmo).put("objects", app.project.optJSONArray("objects")?.length()).put("newLook", app.newLook)
                .put("selection", app.project.optJSONArray("selection")).put("frames", Picture.frames).put("times", Picture.times.toString()).put("renderer", Picture.renderer).put("error", Picture.error.value ?: app.startupError).put("shown", desk.shown.toString()).toString()
            // the last page handed to the browser, as the browser gets it; "say TEXT" as its script would, "hear" what the program runs in it
            "fetch" -> { val u = desk.shown.last { it.first == "url" }.second; val s = java.net.URI(u).toURL().readText(); return "${s.length} letters, bridge ${"OrcaHost" in s}, start script ${"window.wx=" in s}: ${s.take(60).replace("\n", " ")}" }
            "say" -> { val u = desk.shown.last { it.first == "url" }.second.substringBefore("/files/") + "/message"; val c = java.net.URI(u).toURL().openConnection() as java.net.HttpURLConnection; c.requestMethod = "POST"; c.doOutput = true; c.outputStream.use { it.write(rest.toByteArray()) }; return "${c.responseCode}" }
            "hear" -> { val u = desk.shown.last { it.first == "url" }.second.substringBefore("/files/") + "/scripts"; return java.net.URI(u).toURL().readText().take(500) }
            "open" -> { app.webDialogs.add(rest) }
            "second" -> { val p = ProcessBuilder(listOf(System.getProperty("app.start")) + w).redirectErrorStream(true).start(); val said = p.inputStream.bufferedReader().readText(); return "ended ${p.waitFor()} ${said.lines().filter { "Picked up" !in it }.joinToString(" ").take(200)}" }
            "close" -> { ui { val x = window(); java.awt.Toolkit.getDefaultToolkit().systemEventQueue.postEvent(java.awt.event.WindowEvent(x, java.awt.event.WindowEvent.WINDOW_CLOSING)) } }
            "thread" -> return Thread.getAllStackTraces().entries.firstOrNull { it.key.name == rest }?.let { (t, s) -> "${t.state} " + s.take(9).joinToString(" < ") { "${it.fileName}:${it.lineNumber}" } } ?: "none"
            "sleep" -> Thread.sleep(rest.toLong())
            else -> return "unknown: $cmd"
        }
        return "ok"
    }

    @JvmStatic fun start(app: AppState, desk: Desk) {
        Kit.aside("remote") { for (l in System.`in`.bufferedReader().lineSequence()) if (l.isNotBlank()) println("> " + l.take(60) + ": " + runCatching { run(app, desk, l) }.getOrElse { it.toString() }) }
    }
}
