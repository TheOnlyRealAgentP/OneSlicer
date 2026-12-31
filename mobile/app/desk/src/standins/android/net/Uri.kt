package android.net

import java.io.File
import java.net.URI
import java.net.URLDecoder
import java.net.URLEncoder

/** An address: of a file ("file:") or in the web. What Android's Uri does, for the calls the screens make. */
class Uri private constructor(private val text: String) {
    val scheme: String? = Regex("^([A-Za-z][A-Za-z0-9+.-]*):").find(text)?.groupValues?.get(1)
    private val rest = if (scheme != null) text.substring(scheme.length + 1) else text
    private val main = rest.substringBefore('#')
    val fragment: String? = if ('#' in rest) decode(rest.substringAfter('#')) else null
    val encodedQuery: String? = if ('?' in main) main.substringAfter('?') else null
    private val before = main.substringBefore('?')
    val encodedAuthority: String? = if (before.startsWith("//")) before.drop(2).substringBefore('/') else null
    val authority: String? = encodedAuthority?.let(::decode)
    val userInfo: String? = authority?.takeIf { '@' in it }?.substringBeforeLast('@')
    val host: String? = authority?.substringAfterLast('@')?.let { if (it.startsWith("[")) it.substringAfter('[').substringBefore(']') else it.substringBefore(':') }
    val port: Int = authority?.substringAfterLast('@')?.substringAfterLast(']')?.substringAfterLast(':', "")?.toIntOrNull() ?: -1
    val encodedPath: String? = if (encodedAuthority != null) before.drop(2 + encodedAuthority.length) else before.takeIf { it.startsWith("/") || scheme == null }
    val path: String? = encodedPath?.let(::decode)
    val query: String? = encodedQuery?.let(::decode)
    val pathSegments: List<String> get() = encodedPath.orEmpty().split('/').filter { it.isNotEmpty() }.map(::decode)
    val lastPathSegment: String? get() = pathSegments.lastOrNull()
    val isHierarchical: Boolean get() = scheme == null || rest.startsWith("/")
    val queryParameterNames: Set<String> get() = encodedQuery.orEmpty().split('&').filter { it.isNotEmpty() }.map { decode(it.substringBefore('=')) }.toSet()

    fun getQueryParameter(key: String): String? =
        encodedQuery?.split('&')?.firstOrNull { decode(it.substringBefore('=')) == key }?.let { decode(it.substringAfter('=', "").replace('+', ' ')) }

    fun buildUpon() = Builder(this)
    override fun toString() = text
    override fun equals(other: Any?) = other is Uri && other.text == text
    override fun hashCode() = text.hashCode()

    /** the file it stands for, null for an address in the web */
    fun file(): File? = if (scheme == "file" || scheme == null) path?.let(::File) else null

    class Builder(private val from: Uri) {
        private var path = from.encodedPath.orEmpty()
        private var query = from.encodedQuery
        private var scheme = from.scheme
        fun scheme(s: String?) = apply { scheme = s }
        fun appendPath(p: String) = apply { path = path.trimEnd('/') + "/" + encode(p) }
        fun path(p: String?) = apply { path = p.orEmpty().split('/').joinToString("/") { encode(it) } }
        fun encodedPath(p: String?) = apply { path = p.orEmpty() }
        fun clearQuery() = apply { query = null }
        fun appendQueryParameter(k: String, v: String?) = apply { query = (query?.let { "$it&" } ?: "") + encode(k) + "=" + encode(v.orEmpty()) }
        fun fragment(f: String?) = this
        fun build() = parse((scheme?.let { "$it:" } ?: "") + (from.encodedAuthority?.let { "//$it" } ?: "") + path + (query?.let { "?$it" } ?: ""))
    }

    companion object {
        @JvmField val EMPTY = Uri("")
        @JvmStatic fun parse(s: String) = Uri(s)
        @JvmStatic fun fromFile(f: File) = Uri("file://" + f.absolutePath.split('/').joinToString("/") { encode(it) })
        @JvmStatic fun decode(s: String): String = runCatching { URLDecoder.decode(s.replace("+", "%2B"), "UTF-8") }.getOrDefault(s)
        @JvmStatic fun encode(s: String): String = URLEncoder.encode(s, "UTF-8").replace("+", "%20").replace("%7E", "~").replace("*", "%2A")
        @JvmStatic fun encode(s: String, allow: String): String = s.map { if (it in allow) it.toString() else encode(it.toString()) }.joinToString("")
    }
}
