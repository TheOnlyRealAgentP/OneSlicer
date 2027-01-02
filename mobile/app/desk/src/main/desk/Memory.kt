package org.orcaport.mobile.prepare

import android.content.Context
import java.io.File

// The desktop's version of AndroidMemory.kt.

/** Bytes that are free right now, with what the system can give back; as good as endless when it does not tell. */
fun freeMemory(@Suppress("UNUSED_PARAMETER") ctx: Context): Long =
    runCatching { File("/proc/meminfo").useLines { l -> l.first { it.startsWith("MemAvailable:") }.filter(Char::isDigit).toLong() * 1024 } }.getOrDefault(Long.MAX_VALUE)
