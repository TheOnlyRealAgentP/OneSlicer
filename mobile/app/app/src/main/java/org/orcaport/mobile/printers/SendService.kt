package org.orcaport.mobile.printers

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import org.orcaport.mobile.MainActivity
import org.orcaport.mobile.R

/**
 * Android takes the network from an app a few seconds after another one is in front, and a file on its way to the printer
 * would break off. This service runs while a file is being sent, never longer, and shows how far it is.
 */
class SendService : Service() {
    private var shown = false
    private var awake: PowerManager.WakeLock? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        running = this
        // has to be shown in any case, even if the file has arrived before Android started this service
        val n = notification(this)
        if (Build.VERSION.SDK_INT >= 29) startForeground(ID, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE) else startForeground(ID, n)
        shown = true
        if (!wanted) stopSelf()
        else {
            if (awake == null) awake = (getSystemService(Context.POWER_SERVICE) as PowerManager).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "printers:send").apply { setReferenceCounted(false) }
            // an hour for a file; half a day for a hot printer, whose time begins again with each touch; for a print at a set time until a quarter of an hour after it; a print on the cable may take days
            awake?.acquire(maxOf(if (holding != null) 7 * 86_400_000L else if (hot != null) 12 * 3_600_000L else 60 * 60_000L, waitUntil + 15 * 60_000L - System.currentTimeMillis()))
        }
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        running = null
        runCatching { awake?.release() }
        super.onDestroy()
    }

    companion object {
        private const val ID = 71
        private const val CHANNEL = "printers"
        private var running: SendService? = null
        private val wanted get() = sending || waiting != null || holding != null || hot != null
        /** a print that comes out of this device, over a cable: what and which */
        private var holding: Pair<String, String>? = null
        /** a printer that is hot because of this app */
        private var hot: Pair<String, String>? = null
        private var sending = false
        /** what starts by itself, and when */
        private var waiting: Pair<String, String>? = null
        private var waitUntil = 0L
        private var title = ""
        private var name = ""
        private var percent = -1

        private fun notification(c: Context): Notification {
            c.getSystemService(NotificationManager::class.java).createNotificationChannel(NotificationChannel(CHANNEL, org.orcaport.mobile.ui.tr("Sending to the printer"), NotificationManager.IMPORTANCE_LOW))
            val open = PendingIntent.getActivity(c, 0, Intent(c, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
            return Notification.Builder(c, CHANNEL).setSmallIcon(R.drawable.ic_notification).setContentTitle(if (sending) title else (holding ?: hot ?: waiting)?.first ?: title).setContentText(if (sending) name else (holding ?: hot ?: waiting)?.second ?: name)
                .apply { if (sending) setProgress(100, percent.coerceAtLeast(0), percent < 0) }.setOngoing(true).setOnlyAlertOnce(true).setContentIntent(open).build()
        }
    }

    /** All calls may come from any thread; the service itself only lives on the main one. */
    class Guard(private val ctx: Context) : SendGuard {
        private val main = Handler(Looper.getMainLooper())
        override fun begin(title: String, name: String) { main.post {
            sending = true; SendService.title = title; SendService.name = name; percent = -1
            // not allowed while the app is out of sight; the file is then sent without it
            runCatching { ctx.startForegroundService(Intent(ctx, SendService::class.java)) }
        } }
        override fun progress(percent: Int) { main.post {
            if (percent == SendService.percent) return@post
            SendService.percent = percent
            running?.takeIf { it.shown }?.let { runCatching { ctx.getSystemService(NotificationManager::class.java).notify(ID, notification(ctx)) } }
        } }
        override fun end() { main.post { sending = false; settle() } }
        override fun wait(title: String?, name: String, at: Long) { main.post {
            val next = title?.let { it to name }
            if (next == waiting && at * 1000 == waitUntil) return@post
            waiting = next; waitUntil = at * 1000
            if (next != null && running == null) runCatching { ctx.startForegroundService(Intent(ctx, SendService::class.java)) } else settle()
        } }
        override fun hold(title: String?, name: String) { main.post {
            val next = title?.let { it to name }
            if (next == holding) return@post
            holding = next
            if (next != null && running == null) runCatching { ctx.startForegroundService(Intent(ctx, SendService::class.java)) } else settle()
        } }
        override fun hot(title: String?, name: String) { main.post {
            val next = title?.let { it to name }
            if (next == hot) return@post
            hot = next
            if (next != null && running == null) runCatching { ctx.startForegroundService(Intent(ctx, SendService::class.java)) } else settle()
        } }
        private fun settle() { running?.takeIf { it.shown }?.let { s -> if (!wanted) s.stopSelf() else runCatching { ctx.getSystemService(NotificationManager::class.java).notify(ID, notification(ctx)); s.onStartCommand(null, 0, 0) } } }
    }
}
