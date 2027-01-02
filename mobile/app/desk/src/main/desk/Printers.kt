@file:Suppress("PackageDirectoryMismatch")
package org.orcaport.mobile.printers

import android.content.Context
import desk.Desk
import desk.Kit
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.security.SecureRandom
import java.util.Base64
import javax.crypto.Cipher
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

/**
 * The printers in the program's own preferences. Codes, keys and passwords are encrypted with a key in a file only this
 * user can read: they do not show up in a copied settings file, but whoever can read all of the user's files can read them.
 */
/** [name]: what is kept, "printers" or "station" */
class KeystoreVault(ctx: Context, name: String = "printers") : PrinterVault {
    private val prefs = ctx.getSharedPreferences(name, Context.MODE_PRIVATE)
    private val file = File(ctx.filesDir, "printers.key")
    private val secrets = listOf("code", "key", "password")

    private val key by lazy {
        val b = runCatching { file.readBytes() }.getOrNull()?.takeIf { it.size == 32 } ?: ByteArray(32).also { n ->
            SecureRandom().nextBytes(n); file.createNewFile(); Desk.mine(file); file.writeBytes(n)
        }
        SecretKeySpec(b, "AES")
    }

    override fun load(): List<JSONObject> = runCatching { JSONArray(prefs.getString("list", "[]")) }.getOrElse { JSONArray() }.objects().map { p ->
        val sealed = p.optString("sealed")
        p.remove("sealed")
        if (sealed.isNotEmpty()) runCatching {
            val b = Base64.getDecoder().decode(sealed)
            val c = Cipher.getInstance(CIPHER)
            c.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, b, 0, 12)); c.updateAAD(p.optString("id").toByteArray())   // belongs to this printer only
            val plain = JSONObject(String(c.doFinal(b, 12, b.size - 12)))
            for (k in plain.keys()) p.put(k, plain.getString(k))
        }
        p
    }

    override fun save(printers: List<JSONObject>) {
        val list = JSONArray()
        for (p in printers) {
            val open = JSONObject(p.toString()); val plain = JSONObject()
            for (k in secrets) { open.optString(k).takeIf { it.isNotEmpty() }?.let { plain.put(k, it) }; open.remove(k) }
            if (plain.length() > 0) runCatching {
                val c = Cipher.getInstance(CIPHER)
                c.init(Cipher.ENCRYPT_MODE, key); c.updateAAD(p.optString("id").toByteArray())
                open.put("sealed", Base64.getEncoder().encodeToString(c.iv + c.doFinal(plain.toString().toByteArray())))
            }
            list.put(open)
        }
        prefs.edit().putString("list", list.toString()).apply()
    }
    private companion object { const val CIPHER = "AES/GCM/NoPadding" }
}

/** On a computer the system makes a serial port of the cable; what is plugged in is looked up when somebody asks. */
class UsbCables(ctx: Context, private val engine: org.orcaport.mobile.engine.Engine) : Cables {
    override suspend fun plugged(): List<JSONObject> = (runCatching { engine.pure("printers.ports") }.getOrNull() as? JSONArray).objects()
    override suspend fun allow(address: String) = true
    override var changed: () -> Unit = {}
}

/** nothing to hold on a desktop */
class WifiSearchLock(ctx: Context) : SearchLock { override fun hold() {}; override fun release() {} }

/** While a file is on its way to the printer: closing the window asks first, and the end is told when another window is in front. */
object SendService {
    @Volatile var sending: String? = null; private set
    /** a print starts by itself later: closing the window asks first */
    @Volatile var waiting: String? = null; private set
    /** a print comes out of this program, over a cable: closing the window asks first */
    @Volatile var holding: String? = null; private set
    class Guard(private val ctx: Context) : SendGuard {
        private var title = ""
        override fun begin(title: String, name: String) { this.title = title; sending = name }
        override fun progress(percent: Int) {}
        override fun wait(title: String?, name: String, at: Long) { waiting = title }
        override fun hold(title: String?, name: String) { holding = title }
        // closing the window switches it off first: see Main.kt
        override fun hot(title: String?, name: String) {}
        override fun end() {
            val name = sending; sending = null
            if (name != null && java.awt.KeyboardFocusManager.getCurrentKeyboardFocusManager().activeWindow == null && System.getProperty("app.quiet") == null)
                Kit.aside("notice") { Kit.ask("notify", "id" to "send", "title" to title, "body" to name) }
        }
    }
}

/** The print station of the desktop program: on while the window is open. */
object StationService {
    var station: Station? = null
    /** a browser is there: closing the window asks first */
    @Volatile var busy = false; private set
    class Guard(private val ctx: Context) : StationGuard {
        override val deviceName: String get() = runCatching { File("/etc/hostname").readText().trim() }.getOrNull()?.takeIf { it.isNotEmpty() } ?: "Computer"
        override fun on(title: String, text: String) {}
        override fun off() {}
        override fun ask(job: Long, title: String, text: String) {
            if (java.awt.KeyboardFocusManager.getCurrentKeyboardFocusManager().activeWindow == null && System.getProperty("app.quiet") == null)
                Kit.aside("notice") { Kit.ask("notify", "id" to "station", "title" to title, "body" to text) }
        }
        override fun asked() {}
        override fun busy(yes: Boolean) { busy = yes }
    }
}
