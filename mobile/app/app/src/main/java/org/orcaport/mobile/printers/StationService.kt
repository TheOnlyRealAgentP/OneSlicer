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
import org.orcaport.mobile.ui.tr

/**
 * Runs while the print station is on, never longer: it keeps the program and its network in the background, and its
 * notification shows all the time that the station is on, with a button to switch it off.
 */
class StationService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            OFF -> station?.switch(false)
            YES, NO -> station?.answer(intent.getLongExtra(JOB, -1), intent.action == YES)
        }
        // has to be shown in any case, even if it was switched off before Android started this service
        val n = Notification.Builder(this, channel(this, ON, tr("Print station"), NotificationManager.IMPORTANCE_LOW)).setSmallIcon(R.drawable.ic_launcher_monochrome).setContentTitle(title).setContentText(text)
            .setOngoing(true).setContentIntent(open(this)).addAction(action(this, OFF, tr("Switch off"), -1)).build()
        if (Build.VERSION.SDK_INT >= 29) startForeground(ID, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE) else startForeground(ID, n)
        running = this
        if (!wanted) stopSelf()
        return START_NOT_STICKY
    }

    override fun onDestroy() { running = null; super.onDestroy() }

    companion object {
        private const val ID = 72; private const val ASK = 73
        private const val ON = "station"; private const val QUESTION = "station_question"
        private const val OFF = "off"; private const val YES = "yes"; private const val NO = "no"; private const val JOB = "job"
        /** set by the app when it starts; the buttons of the notifications go there */
        var station: Station? = null
        private var running: StationService? = null
        private var wanted = false
        private var title = ""; private var text = ""

        private fun channel(c: Context, id: String, name: String, importance: Int): String {
            c.getSystemService(NotificationManager::class.java).createNotificationChannel(NotificationChannel(id, name, importance)); return id
        }
        private fun open(c: Context) = PendingIntent.getActivity(c, 0, Intent(c, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        private fun action(c: Context, what: String, label: String, job: Long): Notification.Action {
            val intent = Intent(c, StationService::class.java).setAction(what).putExtra(JOB, job)
            return Notification.Action.Builder(null, label, PendingIntent.getService(c, 0, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)).build()
        }
    }

    class Guard(private val ctx: Context) : StationGuard {
        private val main = Handler(Looper.getMainLooper())
        private val awake by lazy { (ctx.getSystemService(Context.POWER_SERVICE) as PowerManager).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "printers:station").apply { setReferenceCounted(false) } }
        override val deviceName: String get() = runCatching { android.provider.Settings.Global.getString(ctx.contentResolver, "device_name") }.getOrNull()?.takeIf { it.isNotBlank() } ?: Build.MODEL

        override fun on(title: String, text: String) { main.post {
            wanted = true; StationService.title = title; StationService.text = text
            // not allowed while the app is out of sight: it is then on only as long as Android lets it
            runCatching { ctx.startForegroundService(Intent(ctx, StationService::class.java)) }
        } }
        override fun off() { main.post { wanted = false; running?.stopSelf(); busy(false) } }

        override fun ask(job: Long, title: String, text: String) { main.post {
            val n = Notification.Builder(ctx, channel(ctx, QUESTION, tr("Print station") + ": " + tr("questions"), NotificationManager.IMPORTANCE_HIGH)).setSmallIcon(R.drawable.ic_launcher_monochrome).setContentTitle(title).setContentText(text)
                .setStyle(Notification.BigTextStyle().bigText(text)).setAutoCancel(true).setContentIntent(open(ctx)).addAction(action(ctx, YES, tr("Print"), job)).addAction(action(ctx, NO, tr("No"), job)).build()
            runCatching { ctx.getSystemService(NotificationManager::class.java).notify(ASK, n) }
        } }
        override fun asked() { main.post { runCatching { ctx.getSystemService(NotificationManager::class.java).cancel(ASK) } } }

        /** an hour at most: a page that is forgotten open does not empty the battery */
        override fun busy(yes: Boolean) { runCatching { if (yes) { if (!awake.isHeld) awake.acquire(60 * 60_000L) } else if (awake.isHeld) awake.release() } }
    }
}
