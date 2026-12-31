package org.orcaport.mobile

import android.net.Uri
import android.webkit.CookieManager
import android.webkit.URLUtil
import java.io.File
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL

/** One file from a model site, over https only, with the cookies the site itself set for each address. */
object ModelDownload {
    private const val LIMIT = 1L shl 30   // 1 GB

    fun fetch(dir: File, from: Uri, page: String?, agent: String?, suggested: String?): File {
        // a link from outside: only the address as the rules have understood it
        var url = URL(if (page != null) from.toString() else ModelLinks.address(from.toString()) ?: throw IOException("This link doesn't lead to one of the model sites"))
        repeat(8) {
            if (url.protocol != "https") throw IOException("The site offered an unprotected download")
            val c = url.openConnection() as HttpURLConnection
            try {
                c.instanceFollowRedirects = false   // each step gets its own cookies, never those of another site
                c.connectTimeout = 20000; c.readTimeout = 30000
                agent?.let { c.setRequestProperty("User-Agent", it) }
                CookieManager.getInstance().getCookie(url.toString())?.let { c.setRequestProperty("Cookie", it) }
                val code = c.responseCode
                if (code in 300..399) {
                    url = URL(url, c.getHeaderField("Location") ?: throw IOException("The download failed ($code)"))
                    return@repeat
                }
                if (code == 401 || code == 403) throw IOException("The site wants you to sign in first, in the Models tab")
                if (code != 200) throw IOException("The download failed ($code)")
                val type = c.contentType
                val names = listOf(URLUtil.guessFileName(url.toString(), c.getHeaderField("Content-Disposition"), type), suggested,
                    url.path.substringAfterLast('/'), Uri.parse(from.toString()).lastPathSegment)
                if (type?.startsWith("text/html") == true) throw IOException("The site sent a page instead of the model. Sign in there first.")
                dir.mkdirs(); val part = File(dir, "download.part")
                try {
                    var n = 0L; val length = c.getHeaderField("Content-Length")?.toLongOrNull() ?: -1
                    if (length > LIMIT || length > dir.usableSpace / 2) throw IOException("The file is too large for the free space")
                    c.inputStream.use { i -> part.outputStream().use { o ->
                        val b = ByteArray(1 shl 16)
                        while (true) { val k = i.read(b); if (k < 0) break; n += k; if (n > LIMIT) throw IOException("The file is too large"); o.write(b, 0, k) }
                    } }
                    if (length >= 0 && n != length) throw IOException("The download was cut short")
                    return named(part, names)
                } finally { part.delete() }
            } finally { c.disconnect() }
        }
        throw IOException("The site keeps redirecting the download")
    }

    /** gives a finished download the first usable name, or one after its content */
    fun named(part: File, names: List<String?>): File {
        val name = names.firstNotNullOfOrNull { n -> n?.let { ModelLinks.safeName(it) } }
            ?: ModelLinks.typeOf(part)?.let { type -> ModelLinks.safeName((names.firstOrNull { !it.isNullOrBlank() }?.substringBeforeLast('.') ?: "model") + type) }
            ?: throw IOException("This isn't a file the slicer can open")
        val out = File(part.parentFile, name)
        out.delete(); if (!part.renameTo(out)) throw IOException("The file couldn't be saved")
        return out
    }

    /** a file the page itself put together, coming in pieces; only one that was asked for, and not larger than it said */
    class FromPage(private val dir: File) {
        private var out: java.io.OutputStream? = null; private var left = -1L; private var name = ""
        private val part = File(dir, "page.part")
        fun begin(info: org.json.JSONObject) {
            left = info.optLong("size", -1); name = info.optString("name")
            if (left <= 0 || left > LIMIT || left > dir.usableSpace.coerceAtLeast(dir.parentFile?.usableSpace ?: 0) / 2) throw IOException("The file is empty or too large")
            dir.mkdirs(); out = part.outputStream()
        }
        fun add(b: ByteArray) { left -= b.size; if (left < 0) throw IOException("The download was damaged"); (out ?: throw IOException("The download failed")).write(b) }
        fun end(): File { out?.close(); out = null; if (left != 0L) throw IOException("The download was cut short"); return named(part, listOf(name)) }
        fun drop() { runCatching { out?.close() }; out = null; part.delete() }
    }
}
