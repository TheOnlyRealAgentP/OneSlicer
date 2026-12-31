package android.util

object Log {
    private fun say(level: String, tag: String, text: String?, e: Throwable? = null): Int { System.err.println("$level $tag: $text"); e?.printStackTrace(); return 0 }
    fun v(tag: String, text: String) = 0
    fun d(tag: String, text: String) = 0
    fun i(tag: String, text: String) = if (System.getProperty("app.log") != null) say("i", tag, text) else 0
    fun w(tag: String, text: String?, e: Throwable? = null) = say("w", tag, text, e)
    fun e(tag: String, text: String?, e: Throwable? = null) = say("e", tag, text, e)
}

class LruCache<K : Any, V : Any>(private val most: Int) {
    private val map = object : LinkedHashMap<K, V>(64, 0.75f, true) { override fun removeEldestEntry(e: MutableMap.MutableEntry<K, V>) = size > most }
    @Synchronized fun get(k: K): V? = map[k]
    @Synchronized fun put(k: K, v: V): V? = map.put(k, v)
    @Synchronized fun evictAll() = map.clear()
}

object Base64 {
    const val DEFAULT = 0; const val NO_WRAP = 2; const val URL_SAFE = 8; const val NO_PADDING = 1
    fun encodeToString(b: ByteArray, flags: Int): String =
        (if (flags and URL_SAFE != 0) java.util.Base64.getUrlEncoder() else java.util.Base64.getEncoder()).let { if (flags and NO_PADDING != 0) it.withoutPadding() else it }.encodeToString(b)
    fun decode(s: String, flags: Int): ByteArray = (if (flags and URL_SAFE != 0) java.util.Base64.getUrlDecoder() else java.util.Base64.getMimeDecoder()).decode(s)
}

class DisplayMetrics { @JvmField var density = 1f; @JvmField var densityDpi = 160; @JvmField var widthPixels = 0; @JvmField var heightPixels = 0; @JvmField var scaledDensity = 1f }
