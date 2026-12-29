package org.orcaport.mobile

import android.net.Uri

/** The model sites, and which links and files the slicer takes from them. */
object ModelLinks {
    class Site(val name: String, val home: String, vararg val domains: String)

    // the second and later names are the sites' own file servers (from the source of Bambu Studio and Creality Print)
    val SITES = listOf(
        Site("Printables", "https://www.printables.com/model", "printables.com"),
        Site("MakerWorld", "https://makerworld.com/", "makerworld.com", "makerworld.bblmw.com", "public-cdn.bblmw.com"),
        Site("Thingiverse", "https://www.thingiverse.com/", "thingiverse.com"),
        Site("Thangs", "https://thangs.com/", "thangs.com"),
        Site("Creality Cloud", "https://www.crealitycloud.com/", "crealitycloud.com", "file-cdn.creality.com"),
    )

    /** the "open in slicer" schemes these sites use */
    val SCHEMES = setOf("orcaslicer", "prusaslicer", "bambustudio", "bambustudioopen", "cura", "crealityprintlink")

    private val TYPES = listOf(".stl", ".3mf", ".step", ".stp", ".obj", ".amf", ".zip", ".svg", ".gcode")

    /** https, no user name in the address, and one of the sites' own servers */
    fun trusted(u: Uri): Boolean {
        if (u.scheme?.lowercase() != "https" || u.userInfo != null) return false
        val host = u.host?.lowercase()?.trimEnd('.') ?: return false
        return SITES.any { s -> s.domains.any { host == it || host.endsWith(".$it") } }
    }

    /** the file an "open in slicer" link points to; null when it isn't such a link or the file isn't on one of the sites */
    fun fileOf(link: Uri): Uri? {
        if (link.scheme?.lowercase() !in SCHEMES) return null
        val raw = link.toString()
        // scheme://open?file=ADDRESS, as Orca's Downloader reads it: the address is everything after file=, encoded or not.
        // An address that isn't encoded may have parameters of its own.
        val v = raw.substringAfter("file=", "").ifEmpty {
            // bambustudioopen://ADDRESS
            if (link.scheme.equals("bambustudioopen", true)) raw.substringAfter("://") else ""
        }
        val text = if (v.startsWith("https://", true)) v else Uri.decode(v.substringBefore('&'))
        val u = runCatching { Uri.parse(text) }.getOrNull() ?: return null
        return u.takeIf { trusted(it) }
    }

    /** a name for a downloaded file that can't leave its folder, or null when it's no kind of file the slicer opens */
    fun safeName(name: String): String? {
        val n = name.substringAfterLast('/').substringAfterLast('\\').filter { it >= ' ' && it !in "<>:\"|?*" }.trim().trimStart('.')
        val type = TYPES.firstOrNull { n.endsWith(it, true) } ?: return null
        return n.dropLast(type.length).take(100).ifBlank { "model" } + type
    }

    /** the kind of model file by its first bytes, for files that come without a proper name; null when it's none */
    fun typeOf(file: java.io.File): String? {
        val head = ByteArray(1024); val n = file.inputStream().use { it.read(head) }.coerceAtLeast(0)
        val text = String(head, 0, n, Charsets.ISO_8859_1)
        if (text.startsWith("PK\u0003\u0004")) return runCatching { java.util.zip.ZipFile(file).use { z ->
            if (z.entries().asSequence().take(20000).any { it.name.equals("3D/3dmodel.model", true) }) ".3mf" else ".zip" } }.getOrNull()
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
