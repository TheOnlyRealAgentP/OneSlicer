package org.orcaport.mobile.prepare

import android.app.ActivityManager
import android.content.Context

// The desktop program has its own version of this file (desk/src/main/desk/Memory.kt).

/** Bytes that are free right now before Android begins to end programs. */
fun freeMemory(ctx: Context): Long {
    val m = ActivityManager.MemoryInfo()
    (ctx.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager).getMemoryInfo(m)
    return (m.availMem - m.threshold).coerceAtLeast(0)
}
