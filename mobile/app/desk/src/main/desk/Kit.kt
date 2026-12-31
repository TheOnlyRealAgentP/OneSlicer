package desk

import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/** The Rust library that talks to the Linux desktop (deskkit): one question, one answer; may wait as long as a dialog is open. */
object Kit {
    val there = runCatching { System.getProperty("deskkit.path")?.let { System.load(it) } ?: System.loadLibrary("deskkit") }.isSuccess

    @JvmStatic private external fun ask(question: String): String

    fun ask(op: String, vararg args: Pair<String, Any?>): JSONObject =
        if (!there) JSONObject().put("none", true) else JSONObject(ask(JSONObject().put("op", op).apply { for ((k, v) in args) put(k, v) }.toString()))

    fun strings(a: JSONArray?): List<String> = a?.let { l -> List(l.length()) { l.getString(it) } } ?: emptyList()

    /** a thread for something that waits */
    fun aside(name: String, f: () -> Unit) = Thread(f, name).apply { isDaemon = true; start() }
}

/** The system's file dialogs, through the portal every Linux desktop has; Java's own where there is none (a plain container). */
object FileDialogs {
    /** for tests: answers instead of dialogs, one after the other */
    val answers = java.util.concurrent.ConcurrentLinkedQueue<List<File>>()
    @Volatile var window = 0L
    private var lastDir: File? = null
    private val models = listOf("*.3mf", "*.stl", "*.obj", "*.step", "*.stp", "*.amf", "*.svg", "*.dxf", "*.zip", "*.gcode", "*.gco", "*.g", "*.drc")

    private fun home() = lastDir?.takeIf { it.isDirectory } ?: File(System.getProperty("user.home"))

    private fun run(op: String, name: String?, several: Boolean, then: (List<File>) -> Unit) {
        answers.poll()?.let { return then(it) }
        val dir = home()
        Kit.aside("file dialog") {
            val a = Kit.ask(op, "title" to when (op) { "save" -> "Save"; "folder" -> "Choose a folder"; else -> "Open" }, "name" to name, "several" to several, "dir" to dir.path, "window" to window,
                "kinds" to if (op == "open") JSONArray().put(JSONObject().put("name", "All files").put("globs", JSONArray().put("*"))).put(JSONObject().put("name", "Models and projects").put("globs", JSONArray(models))) else JSONArray())
            val l = if (a.has("files")) Kit.strings(a.getJSONArray("files")).map(::File) else own(op, name, several, dir)
            l.firstOrNull()?.let { lastDir = if (op == "folder") it else it.parentFile }
            then(l)
        }
    }

    private fun own(op: String, name: String?, several: Boolean, dir: File): List<File> {
        var l = emptyList<File>()
        javax.swing.SwingUtilities.invokeAndWait {
            val c = javax.swing.JFileChooser(dir).apply { preferredSize = java.awt.Dimension(860, 560) }
            if (op == "folder") c.fileSelectionMode = javax.swing.JFileChooser.DIRECTORIES_ONLY
            c.isMultiSelectionEnabled = several
            if (name != null) c.selectedFile = File(dir, name)
            val owner = java.awt.Window.getWindows().firstOrNull { it.isShowing }
            while (true) {
                if ((if (op == "save") c.showSaveDialog(owner) else c.showOpenDialog(owner)) != javax.swing.JFileChooser.APPROVE_OPTION) break
                l = if (several) c.selectedFiles.toList() else listOf(c.selectedFile)
                if (op != "save" || !l[0].exists() || javax.swing.JOptionPane.showConfirmDialog(c, "Replace ${l[0].name}?", "Save", javax.swing.JOptionPane.YES_NO_OPTION) == javax.swing.JOptionPane.YES_OPTION) break
                l = emptyList()
            }
        }
        return l
    }

    fun open(mimes: List<String>, several: Boolean, then: (List<File>) -> Unit) = run("open", null, several, then)
    /** with the ending of [name] when none was typed; a file of that name is asked about, as the dialog could not know */
    fun save(name: String, then: (File?) -> Unit) = run("save", name, false) { l ->
        val end = name.substringAfterLast('.', ""); val f = l.firstOrNull()
        if (f == null || end.isEmpty() || f.name.contains('.')) return@run then(f)
        val g = File(f.path + ".$end")
        if (!g.exists()) then(g) else javax.swing.SwingUtilities.invokeLater {
            then(g.takeIf { javax.swing.JOptionPane.showConfirmDialog(java.awt.Window.getWindows().firstOrNull { it.isShowing }, "Replace ${g.name}?", "Save", javax.swing.JOptionPane.YES_NO_OPTION) == javax.swing.JOptionPane.YES_OPTION })
        }
    }
    fun folder(then: (File?) -> Unit) = run("folder", null, false) { then(it.firstOrNull()) }
}
