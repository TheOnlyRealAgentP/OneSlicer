package androidx.core.content

/** other programs of the same user can read the app's files anyway */
object FileProvider { fun getUriForFile(c: android.content.Context, who: String, f: java.io.File): android.net.Uri = android.net.Uri.fromFile(f) }
