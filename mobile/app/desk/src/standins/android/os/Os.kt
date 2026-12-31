package android.os

object Build {
    val SUPPORTED_64_BIT_ABIS = arrayOf("x86_64")
    const val MANUFACTURER = ""; const val MODEL = "Linux"
    object VERSION { const val SDK_INT = 28; const val RELEASE = "" }   // as old as the app runs on: nothing newer is asked for
    object VERSION_CODES { const val Q = 29; const val R = 30; const val S = 31; const val TIRAMISU = 33; const val UPSIDE_DOWN_CAKE = 34 }
}

class Message { @JvmField var obj: Any? = null; fun sendToTarget() {} }

/** A file that is open for the engine: it takes the number and closes it itself. */
class ParcelFileDescriptor(private val file: java.io.File) : AutoCloseable {
    fun detachFd(): Int {
        val out = java.io.FileOutputStream(file); kept += out   // never closed from here: the number belongs to the engine now
        val field = java.io.FileDescriptor::class.java.getDeclaredField("fd").apply { isAccessible = true }   // --add-opens java.base/java.io=ALL-UNNAMED
        return field.getInt(out.fd)
    }
    override fun close() {}
    private companion object { val kept = java.util.Collections.synchronizedList(mutableListOf<Any>()) }
}
