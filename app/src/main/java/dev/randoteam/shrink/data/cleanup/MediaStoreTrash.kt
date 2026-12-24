package dev.randoteam.shrink.data.cleanup

import android.app.PendingIntent
import android.content.ContentResolver
import android.content.Context
import android.content.IntentSender
import android.net.Uri
import android.provider.MediaStore

/** MediaStore Trash/Delete запросы с системным подтверждением (шаг 43). */
object MediaStoreTrash {
    fun isMediaStore(uri: Uri): Boolean = uri.authority == MediaStore.AUTHORITY

    fun createTrashIntentSender(context: Context, uris: List<Uri>): IntentSender? {
        if (uris.isEmpty()) return null
        return try {
            MediaStore.createTrashRequest(context.contentResolver, uris, true).intentSender
        } catch (_: Exception) {
            null
        }
    }

    fun createDeleteIntentSender(context: Context, uris: List<Uri>, requireConfirmation: Boolean = true): IntentSender? {
        if (uris.isEmpty()) return null
        return try {
            MediaStore.createDeleteRequest(context.contentResolver, uris).intentSender
        } catch (_: Exception) {
            null
        }
    }

    fun createTrashPendingIntent(context: Context, uris: List<Uri>): PendingIntent? {
        if (uris.isEmpty()) return null
        return try {
            MediaStore.createTrashRequest(context.contentResolver, uris, true)
        } catch (_: Exception) {
            null
        }
    }

    fun createDeletePendingIntent(context: Context, uris: List<Uri>): PendingIntent? {
        if (uris.isEmpty()) return null
        return try {
            MediaStore.createDeleteRequest(context.contentResolver, uris)
        } catch (_: Exception) {
            null
        }
    }

    private fun queryBoolean(resolver: ContentResolver, uri: Uri, column: String): Boolean? = try {
        resolver.query(uri, arrayOf(column), null, null, null)?.use { cursor ->
            if (cursor.moveToFirst()) cursor.getInt(0) != 0 else null
        }
    } catch (_: Exception) {
        null
    }

    private fun exists(resolver: ContentResolver, uri: Uri): Boolean = try {
        resolver.query(uri, arrayOf(MediaStore.MediaColumns._ID), null, null, null)?.use { it.moveToFirst() } ?: false
    } catch (_: Exception) {
        false
    }

    /** Проверка после системного запроса: строка удалена или помечена как trashed. */
    fun isRemoved(context: Context, uri: Uri): Boolean {
        val resolver = context.contentResolver
        val trashed = queryBoolean(resolver, uri, MediaStore.MediaColumns.IS_TRASHED)
        if (trashed == true) return true
        return !exists(resolver, uri)
    }
}
