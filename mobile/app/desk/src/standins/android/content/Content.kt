package android.content

import android.database.Cursor
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.provider.DocumentsContract
import java.io.File
import java.io.InputStream
import java.io.OutputStream

/** What the screens ask Android's Context for, on a Linux desktop. One for the whole program: [desk.Desk]. */
abstract class Context {
    abstract val filesDir: File
    abstract val cacheDir: File
    abstract val packageName: String
    val applicationContext: Context get() = this
    val contentResolver = ContentResolver()
    abstract val packageManager: android.content.pm.PackageManager
    abstract val applicationInfo: android.content.pm.ApplicationInfo
    abstract val assets: AssetManager
    abstract val resources: android.content.res.Resources
    abstract fun getSharedPreferences(name: String, mode: Int): SharedPreferences
    abstract fun startActivity(i: Intent)
    abstract fun getSystemService(name: String): Any?
    fun getColor(id: Int): Int = 0
    companion object {
        const val MODE_PRIVATE = 0
        const val CLIPBOARD_SERVICE = "clipboard"; const val WIFI_SERVICE = "wifi"; const val DISPLAY_SERVICE = "display"
        const val UI_MODE_SERVICE = "uimode"; const val INPUT_METHOD_SERVICE = "input_method"; const val NOTIFICATION_SERVICE = "notification"
    }
}

interface AssetManager { fun open(name: String): InputStream }

class ContentResolver {
    fun openInputStream(u: Uri): InputStream? = u.file()?.inputStream()
    /** written beside the file and put in its place when complete: a full disk never costs the old version */
    fun openOutputStream(u: Uri, mode: String = "w"): OutputStream? = u.file()?.let(::SafeOutput)
    fun openFileDescriptor(u: Uri, mode: String): ParcelFileDescriptor? = u.file()?.let(::ParcelFileDescriptor)
    fun takePersistableUriPermission(u: Uri, flags: Int) {}
    fun query(u: Uri, columns: Array<String>?, where: String?, args: Array<String>?, order: String?): Cursor? {
        val f = u.file() ?: return null
        if (columns?.firstOrNull() != DocumentsContract.Document.COLUMN_DOCUMENT_ID) return Cursor(listOf(listOf(f.name)))
        return Cursor((f.listFiles() ?: emptyArray()).sortedBy { it.name }.map { listOf(it.absolutePath, it.name, if (it.isDirectory) DocumentsContract.Document.MIME_TYPE_DIR else "application/octet-stream") })
    }
}

private class SafeOutput(private val file: File) : OutputStream() {
    private val part = File(file.absoluteFile.parentFile, ".${file.name.take(200)}.part")
    private val out = part.outputStream()
    private var failed = false
    override fun write(b: Int) = guard { out.write(b) }
    override fun write(b: ByteArray, at: Int, n: Int) = guard { out.write(b, at, n) }
    private inline fun guard(f: () -> Unit) = try { f() } catch (e: java.io.IOException) { failed = true; throw e }
    override fun close() {
        try { out.fd.sync(); out.close() } catch (e: java.io.IOException) { failed = true; part.delete(); throw e }
        if (failed) part.delete() else java.nio.file.Files.move(part.toPath(), file.toPath(), java.nio.file.StandardCopyOption.REPLACE_EXISTING)
    }
}

class Intent(val action: String? = null, var data: Uri? = null) {
    val extras = mutableMapOf<String, Any?>()
    var type: String? = null
        @JvmName("typeIs") set
    fun setDataAndType(u: Uri?, t: String?) = apply { data = u; type = t }
    fun setType(t: String?) = apply { type = t }
    fun setClassName(p: String, c: String) = this
    fun addFlags(f: Int) = this
    fun putExtra(k: String, v: Any?) = apply { extras[k] = v }
    fun getBooleanExtra(k: String, d: Boolean) = extras[k] as? Boolean ?: d
    @Suppress("UNCHECKED_CAST") fun <T> getParcelableExtra(k: String): T? = extras[k] as? T
    @Suppress("UNCHECKED_CAST") fun <T> getParcelableArrayListExtra(k: String): ArrayList<T>? = extras[k] as? ArrayList<T>
    var clipData: ClipData? = null
    companion object {
        const val ACTION_VIEW = "view"; const val ACTION_SEND = "send"; const val ACTION_SEND_MULTIPLE = "send several"; const val EXTRA_STREAM = "stream"; const val EXTRA_ALLOW_MULTIPLE = "multiple"; const val EXTRA_TEXT = "text"
        const val FLAG_ACTIVITY_NEW_TASK = 1; const val FLAG_ACTIVITY_CLEAR_TASK = 2; const val FLAG_GRANT_READ_URI_PERMISSION = 4; const val FLAG_GRANT_WRITE_URI_PERMISSION = 8
        fun createChooser(i: Intent, title: String?) = i
    }
}

class ClipData(val label: String, val text: String) { companion object { fun newPlainText(label: String, text: String) = ClipData(label, text) } }
class ClipboardManager {
    fun setPrimaryClip(c: ClipData) = java.awt.Toolkit.getDefaultToolkit().systemClipboard.setContents(java.awt.datatransfer.StringSelection(c.text), null)
}

interface SharedPreferences {
    fun getString(k: String, d: String?): String?
    fun getBoolean(k: String, d: Boolean): Boolean
    fun getInt(k: String, d: Int): Int
    fun getFloat(k: String, d: Float): Float
    fun getLong(k: String, d: Long): Long
    fun getStringSet(k: String, d: Set<String>?): Set<String>?
    fun contains(k: String): Boolean
    val all: Map<String, *>
    fun edit(): Editor
    interface Editor {
        fun putString(k: String, v: String?): Editor
        fun putBoolean(k: String, v: Boolean): Editor
        fun putInt(k: String, v: Int): Editor
        fun putFloat(k: String, v: Float): Editor
        fun putLong(k: String, v: Long): Editor
        fun putStringSet(k: String, v: Set<String>?): Editor
        fun remove(k: String): Editor
        fun clear(): Editor
        fun apply()
        fun commit(): Boolean
    }
}
