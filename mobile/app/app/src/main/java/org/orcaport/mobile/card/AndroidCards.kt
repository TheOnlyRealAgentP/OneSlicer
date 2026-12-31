package org.orcaport.mobile.card

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.DocumentsContract
import java.io.File
import java.io.FileOutputStream

/**
 * A folder on the card or stick, picked once with the system's picker and remembered. The file is written under another
 * name, synced and then renamed, so the final name never holds half a file.
 */
class AndroidCards(private val context: Context) : Cards {
    private val prefs = context.getSharedPreferences("card", Context.MODE_PRIVATE)
    private val resolver get() = context.contentResolver
    override val picks = true

    override fun places(): List<CardPlace> {
        val tree = prefs.getString("tree", null)?.let(Uri::parse) ?: return emptyList()
        if (resolver.persistedUriPermissions.none { it.uri == tree && it.isWritePermission }) return emptyList()
        val id = DocumentsContract.getTreeDocumentId(tree)
        return listOf(CardPlace(id.substringAfter(':').ifEmpty { id.substringBefore(':') }, tree.toString()))
    }

    override fun remember(folder: Uri) {
        runCatching { resolver.takePersistableUriPermission(folder, Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION) }
        prefs.edit().putString("tree", folder.toString()).apply()
    }

    override fun forget() { prefs.edit().remove("tree").apply() }

    private fun child(tree: Uri, name: String): Uri? {
        val children = DocumentsContract.buildChildDocumentsUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree))
        resolver.query(children, arrayOf(DocumentsContract.Document.COLUMN_DOCUMENT_ID, DocumentsContract.Document.COLUMN_DISPLAY_NAME), null, null, null)?.use { c ->
            while (c.moveToNext()) if (c.getString(1).equals(name, ignoreCase = true)) return DocumentsContract.buildDocumentUriUsingTree(tree, c.getString(0))
        }
        return null
    }

    override fun write(place: CardPlace, file: File, name: String): Result<String> {
        var part: Uri? = null
        try {
            val tree = Uri.parse(place.id)
            val folder = DocumentsContract.buildDocumentUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree))
            val temp = "oneslicer-saving.part"
            child(tree, temp)?.let { DocumentsContract.deleteDocument(resolver, it) }
            val made = DocumentsContract.createDocument(resolver, folder, "application/octet-stream", temp) ?: return Result.failure(Exception("gone"))
            part = made
            resolver.openFileDescriptor(made, "w")?.use { fd ->
                FileOutputStream(fd.fileDescriptor).use { out -> file.inputStream().use { it.copyTo(out) }; out.flush(); fd.fileDescriptor.sync() }
            } ?: return Result.failure(Exception("gone"))
            child(tree, name)?.let { DocumentsContract.deleteDocument(resolver, it) }
            val done = DocumentsContract.renameDocument(resolver, made, name) ?: made
            part = null
            val got = resolver.query(done, arrayOf(DocumentsContract.Document.COLUMN_DISPLAY_NAME), null, null, null)?.use { if (it.moveToFirst()) it.getString(0) else null }
            return Result.success(got ?: name)
        } catch (e: Exception) {
            val text = e.message.orEmpty()
            return Result.failure(Exception(when {
                "ENOSPC" in text || "No space" in text -> "full"
                "EROFS" in text || "Read-only" in text || "EACCES" in text -> "readonly"
                e is SecurityException || e is java.io.FileNotFoundException || "ENOENT" in text || "EIO" in text || "ENODEV" in text -> "gone"
                else -> "failed: $text"
            }))
        } finally {
            part?.let { runCatching { DocumentsContract.deleteDocument(resolver, it) } }
        }
    }
}
