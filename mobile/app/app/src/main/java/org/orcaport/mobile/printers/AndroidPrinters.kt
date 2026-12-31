package org.orcaport.mobile.printers

import android.content.Context
import android.net.wifi.WifiManager
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import org.json.JSONArray
import org.json.JSONObject
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * The printers in the app's own preferences. Codes, keys and passwords are encrypted with a key that never leaves
 * Android's Keystore. On another device (after a restore) they cannot be read; the printer then asks for them again.
 */
/** [name]: what is kept, "printers" or "station" */
class KeystoreVault(ctx: Context, name: String = "printers") : PrinterVault {
    private val prefs = ctx.getSharedPreferences(name, Context.MODE_PRIVATE)
    private val secrets = listOf("code", "key", "password")

    private fun key(): SecretKey {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (store.getKey(ALIAS, null) as? SecretKey)?.let { return it }
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore").run {
            init(KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).setKeySize(256).build())
            generateKey()
        }
    }

    override fun load(): List<JSONObject> = runCatching { JSONArray(prefs.getString("list", "[]")) }.getOrElse { JSONArray() }.objects().map { p ->
        val sealed = p.optString("sealed")
        p.remove("sealed")
        if (sealed.isNotEmpty()) runCatching {
            val bytes = Base64.decode(sealed, Base64.NO_WRAP)
            val cipher = Cipher.getInstance(CIPHER)
            cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, bytes, 0, 12))
            cipher.updateAAD(p.optString("id").toByteArray())   // belongs to this printer only
            val plain = JSONObject(String(cipher.doFinal(bytes, 12, bytes.size - 12)))
            for (k in plain.keys()) p.put(k, plain.getString(k))
        }
        p
    }

    override fun save(printers: List<JSONObject>) {
        val list = JSONArray()
        for (p in printers) {
            val open = JSONObject(p.toString())
            val plain = JSONObject()
            for (k in secrets) { open.optString(k).takeIf { it.isNotEmpty() }?.let { plain.put(k, it) }; open.remove(k) }
            if (plain.length() > 0) runCatching {
                val cipher = Cipher.getInstance(CIPHER)
                cipher.init(Cipher.ENCRYPT_MODE, key())
                cipher.updateAAD(p.optString("id").toByteArray())
                open.put("sealed", Base64.encodeToString(cipher.iv + cipher.doFinal(plain.toString().toByteArray()), Base64.NO_WRAP))
            }   // without a Keystore nothing secret is kept, and the printer asks again next time
            list.put(open)
        }
        prefs.edit().putString("list", list.toString()).apply()
    }

    private companion object { const val ALIAS = "printers"; const val CIPHER = "AES/GCM/NoPadding" }
}

class WifiSearchLock(ctx: Context) : SearchLock {
    private val lock = (ctx.applicationContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager)?.createMulticastLock("printers")?.apply { setReferenceCounted(false) }
    override fun hold() { runCatching { lock?.acquire() } }
    override fun release() { runCatching { lock?.release() } }
}
