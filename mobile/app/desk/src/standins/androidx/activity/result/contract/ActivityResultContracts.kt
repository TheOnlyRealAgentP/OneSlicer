package androidx.activity.result.contract

import android.content.Intent
import android.net.Uri
import androidx.activity.result.ActivityResult
import desk.FileDialogs
import java.io.File

object ActivityResultContracts {
    abstract class Contract<I, O> { abstract fun run(input: I, then: (O) -> Unit) }
    class OpenDocument : Contract<Array<String>, Uri?>() {
        override fun run(input: Array<String>, then: (Uri?) -> Unit) = FileDialogs.open(input.toList(), false) { then(it.firstOrNull()?.let(Uri::fromFile)) }
    }
    class OpenMultipleDocuments : Contract<Array<String>, List<Uri>>() {
        override fun run(input: Array<String>, then: (List<Uri>) -> Unit) = FileDialogs.open(input.toList(), true) { l -> then(l.map(Uri::fromFile)) }
    }
    class OpenDocumentTree : Contract<Uri?, Uri?>() {
        override fun run(input: Uri?, then: (Uri?) -> Unit) = FileDialogs.folder { then(it?.let(Uri::fromFile)) }
    }
    open class CreateDocument(private val mime: String) : Contract<String, Uri?>() {
        open fun createIntent(context: android.content.Context, input: String) = Intent().setType(mime)   // (asked for by Android only)
        override fun run(input: String, then: (Uri?) -> Unit) = FileDialogs.save(input) { f: File? -> then(f?.let(Uri::fromFile)) }
    }
    class StartActivityForResult : Contract<Intent, ActivityResult>() {
        override fun run(input: Intent, then: (ActivityResult) -> Unit) = FileDialogs.open(emptyList(), input.getBooleanExtra(Intent.EXTRA_ALLOW_MULTIPLE, false)) { l ->
            then(ActivityResult(if (l.isEmpty()) 0 else -1, l.firstOrNull()?.let { Intent(null, Uri.fromFile(it)) }))
        }
    }
}
