package org.orcaport.mobile.plugins

import android.content.Context
import android.content.Intent
import java.io.File
import org.json.JSONObject

// The desktop's version of AndroidPlugins.kt. The system does not tell how a program ended, so it notes that itself: "crash"
// stands there while it runs, a normal end writes over it.

private fun note(ctx: Context) = File(ctx.filesDir, "ended")
private fun put(ctx: Context, why: String) { runCatching { note(ctx).writeText("$why ${System.currentTimeMillis()}") } }

/** Ends the program and starts it again; [why] is given to the next start. Also when the engine hangs in a plugin. */
fun restartApp(ctx: Context, why: String) {
    ctx.startActivity(Intent("restart"))
    put(ctx, why)
    Runtime.getRuntime().halt(0)   // a normal exit would wait for the plugin
}

/** How the program ended the last time (pluginkit, store.rs): "crash", "hang", "self", "user" or nothing at the first start. */
fun lastEnd(ctx: Context): JSONObject {
    val (why, ms) = runCatching { note(ctx).readText().split(' ').let { it[0] to it[1].toLong() } }.getOrDefault("" to 0L)
    put(ctx, "crash")
    Runtime.getRuntime().addShutdownHook(Thread { put(ctx, "user") })
    // while it ran the time was that of its start: when it crashed is not known
    return JSONObject().put("why", why).put("ms", if (why == "crash") 0L else ms)
}
