package org.orcaport.mobile

import android.net.Uri
import org.json.JSONArray
import org.json.JSONObject
import org.orcaport.mobile.engine.Native
import org.orcaport.mobile.engine.jobj

/** The model sites, and which links and files the slicer takes from them. The rules are Rust (src/modelsites). */
object ModelLinks {
    class Site(val name: String, val home: String, val domains: List<String>)

    /** `{"ok": …}`, null when the rules refuse */
    private fun ask(command: String, args: JSONObject = JSONObject()): Any? = JSONObject(Native.pure("sites.$command", args.toString())).opt("ok").takeIf { it != JSONObject.NULL }

    val SITES: List<Site> by lazy {
        val list = ask("list") as JSONArray
        List(list.length()) { i -> list.getJSONObject(i).let { s -> Site(s.getString("name"), s.getString("home"), s.getJSONArray("domains").let { d -> List(d.length()) { d.getString(it) } }) } }
    }

    /** the "open in slicer" schemes the app answers to from other apps (AndroidManifest.xml) */
    val SCHEMES = setOf("orcaslicer", "prusaslicer", "bambustudio", "bambustudioopen", "cura", "crealityprintlink")

    /** https, no user name in the address, and one of the sites' own servers */
    fun trusted(u: Uri): Boolean = address(u.toString()) != null

    /** a trusted address, written the way it was understood */
    fun address(url: String): String? = ask("trusted", jobj("url" to url)) as? String

    /** What a tapped link means: `{"do": "stay"|"go"|"file"|"tell"|"ignore", "url", "text"}` */
    fun take(link: String): JSONObject = ask("take", jobj("link" to link)) as? JSONObject ?: jobj("do" to "ignore")

    /** a name for a downloaded file that can't leave its folder, or null when it's no kind of file the slicer opens */
    fun safeName(name: String): String? = ask("name", jobj("name" to name)) as? String

    /** the kind of model file by its first bytes, for files that come without a proper name; null when it's none. [presets]: packed presets are told apart from other ZIP files */
    fun typeOf(file: java.io.File, presets: Boolean = false): String? {
        val head = ByteArray(1024); val n = file.inputStream().use { it.read(head) }.coerceAtLeast(0)
        val text = String(head, 0, n, Charsets.ISO_8859_1)
        if (text.startsWith("PK\u0003\u0004")) return runCatching { java.util.zip.ZipFile(file).use { z ->
            val names = z.entries().asSequence().take(20000).map { it.name.lowercase() }.toSet()
            when { "3d/3dmodel.model" in names -> ".3mf"; presets && "bundle_structure.json" in names -> ".orca_printer"; else -> ".zip" } } }.getOrNull()
        if (text.startsWith("ISO-10303-21")) return ".step"
        if (n >= 84) {   // a binary STL says how many triangles follow
            val b = java.nio.ByteBuffer.wrap(head).order(java.nio.ByteOrder.LITTLE_ENDIAN)
            if ((b.getInt(80).toLong() and 0xffffffffL) * 50 + 84 == file.length()) return ".stl"
        }
        val start = text.trimStart()
        if (start.startsWith("solid") && text.contains("facet")) return ".stl"
        if (Regex("(?m)^v\\s+-?[0-9.]").containsMatchIn(text)) return ".obj"
        if (start.startsWith("<svg") || start.startsWith("<?xml") && text.contains("<svg")) return ".svg"
        return null
    }
}
