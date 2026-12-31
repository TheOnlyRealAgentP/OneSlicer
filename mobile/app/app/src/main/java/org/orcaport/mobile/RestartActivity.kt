package org.orcaport.mobile

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.os.Process
import java.io.File

/**
 * Ends the app and starts it again, from a process of its own: also when the engine hangs in a plugin, where a normal
 * exit would wait for it.
 */
class RestartActivity : Activity() {
    override fun onCreate(saved: Bundle?) {
        super.onCreate(saved)
        Process.killProcess(intent.getIntExtra("pid", 0))
        packageManager.getLaunchIntentForPackage(packageName)?.let { startActivity(it.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK)) }
        finish()
        Process.killProcess(Process.myPid())
    }

    companion object {
        private fun note(ctx: Context) = File(ctx.filesDir, "ended")
        /** [why] is given to the next start, see lastEnd */
        fun restart(ctx: Context, why: String) {
            runCatching { note(ctx).writeText(why) }
            ctx.startActivity(Intent(ctx, RestartActivity::class.java).putExtra("pid", Process.myPid()).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        }
        fun reason(ctx: Context): String = note(ctx).let { f -> runCatching { f.readText().also { f.delete() } }.getOrDefault("") }
    }
}
