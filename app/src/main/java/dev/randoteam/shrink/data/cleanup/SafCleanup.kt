package dev.randoteam.shrink.data.cleanup

import android.content.Context
import android.net.Uri
import android.provider.DocumentsContract

/** Удаление документов SAF через DocumentsContract (шаг 43). */
object SafCleanup {
    fun isDocumentUri(uri: Uri): Boolean = uri.authority?.contains("documents") == true || uri.scheme == "content" && uri.path?.contains("/document/") == true

    fun delete(context: Context, uri: Uri): Boolean {
        return try {
            if (isDocumentUri(uri)) {
                DocumentsContract.deleteDocument(context.contentResolver, uri)
            } else {
                context.contentResolver.delete(uri, null, null) > 0
            }
        } catch (_: Exception) {
            false
        }
    }

    fun isRemoved(context: Context, uri: Uri): Boolean = try {
        context.contentResolver.query(uri, arrayOf(DocumentsContract.Document.COLUMN_DOCUMENT_ID), null, null, null)
            ?.use { !it.moveToFirst() } ?: true
    } catch (_: Exception) {
        true
    }
}
