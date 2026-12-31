package org.orcaport.mobile.plugins

import android.app.ActivityManager
import android.app.ApplicationExitInfo
import android.content.Context
import android.os.Build
import org.json.JSONObject
import org.orcaport.mobile.RestartActivity

// What only Android can tell or do for the plugin pages; the desktop program has its own version of this file.

/** Ends the app and starts it again; [why] is given to the next start. */
fun restartApp(ctx: Context, why: String) = RestartActivity.restart(ctx, why)

/** How the app ended the last time, for the plugin that had the word then (pluginkit, store.rs). */
fun lastEnd(ctx: Context): JSONObject {
    val o = JSONObject().put("why", "").put("ms", 0L)
    val own = RestartActivity.reason(ctx)
    if (Build.VERSION.SDK_INT >= 30) {
        val m = ctx.getSystemService(ActivityManager::class.java)
        val e = runCatching { m.getHistoricalProcessExitReasons(null, 0, 5) }.getOrNull()?.firstOrNull { it.processName == ctx.packageName } ?: return o.put("why", own)
        o.put("ms", e.timestamp).put("why", own.ifEmpty { when (e.reason) {
            ApplicationExitInfo.REASON_CRASH, ApplicationExitInfo.REASON_CRASH_NATIVE -> "crash"
            ApplicationExitInfo.REASON_ANR -> "hang"
            ApplicationExitInfo.REASON_LOW_MEMORY -> "memory"
            ApplicationExitInfo.REASON_USER_REQUESTED, ApplicationExitInfo.REASON_USER_STOPPED -> "user"
            ApplicationExitInfo.REASON_EXIT_SELF -> "self"
            15, 16 -> "update"   // REASON_PACKAGE_STATE_CHANGE, REASON_PACKAGE_UPDATED (Android 14)
            else -> ""
        } })
    } else o.put("why", own)
    return o
}
