package android.provider

import android.content.ContentResolver
import android.net.Uri
import java.io.File

object OpenableColumns { const val DISPLAY_NAME = "_display_name"; const val SIZE = "_size" }

object Settings { object Global { const val ANIMATOR_DURATION_SCALE = "animator_duration_scale"; fun getFloat(c: ContentResolver, name: String, default: Float) = default } }

/** Folders and the files in them; here an id is simply the full path. */
object DocumentsContract {
    object Document { const val COLUMN_DOCUMENT_ID = "document_id"; const val COLUMN_DISPLAY_NAME = "_display_name"; const val COLUMN_MIME_TYPE = "mime_type"; const val MIME_TYPE_DIR = "vnd.android.document/directory" }
    object Root { const val MIME_TYPE_ITEM = "vnd.android.document/root" }
    fun buildRootUri(auth: String, id: String): Uri = Uri.parse("content://$auth/root/$id")
    fun buildDocumentUri(auth: String, id: String): Uri = Uri.parse("content://$auth/document/$id")
    fun getTreeDocumentId(tree: Uri): String = tree.path.orEmpty()
    fun buildChildDocumentsUriUsingTree(tree: Uri, id: String): Uri = Uri.fromFile(File(id))
    fun buildDocumentUriUsingTree(tree: Uri, id: String): Uri = Uri.fromFile(File(id))
    fun createDocument(c: ContentResolver, parent: Uri, mime: String, name: String): Uri? {
        val dir = parent.file() ?: return null
        val end = name.substringAfterLast('.', ""); val plain = if (end.isEmpty()) name else name.dropLast(end.length + 1)
        return Uri.fromFile(generateSequence(0) { it + 1 }.map { File(dir, if (it == 0) name else "$plain ($it)" + if (end.isEmpty()) "" else ".$end") }.first { !it.exists() })
    }
}
