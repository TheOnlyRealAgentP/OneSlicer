package android.graphics

import org.jetbrains.skia.ColorAlphaType
import org.jetbrains.skia.ColorType
import org.jetbrains.skia.EncodedImageFormat
import org.jetbrains.skia.Image
import org.jetbrains.skia.ImageInfo
import org.jetbrains.skia.Rect
import org.jetbrains.skia.SamplingMode

/** A picture, on Skia, which Compose draws with. */
class Bitmap(val skia: org.jetbrains.skia.Bitmap) {
    enum class Config { ARGB_8888 }
    enum class CompressFormat { PNG, JPEG }
    val width get() = skia.width; val height get() = skia.height
    fun compress(f: CompressFormat, quality: Int, out: java.io.OutputStream): Boolean {
        val data = Image.makeFromBitmap(skia).encodeToData(if (f == CompressFormat.PNG) EncodedImageFormat.PNG else EncodedImageFormat.JPEG, quality) ?: return false
        out.write(data.bytes); return true
    }
    fun getPixel(x: Int, y: Int) = skia.getColor(x, y)
    fun recycle() {}
    companion object {
        private fun empty(w: Int, h: Int) = org.jetbrains.skia.Bitmap().apply { allocPixels(ImageInfo(w, h, ColorType.BGRA_8888, ColorAlphaType.PREMUL)); erase(0) }
        fun createBitmap(w: Int, h: Int, c: Config) = Bitmap(empty(w, h))
        fun createBitmap(argb: IntArray, w: Int, h: Int, c: Config): Bitmap {
            val b = java.nio.ByteBuffer.allocate(w * h * 4).order(java.nio.ByteOrder.LITTLE_ENDIAN); b.asIntBuffer().put(argb, 0, w * h)
            return Bitmap(org.jetbrains.skia.Bitmap().apply { installPixels(ImageInfo(w, h, ColorType.BGRA_8888, ColorAlphaType.UNPREMUL), b.array(), w * 4) })
        }
        fun createScaledBitmap(from: Bitmap, w: Int, h: Int, smooth: Boolean): Bitmap {
            val to = empty(w, h)
            org.jetbrains.skia.Canvas(to).drawImageRect(Image.makeFromBitmap(from.skia), Rect.makeWH(from.width.toFloat(), from.height.toFloat()), Rect.makeWH(w.toFloat(), h.toFloat()),
                if (smooth) SamplingMode.MITCHELL else SamplingMode.DEFAULT, null, true)
            return Bitmap(to)
        }
    }
}

object BitmapFactory {
    class Options { @JvmField var inSampleSize = 1; @JvmField var inJustDecodeBounds = false; @JvmField var outWidth = 0; @JvmField var outHeight = 0 }
    fun decodeByteArray(b: ByteArray, at: Int, n: Int, o: Options? = null): Bitmap? = runCatching {
        val i = Image.makeFromEncoded(if (at == 0 && n == b.size) b else b.copyOfRange(at, at + n)); o?.outWidth = i.width; o?.outHeight = i.height
        val s = (o?.inSampleSize ?: 1).coerceAtLeast(1); val whole = Bitmap(org.jetbrains.skia.Bitmap.makeFromImage(i))
        if (s == 1) whole else Bitmap.createScaledBitmap(whole, (i.width / s).coerceAtLeast(1), (i.height / s).coerceAtLeast(1), true)
    }.getOrNull().takeUnless { o?.inJustDecodeBounds == true }
    fun decodeFile(path: String?, o: Options? = null): Bitmap? = runCatching { java.io.File(path!!).readBytes() }.getOrNull()?.let { decodeByteArray(it, 0, it.size, o) }
    fun decodeStream(s: java.io.InputStream?): Bitmap? = s?.readBytes()?.let { decodeByteArray(it, 0, it.size) }
}

class Canvas(b: Bitmap) {
    val skia = org.jetbrains.skia.Canvas(b.skia)
    fun drawColor(argb: Int) { skia.clear(argb) }
    fun drawBitmap(b: Bitmap, x: Float, y: Float, paint: Any?) { skia.drawImage(Image.makeFromBitmap(b.skia), x, y) }
}

object Color {
    const val TRANSPARENT = 0; const val WHITE = -1; const val BLACK = 0xFF000000.toInt()
    private val names = mapOf("black" to 0x000000, "white" to 0xFFFFFF, "red" to 0xFF0000, "green" to 0x00FF00, "blue" to 0x0000FF, "yellow" to 0xFFFF00, "cyan" to 0x00FFFF, "magenta" to 0xFF00FF, "gray" to 0x888888)
    fun parseColor(s: String): Int {
        if (!s.startsWith("#")) return (names[s.lowercase()] ?: throw IllegalArgumentException("Unknown color")) or BLACK
        val v = s.drop(1).toLongOrNull(16)
        return when (s.length) { 7 -> v?.or(0xFF000000); 9 -> v; else -> null }?.toInt() ?: throw IllegalArgumentException("Unknown color")
    }
    fun rgb(r: Int, g: Int, b: Int) = BLACK or (r shl 16) or (g shl 8) or b
    fun red(c: Int) = c shr 16 and 255; fun green(c: Int) = c shr 8 and 255; fun blue(c: Int) = c and 255; fun alpha(c: Int) = c ushr 24
    fun colorToHSV(c: Int, out: FloatArray) { val h = java.awt.Color.RGBtoHSB(red(c), green(c), blue(c), null); out[0] = h[0] * 360f; out[1] = h[1]; out[2] = h[2] }
    fun HSVToColor(h: FloatArray): Int = java.awt.Color.HSBtoRGB((h[0].coerceIn(0f, 360f)) / 360f, h[1].coerceIn(0f, 1f), h[2].coerceIn(0f, 1f)) or BLACK
}
