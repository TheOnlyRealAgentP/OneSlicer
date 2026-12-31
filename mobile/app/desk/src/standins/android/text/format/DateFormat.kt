package android.text.format

import android.content.Context
import java.text.SimpleDateFormat
import java.util.Locale

/** Twelve hours or twenty-four: Linux has no switch for it, the language of the times says it. */
object DateFormat {
    fun is24HourFormat(context: Context): Boolean {
        val l = listOf("LC_ALL", "LC_TIME", "LANG").firstNotNullOfOrNull { n -> System.getenv(n)?.ifEmpty { null } }?.substringBefore('.')?.replace('_', '-')?.let(Locale::forLanguageTag) ?: Locale.getDefault(Locale.Category.FORMAT)
        return (java.text.DateFormat.getTimeInstance(java.text.DateFormat.SHORT, l) as? SimpleDateFormat)?.toPattern()?.contains('a') != true
    }
}
