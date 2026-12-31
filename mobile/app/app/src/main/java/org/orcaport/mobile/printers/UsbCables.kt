package org.orcaport.mobile.printers

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.hardware.usb.UsbConstants
import android.hardware.usb.UsbDevice
import android.hardware.usb.UsbDeviceConnection
import android.hardware.usb.UsbManager
import android.os.Build
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.withTimeoutOrNull
import org.json.JSONObject
import org.orcaport.mobile.engine.Engine
import org.orcaport.mobile.engine.jobj

/**
 * Printers on a USB cable. Android gives a device only to an app the person has allowed, and only through UsbManager; from
 * there the file descriptor goes to Rust (src/printers/src/cable), which speaks with the chip and the board itself.
 */
class UsbCables(private val ctx: Context, private val engine: Engine) : Cables {
    private val usb = ctx.getSystemService(Context.USB_SERVICE) as? UsbManager
    /** stay open as long as Rust uses its copy of the descriptor */
    private val open = HashMap<String, UsbDeviceConnection>()
    private var asked: CompletableDeferred<Boolean>? = null
    override var changed: () -> Unit = {}

    private val ear = object : BroadcastReceiver() {
        override fun onReceive(c: Context, i: Intent) {
            when (i.action) {
                PERMISSION -> asked?.complete(i.getBooleanExtra(UsbManager.EXTRA_PERMISSION_GRANTED, false))
                else -> { val there = devices().map { it.first }; open.keys.filter { it !in there }.forEach { open.remove(it)?.close() }; changed() }
            }
        }
    }

    init {
        // the answer to the question for permission comes from the system, but as our own intent: nobody else may send it
        val filter = IntentFilter(PERMISSION).apply { addAction(UsbManager.ACTION_USB_DEVICE_ATTACHED); addAction(UsbManager.ACTION_USB_DEVICE_DETACHED) }
        runCatching { if (Build.VERSION.SDK_INT >= 33) ctx.registerReceiver(ear, filter, Context.RECEIVER_NOT_EXPORTED) else ctx.registerReceiver(ear, filter) }
    }

    /** The chips Rust knows (cable/chips.rs), or a board with a serial port of its own. */
    private fun known(d: UsbDevice) = d.vendorId in listOf(0x1a86, 0x10c4, 0x0403) || (0 until d.interfaceCount).any { d.getInterface(it).let { i -> i.interfaceClass == UsbConstants.USB_CLASS_COMM && i.interfaceSubclass == 2 } }

    /** Its name for us: the maker's numbers, counted when there are two of the same. Stays the same when it is plugged in again. */
    private fun devices(): List<Pair<String, UsbDevice>> = usb?.deviceList?.values.orEmpty().filter(::known).sortedBy { it.deviceName }.groupBy { "usb:%04x:%04x".format(it.vendorId, it.productId) }
        .flatMap { (name, same) -> same.mapIndexed { i, d -> (if (i == 0) name else "$name/${i + 1}") to d } }

    override suspend fun plugged(): List<JSONObject> = devices().map { (address, d) -> jobj("address" to address, "name" to listOfNotNull(d.manufacturerName, d.productName).distinct().joinToString(" ").ifEmpty { "USB" }) }

    override suspend fun allow(address: String): Boolean {
        val usb = usb ?: return false
        val d = devices().firstOrNull { it.first == address }?.second ?: return false
        if (!usb.hasPermission(d)) {
            val answer = CompletableDeferred<Boolean>(); asked = answer
            // the system writes its answer into it
            val back = PendingIntent.getBroadcast(ctx, 0, Intent(PERMISSION).setPackage(ctx.packageName), PendingIntent.FLAG_UPDATE_CURRENT or if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0)
            usb.requestPermission(d, back)
            if (withTimeoutOrNull(120_000) { answer.await() } != true) return false
        }
        val line = usb.openDevice(d) ?: return false
        open.put(address, line)?.close()
        return runCatching { engine.pure("printers.give_cable", jobj("address" to address, "fd" to line.fileDescriptor)) }.getOrNull() == true
    }

    private companion object { const val PERMISSION = "org.orcaport.mobile.USB" }
}
