package desk

import android.app.Activity
import android.content.AssetManager
import android.content.ClipboardManager
import android.content.Intent
import android.content.SharedPreferences
import android.content.pm.ApplicationInfo
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import android.content.res.Resources
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.BuildConfig
import java.io.File
import java.io.InputStream

/** The program on a Linux desktop, in the place of Android's app and activity. */
class Desk : Activity() {
    /** where the program is installed: lib/ (engine), share/ (resources) */
    val home = File(System.getProperty("app.home") ?: ".").absoluteFile
    private fun xdg(name: String, default: String) = File(System.getenv(name)?.takeIf { it.startsWith("/") } ?: "${System.getProperty("user.home")}/$default", BuildConfig.FOLDER).apply { mkdirs() }

    override val filesDir = (System.getProperty("app.data")?.let(::File) ?: xdg("XDG_DATA_HOME", ".local/share")).apply { mkdirs(); mine(this) }
    override val cacheDir = (System.getProperty("app.data")?.let { File(it, "cache") } ?: xdg("XDG_CACHE_HOME", ".cache")).apply { mkdirs(); mine(this) }
    override val packageName: String = BuildConfig.APPLICATION_ID
    override val packageManager = PackageManager(PackageInfo(0, BuildConfig.VERSION_NAME))
    override val applicationInfo = ApplicationInfo(File(home, "lib").path)
    override val resources = Resources()
    override val assets = object : AssetManager { override fun open(name: String): InputStream = (System.getProperty("app.assets")?.let(::File) ?: File(home, "share")).resolve(name).inputStream() }
    private val prefs = mutableMapOf<String, FilePrefs>()
    override fun getSharedPreferences(name: String, mode: Int): SharedPreferences = synchronized(prefs) { prefs.getOrPut(name) { FilePrefs(File(filesDir, "preferences/$name.json")) } }

    /** told what the screens could not do: a page that did not open */
    var say: (String) -> Unit = {}
    var restart: () -> Unit = {}

    override fun startActivity(i: Intent) {
        if (i.action == "restart") return restart()
        // "Share": a copy of the file where the user wants it
        if (i.action == Intent.ACTION_SEND) return i.getParcelableExtra<android.net.Uri>(Intent.EXTRA_STREAM)?.file()?.let { from -> FileDialogs.save(from.name) { to ->
            if (to != null) runCatching { contentResolver.openOutputStream(android.net.Uri.fromFile(to))!!.use { o -> from.inputStream().use { it.copyTo(o) } } }
                .let { r -> javax.swing.SwingUtilities.invokeLater { say(r.exceptionOrNull()?.message ?: "Saved ${to.path}") } }
        } } ?: Unit
        val u = i.data ?: return
        if (u.scheme == "content") { ask("show", "path" to filesDir.path); return }   // Help > Show Configuration Folder
        val f = u.file()
        if (f != null) ask("show", "path" to f.path) else ask("url", "url" to u.toString())
    }
    private fun ask(op: String, vararg a: Pair<String, Any?>) {
        shown += op to a.last().second.toString()
        if (System.getProperty("app.quiet") != null) return   // tests: nothing opens on the screen
        Kit.aside("open") { Kit.ask(op, *a).optString("error").takeIf { it.isNotEmpty() }?.let { e -> javax.swing.SwingUtilities.invokeLater { say(e) } } }
    }
    /** what was handed to other programs, for tests */
    val shown = java.util.concurrent.CopyOnWriteArrayList<Pair<String, String>>()

    override fun getSystemService(name: String): Any? = when (name) {
        CLIPBOARD_SERVICE -> ClipboardManager()
        DISPLAY_SERVICE -> android.hardware.display.DisplayManager()
        WIFI_SERVICE -> android.net.wifi.WifiManager()
        UI_MODE_SERVICE -> android.app.UiModeManager()
        else -> null
    }

    companion object {
        /** for this user's eyes only: printers' codes are in there */
        fun mine(f: File) { runCatching { java.nio.file.Files.setPosixFilePermissions(f.toPath(), java.nio.file.attribute.PosixFilePermissions.fromString(if (f.isDirectory) "rwx------" else "rw-------")) } }
    }
}

/** Preferences in a file of their own, written beside it and put in its place when complete. */
class FilePrefs(private val file: File) : SharedPreferences {
    private val map: MutableMap<String, Any> = java.util.concurrent.ConcurrentHashMap()
    init {
        val j = runCatching { JSONObject(file.readText()) }.getOrElse {
            if (file.exists()) runCatching { file.copyTo(File(file.path + ".damaged"), true) }   // never silently lost
            JSONObject()
        }
        for (k in j.keys()) { val v = j.get(k); map[k] = if (v is JSONArray) Kit.strings(v).toSet() else v }
    }
    override fun getString(k: String, d: String?) = map[k] as? String ?: d
    override fun getBoolean(k: String, d: Boolean) = map[k] as? Boolean ?: d
    override fun getInt(k: String, d: Int) = (map[k] as? Number)?.toInt() ?: d
    override fun getFloat(k: String, d: Float) = (map[k] as? Number)?.toFloat() ?: d
    override fun getLong(k: String, d: Long) = (map[k] as? Number)?.toLong() ?: d
    @Suppress("UNCHECKED_CAST") override fun getStringSet(k: String, d: Set<String>?) = map[k] as? Set<String> ?: d
    override fun contains(k: String) = k in map
    override val all: Map<String, *> get() = map.toMap()
    override fun edit(): SharedPreferences.Editor = Edit()

    @Synchronized private fun write(changes: Map<String, Any?>, clear: Boolean): Boolean {
        if (clear) map.clear()
        for ((k, v) in changes) if (v == null) map.remove(k) else map[k] = v
        return runCatching {
            val j = JSONObject(); for ((k, v) in map.toSortedMap()) j.put(k, if (v is Set<*>) JSONArray(v) else v)
            file.parentFile.mkdirs(); val part = File(file.path + ".part")
            part.outputStream().use { o -> Desk.mine(part); o.write(j.toString(1).toByteArray()); o.fd.sync() }
            java.nio.file.Files.move(part.toPath(), file.toPath(), java.nio.file.StandardCopyOption.REPLACE_EXISTING, java.nio.file.StandardCopyOption.ATOMIC_MOVE)
        }.onFailure { System.err.println("preferences: ${it.message}") }.isSuccess
    }

    private inner class Edit : SharedPreferences.Editor {
        private val changes = linkedMapOf<String, Any?>(); private var clear = false
        private fun set(k: String, v: Any?) = apply { changes[k] = v }
        override fun putString(k: String, v: String?) = set(k, v)
        override fun putBoolean(k: String, v: Boolean) = set(k, v)
        override fun putInt(k: String, v: Int) = set(k, v)
        override fun putFloat(k: String, v: Float) = set(k, v.toDouble())
        override fun putLong(k: String, v: Long) = set(k, v)
        override fun putStringSet(k: String, v: Set<String>?) = set(k, v?.toSet())
        override fun remove(k: String) = set(k, null)
        override fun clear() = apply { clear = true }
        override fun apply() { write(changes, clear) }
        override fun commit() = write(changes, clear)
    }
}
