import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.*
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.Density
import bench.PretendPlatform
import bench.platform.LocalPlatform
import bench.plugins.*
import bench.theme.BenchTheme
import bench.theme.Look
import java.io.File
import java.nio.file.Files
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.serialization.json.*
import kotlin.test.*

/** The real Rust commands (pluginkit, examples/serve.rs) and a pretend slicer behind them. */
class Served : PluginHost, AutoCloseable {
    val folder: File = Files.createTempDirectory("plugins").toFile()
    private val p = ProcessBuilder(System.getProperty("plugins.serve"), folder.path).redirectError(ProcessBuilder.Redirect.INHERIT).start()
    private val to = p.outputStream.bufferedWriter(); private val from = p.inputStream.bufferedReader()
    override val events = MutableSharedFlow<Pair<String, Fields>>(extraBufferCapacity = 99)
    /** what the slicer would say */
    val slicer = mutableMapOf<String, (Fields) -> Any?>()
    val asked = mutableListOf<String>()

    private fun put(x: Any?): JsonElement = when (x) { null -> JsonNull; is Number -> JsonPrimitive(x); is Boolean -> JsonPrimitive(x); else -> JsonPrimitive(x.toString()) }
    private fun plain(e: JsonElement): Any? = when (e) {
        is JsonObject -> e.mapValues { plain(it.value) }; is JsonArray -> e.map { plain(it) }; JsonNull -> null
        is JsonPrimitive -> if (e.isString) e.content else e.booleanOrNull ?: e.intOrNull ?: e.longOrNull ?: e.double
    }
    private var closed = false
    @Synchronized override fun now(cmd: String, vararg args: Pair<String, Any?>): Any? {
        if (closed) throw PluginError("closed")   // something of a screen that is gone already
        to.write(buildJsonObject { put("cmd", cmd); put("args", buildJsonObject { for ((k, v) in args) if (v != null) put(k, put(v)) }) }.toString()); to.newLine(); to.flush()
        val r = Json.parseToJsonElement(from.readLine() ?: error("pluginkit is gone")).jsonObject
        r["error"]?.let { throw PluginError(it.jsonPrimitive.content) }
        return plain(r.getValue("ok"))
    }
    override suspend fun ask(cmd: String, vararg args: Pair<String, Any?>): Any? { asked += cmd; return (slicer[cmd] ?: throw PluginError("the pretend slicer does not know $cmd"))(args.toMap()) }
    override fun openPage(id: String) {}
    override fun openModel() {}
    override fun restart() { asked += "restart" }
    override suspend fun pick() = null
    override fun share(path: String) { asked += "share" }
    override fun shareFile(name: String) = File(folder, name).path
    @Synchronized override fun close() { closed = true; to.close(); p.waitFor(); folder.deleteRecursively() }
}

private val part = mapOf("name" to "Wavy walls", "kind" to "slicing-pipeline", "on" to true, "used" to true)
private fun reach(vararg l: Triple<String, String, String>) = mapOf("kinds" to listOf(mapOf("id" to "script", "title" to "Starts with a button")), "lines" to l.map { mapOf("what" to it.first, "text" to it.second, "weight" to it.third) }, "hosts" to listOf("api.example.com"), "packages" to listOf("numpy"))
private val STRANGER = mapOf("key" to "Weather", "name" to "Weather for the workshop", "author" to "Alex", "version" to "2.1", "description" to "Shows how humid it is, so that you know when to dry the filament.", "on" to false, "loading" to false, "parts" to emptyList<Any>(), "file" to "/x/Weather.py",
    "allowed" to mapOf("network_http" to listOf("https://api.example.com"), "threading" to true, "full_access" to false),
    "reach" to reach(Triple("internet", "Uses the internet or the home network (api.example.com).", "care"), Triple("programs", "Starts other programs. With that it can do anything the app can do.", "danger"), Triple("windows", "Opens windows and asks questions.", "normal")))

class PluginsTest {
    private val out = System.getProperty("shots.out")?.takeIf { it.isNotBlank() }?.let(::File)

    private fun studio(h: Served): Studio {
        h.slicer["installed"] = { mapOf("python" to true, "trouble" to "", "plugins" to listOf(STRANGER, STRANGER + mapOf("key" to "Broken", "name" to "Old counter", "author" to "", "trouble" to mapOf("text" to "“pritn” is not known here. Did you mean “print”?", "line" to 12, "detail" to "NameError: name 'pritn'", "sentence" to ""))) + mine(h)) }
        return Studio(h, CoroutineScope(Dispatchers.Unconfined))
    }
    private val on = mutableSetOf<String>()
    private fun mine(h: Served) = h.now("list").items().map { it.fields() }.filter { it.text("key") in on }.map { it + mapOf("on" to true, "loading" to false, "parts" to listOf(part)) }

    @OptIn(ExperimentalTestApi::class)
    private fun screen(d: Device, s: Studio, textScale: Float = 1f, look: Look = Look(), more: @androidx.compose.runtime.Composable androidx.compose.foundation.layout.BoxScope.() -> Unit = {}, test: SkikoComposeUiTest.() -> Unit) =
        runSkikoComposeUiTest(Size(d.w.toFloat(), d.h.toFloat()), Density(d.density, textScale)) {
            setContent { CompositionLocalProvider(LocalPlatform provides PretendPlatform(d.bars, still = true, cache = File("build/scene-cache"))) { BenchTheme(look) { Box(Modifier0) { PluginStudio(s) {}; more() } } } }
            waitForIdle(); test()
        }
    private val Modifier0 = androidx.compose.ui.Modifier.fillMaxSize()

    /** every page on every device, looked over by the machine, written to -PshotsOut */
    @OptIn(ExperimentalTestApi::class)
    @Test fun pictures() {
        val bad = mutableListOf<String>()
        val scenes = linkedMapOf<String, (Served, Studio) -> Unit>(
            "empty" to { h, _ -> h.slicer["installed"] = { mapOf("python" to true, "plugins" to emptyList<Any>()) } },
            "list" to { h, s -> s.make(s.templates[1]); s.closeMaker(); s.make(s.templates[0]); s.closeMaker(); on += "Wavy_or_twisted_walls"; on += h.now("list").items().map { it.fields().text("key") }; h.now("note_add", "kind" to "ended", "plugin" to "Broken", "title" to "“Old counter” was turned off", "text" to "The app crashed while it was running. It stays off until you turn it on again."); s.refresh() },
            "detail" to { _, s -> s.open = "Weather" },
            "choose" to { _, s -> s.choosing = true },
            "values" to { _, s -> s.make(s.templates[1]) },
            "code" to { _, s -> s.make(s.templates[0]); s.maker!!.apply { tab = Tab.Code; typed(TextFieldValue(text.text.replaceFirst("ctx.step", "ctx.stepp").replaceFirst("import orca", "import orca\nimport mth"), TextRange(400))); check() } },
            "suggest" to { _, s -> s.make(s.templates[0]); s.maker!!.apply { tab = Tab.Code; val t = text.text + "\norca.host."; typed(TextFieldValue(t, TextRange(t.length))) } },
            "help" to { _, s -> s.make(s.templates[3]); s.maker!!.apply { tab = Tab.Help; help("layer") } },
            "versions" to { _, s -> s.make(s.templates[3]); s.maker!!.apply { tab = Tab.Versions; repeat(3) { insert("# $it\n"); save(if (it == 1) "with a longer text" else "") }; tab = Tab.Versions } },
            "about" to { _, s -> s.make(s.templates[5]); s.maker!!.tab = Tab.About },
            "result" to { _, s -> s.make(s.templates[0]); s.maker!!.apply { tab = Tab.Result; outcome = Outcome(true, "Sliced with it", numbers = listOf(Triple("Time", "1 h 12 min", "1 h 13 min"), Triple("Plastic", "21.40 g", "21.40 g"), Triple("Layers", "150", "150")), file = "4 lines added to the print file, 0 taken out", undo = true, places = listOf(Place(2412, "20.00 mm", emptyList(), listOf("; pause: change the color", "M600")))) } },
            "error" to { _, s -> s.make(s.templates[3]); s.maker!!.apply { tab = Tab.Result; outcome = Outcome(false, "It ended with an error", "The list is shorter than that: there is no entry with this number.", Trouble("", 41, "IndexError: list index out of range\n\nAt:\n  Count_and_report.py(41): execute", false, "")) } },
        )
        val asks = linkedMapOf<String, @androidx.compose.runtime.Composable androidx.compose.foundation.layout.BoxScope.(Studio) -> Unit>(
            "consent" to { Box(Modifier0, androidx.compose.ui.Alignment.Center) { ConsentCard(STRANGER + mapOf("new" to true, "replaces" to "1.9"), {}) } },
            "script" to { Box(Modifier0, androidx.compose.ui.Alignment.Center) { ScriptCard("/usr/bin/python3 /home/somebody/fix_print.py --speed 80;", true, {}) } },
            "running" to { s -> s.running[1] = Running(1, "Weather", "engine", 5, false, false, false); RunningPlugins(s) },
            "still" to { s -> s.running[1] = Running(1, "Weather", "slicing", 45, true, false, false); RunningPlugins(s) },
            "stuck" to { s -> s.running[1] = Running(1, "Weather", "slicing", 52, false, true, true); RunningPlugins(s) },
        )
        for (d in listOf(PHONE, TABLET, CHROMEBOOK)) for (n in scenes.keys + asks.keys) Served().use { h ->
            on.clear()
            val s = studio(h); s.refresh(); scenes[n]?.invoke(h, s)
            screen(d, s, more = { asks[n]?.invoke(this, s) }) {
                mainClock.advanceTimeBy(700); waitForIdle()
                val root = onAllNodes(isRoot())[0]
                out?.let { root.captureToImage().save(File(it, "plugins-$n-${d.id}.png")) }
                bad += check(root.fetchSemanticsNode(), d).map { "$n on ${d.id}: $it" }
            }
        }
        assertTrue(bad.isEmpty(), bad.size.toString() + " things to look at:\n" + bad.joinToString("\n"))
    }

    @OptIn(ExperimentalTestApi::class)
    private fun typing(d: Device = CHROMEBOOK, start: String, test: SkikoComposeUiTest.(Maker, SemanticsNodeInteraction) -> Unit) = Served().use { h ->
        val s = studio(h); val id = h.now("create", "text" to start, "from" to "empty").fields().text("id"); s.edit(id, id)
        s.maker!!.tab = Tab.Code
        screen(d, s) { val f = onNodeWithContentDescription("Program text"); f.performSemanticsAction(SemanticsActions.RequestFocus); waitForIdle(); test(s.maker!!, f) }
    }
    private val EMPTY = Served().use { it.now("make", "template" to "empty", "name" to "T", "author" to "").fields().text("id").let { id -> it.now("open", "id" to id).fields().text("text") } }
    private val HEAD = "# /// script\n# [tool.orcaslicer.plugin]\n# name = \"T\"\n# ///\n"

    @OptIn(ExperimentalTestApi::class)
    @Test fun writing_with_a_keyboard() = typing(start = HEAD) { m, f ->
        f.performTextInputSelection(TextRange(HEAD.length))
        f.performTextInput("def f"); f.performTextInput("("); waitForIdle()
        assertEquals("def f()", m.text.text.removePrefix(HEAD))
        f.performTextInput("a"); f.performTextInput(")"); f.performTextInput(":")
        f.performKeyInput { pressKey(Key.Enter) }; waitForIdle()
        assertEquals("def f(a):\n    ", m.text.text.removePrefix(HEAD))
        f.performTextInput("return a"); f.performKeyInput { pressKey(Key.Enter) }; waitForIdle()
        assertEquals("def f(a):\n    return a\n", m.text.text.removePrefix(HEAD), "after return the block is over")
        f.performKeyInput { withKeyDown(Key.CtrlLeft) { repeat(30) { pressKey(Key.Z) } } }; waitForIdle()
        assertEquals(HEAD, m.text.text)
        f.performKeyInput { withKeyDown(Key.CtrlLeft) { repeat(30) { pressKey(Key.Y) } } }; waitForIdle()
        assertEquals("def f(a):\n    return a\n", m.text.text.removePrefix(HEAD))
        assertTrue(m.changed)
        f.performKeyInput { withKeyDown(Key.CtrlLeft) { pressKey(Key.S) } }; waitForIdle()
        assertFalse(m.changed); assertEquals(2, m.versions.size)
        // two lines in and out, a note, a mistake with its fix
        m.selectLine(5); f.performKeyInput { pressKey(Key.Tab) }; waitForIdle(); assertTrue("\n        return a" in m.text.text)
        f.performKeyInput { withKeyDown(Key.ShiftLeft) { pressKey(Key.Tab) } }; f.performKeyInput { withKeyDown(Key.CtrlLeft) { pressKey(Key.Slash) } }; waitForIdle()
        assertTrue("\n    # return a" in m.text.text, m.text.text)
    }

    @OptIn(ExperimentalTestApi::class)
    @Test fun mistakes_and_fixes() = typing(start = EMPTY + "\nprnt(1)\nx = (1\n") { m, _ ->
        assertFalse(m.check()); waitForIdle()
        assertTrue(m.problems.any { it.level == "error" })
        m.typed(TextFieldValue(m.text.text.replace("(1\n", "1\n"), TextRange(0))); m.check(); waitForIdle()
        val p = m.problems.first { it.fix != null }
        onNodeWithText(p.fix!!.label).performClick(); waitForIdle()
        assertTrue("print(1)" in m.text.text, m.text.text)
        assertTrue(m.check())
        m.find("x"); waitForIdle(); assertTrue(m.found.isNotEmpty()); m.next(1); m.find(null)
        // emoji and other long characters keep colors and places right
        m.typed(TextFieldValue(m.text.text + "y = '\uD83D\uDE00\u00e4' + zz\n", TextRange(3))); m.check(); waitForIdle()
        val q = m.problems.first { "zz" in it.text }; assertEquals("zz", m.text.text.substring(q.start, q.end))
    }

    @OptIn(ExperimentalTestApi::class)
    @Test fun from_a_template_to_a_result() = Served().use { h ->
        val s = studio(h); s.refresh()
        h.slicer["install_own"] = { mapOf("key" to "x", "on" to false, "loading" to true) }
        h.slicer["row"] = { mapOf("key" to "x", "on" to true, "loading" to false, "parts" to listOf(mapOf("name" to "x", "kind" to "script"))) }
        h.slicer["run"] = { h.events.tryEmit("plugin_ran" to mapOf("key" to h.now("list").items()[0].fields().text("key"), "state" to "error", "text" to "", "trouble" to mapOf("text" to "too thin", "line" to 20, "stopped" to false, "sentence" to "", "detail" to "ValueError"))) }
        screen(PHONE, s) {
            onNodeWithContentDescription("Make a plugin").performClick(); waitForIdle()
            onNodeWithText("Count and report").performScrollTo().performClick(); waitForIdle()
            val m = s.maker!!
            onNodeWithText("Run").performClick(); waitForIdle()
            waitUntil(timeoutMillis = 5000) { m.outcome != null }; waitForIdle()
            onNodeWithText("too thin").assertExists()
            onNodeWithText("Go to line 20").performClick(); waitForIdle()
            assertEquals(Tab.Code, m.tab); assertEquals(19, m.text.text.take(m.text.selection.start).count { it == '\n' })
            m.typed(TextFieldValue("broken", TextRange(6)))
            assertTrue(s.back()); assertNull(s.maker)
        }
        // what was typed and not saved is there again
        val key = s.list.first { it.id != null }.let { assertTrue(it.draft); it.id!! }
        s.edit(key, key); assertEquals("broken", s.maker!!.text.text); s.maker!!.undo(); assertTrue("Count" in s.maker!!.text.text)
    }
}
