package org.orcaport.mobile.printers

import android.app.Activity
import android.content.Intent
import android.nfc.NfcAdapter
import android.nfc.Tag
import android.nfc.tech.MifareUltralight
import android.nfc.tech.Ndef
import android.nfc.tech.NfcV
import android.provider.Settings
import java.lang.ref.WeakReference

/** NFC of an Android phone. Nothing is ever written to a tag, and no keys are tried: what is locked stays locked. */
class AndroidTags private constructor(activity: Activity, private val nfc: NfcAdapter) : TagReader {
    private val activity = WeakReference(activity)
    override val on: Boolean get() = runCatching { nfc.isEnabled }.getOrDefault(false)

    override fun start(found: (TagSeen) -> Unit) {
        val a = activity.get() ?: return
        runCatching { nfc.enableReaderMode(a, { tag -> found(read(tag)) }, NfcAdapter.FLAG_READER_NFC_A or NfcAdapter.FLAG_READER_NFC_V, null) }
    }
    override fun stop() { activity.get()?.let { a -> runCatching { nfc.disableReaderMode(a) } } }
    override fun settings() { activity.get()?.let { a -> runCatching { a.startActivity(Intent(Settings.ACTION_NFC_SETTINGS)) } } }

    private fun read(tag: Tag): TagSeen {
        val uid = tag.id.joinToString("") { "%02X".format(it) }
        val message = Ndef.get(tag)?.let { n -> n.cachedNdefMessage ?: runCatching { n.use { it.connect(); it.ndefMessage } }.getOrNull() }?.toByteArray()
        return TagSeen(uid, message, if (message == null) pages(tag) ?: blocks(tag) else null)
    }

    /** The pages for users of an NTAG: four at a time, as far as the chip goes or 40 of them. TigerTag writes there without a message. */
    private fun pages(tag: Tag): ByteArray? = MifareUltralight.get(tag)?.let { chip -> gather(chip) { chip.connect(); { at -> if (at < 10) chip.readPages(4 + 4 * at) else null } } }

    /** The blocks of an ICODE, one at a time. */
    private fun blocks(tag: Tag): ByteArray? = NfcV.get(tag)?.let { chip -> gather(chip) {
        chip.connect(); { at -> if (at < 80) chip.transceive(byteArrayOf(0x02, 0x20, at.toByte())).takeIf { it.size > 1 && it[0].toInt() and 1 == 0 }?.let { it.copyOfRange(1, it.size) } else null }
    } }

    /** What could be read until the tag was taken away. */
    private fun gather(chip: java.io.Closeable, open: () -> (Int) -> ByteArray?): ByteArray? {
        var out = ByteArray(0)
        runCatching { chip.use { val next = open(); var at = 0; while (true) { out += next(at++) ?: break } } }
        return out.takeIf { it.isNotEmpty() }
    }

    companion object {
        /** null on a device without NFC */
        fun of(activity: Activity): AndroidTags? = runCatching { NfcAdapter.getDefaultAdapter(activity) }.getOrNull()?.let { AndroidTags(activity, it) }
    }
}
