package dev.randoteam.shrink.data.media

import android.database.Cursor
import android.net.Uri
import android.provider.MediaStore
import dev.randoteam.shrink.MediaEntry
import dev.randoteam.shrink.MediaKind

/** Маппинг строк MediaStore в MediaEntry (без привязки к ContentResolver, шаг 28). */
object MediaCursorMapper {
    private fun indexOf(cursor: Cursor, column: String): Int = cursor.getColumnIndex(column)

    private fun stringOr(cursor: Cursor, column: String, default: String): String {
        val idx = indexOf(cursor, column)
        if (idx < 0 || cursor.isNull(idx)) return default
        return cursor.getString(idx) ?: default
    }

    private fun longOr(cursor: Cursor, column: String, default: Long = 0L): Long {
        val idx = indexOf(cursor, column)
        if (idx < 0 || cursor.isNull(idx)) return default
        return cursor.getLong(idx)
    }

    private fun intOr(cursor: Cursor, column: String, default: Int = 0): Int {
        val idx = indexOf(cursor, column)
        if (idx < 0 || cursor.isNull(idx)) return default
        return cursor.getInt(idx)
    }

    fun mapImages(cursor: Cursor, collection: Uri): List<MediaEntry> {
        val out = mutableListOf<MediaEntry>()
        while (cursor.moveToNext()) {
            val id = longOr(cursor, MediaStore.MediaColumns._ID)
            val name = stringOr(cursor, MediaStore.MediaColumns.DISPLAY_NAME, "image_$id")
            val folder = stringOr(cursor, MediaStore.MediaColumns.RELATIVE_PATH, "").trimEnd('/')
            val taken = longOr(cursor, MediaStore.MediaColumns.DATE_TAKEN)
            val added = longOr(cursor, MediaStore.MediaColumns.DATE_ADDED) * 1000L
            out += MediaEntry(
                id = id,
                uri = android.content.ContentUris.withAppendedId(collection, id),
                kind = MediaKind.PHOTO,
                name = name,
                folder = folder,
                bucket = folder.substringAfterLast('/', folder),
                dateMs = if (taken > 0) taken else added,
                sizeBytes = longOr(cursor, MediaStore.MediaColumns.SIZE),
                width = intOr(cursor, MediaStore.MediaColumns.WIDTH),
                height = intOr(cursor, MediaStore.MediaColumns.HEIGHT),
                durationMs = 0L,
                mime = stringOr(cursor, MediaStore.MediaColumns.MIME_TYPE, "image/*"),
                format = name.substringAfterLast('.', "").lowercase(),
            )
        }
        return out
    }

    fun mapVideos(cursor: Cursor, collection: Uri): List<MediaEntry> {
        val out = mutableListOf<MediaEntry>()
        while (cursor.moveToNext()) {
            val id = longOr(cursor, MediaStore.MediaColumns._ID)
            val name = stringOr(cursor, MediaStore.MediaColumns.DISPLAY_NAME, "video_$id")
            val folder = stringOr(cursor, MediaStore.MediaColumns.RELATIVE_PATH, "").trimEnd('/')
            val taken = longOr(cursor, MediaStore.MediaColumns.DATE_TAKEN)
            val added = longOr(cursor, MediaStore.MediaColumns.DATE_ADDED) * 1000L
            out += MediaEntry(
                id = id,
                uri = android.content.ContentUris.withAppendedId(collection, id),
                kind = MediaKind.VIDEO,
                name = name,
                folder = folder,
                bucket = folder.substringAfterLast('/', folder),
                dateMs = if (taken > 0) taken else added,
                sizeBytes = longOr(cursor, MediaStore.MediaColumns.SIZE),
                width = intOr(cursor, MediaStore.MediaColumns.WIDTH),
                height = intOr(cursor, MediaStore.MediaColumns.HEIGHT),
                durationMs = longOr(cursor, MediaStore.Video.Media.DURATION),
                mime = stringOr(cursor, MediaStore.MediaColumns.MIME_TYPE, "video/*"),
                format = name.substringAfterLast('.', "").lowercase(),
            )
        }
        return out
    }
}
