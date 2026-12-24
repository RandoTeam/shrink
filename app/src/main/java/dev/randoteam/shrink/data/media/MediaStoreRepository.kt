package dev.randoteam.shrink.data.media

import android.content.Context
import android.provider.MediaStore
import dev.randoteam.shrink.MediaEntry

/** Запросы MediaStore (шаг 28); фильтрация/индекс — в Rust через MediaIndex. */
object MediaStoreRepository {
    val imageProjection = arrayOf(
        MediaStore.MediaColumns._ID,
        MediaStore.MediaColumns.DISPLAY_NAME,
        MediaStore.MediaColumns.RELATIVE_PATH,
        MediaStore.MediaColumns.DATE_TAKEN,
        MediaStore.MediaColumns.DATE_ADDED,
        MediaStore.MediaColumns.SIZE,
        MediaStore.MediaColumns.WIDTH,
        MediaStore.MediaColumns.HEIGHT,
        MediaStore.MediaColumns.MIME_TYPE,
    )

    val videoProjection = arrayOf(
        MediaStore.MediaColumns._ID,
        MediaStore.MediaColumns.DISPLAY_NAME,
        MediaStore.MediaColumns.RELATIVE_PATH,
        MediaStore.MediaColumns.DATE_TAKEN,
        MediaStore.MediaColumns.DATE_ADDED,
        MediaStore.MediaColumns.SIZE,
        MediaStore.MediaColumns.WIDTH,
        MediaStore.MediaColumns.HEIGHT,
        MediaStore.MediaColumns.MIME_TYPE,
        MediaStore.Video.Media.DURATION,
    )

    fun loadImages(context: Context): List<MediaEntry> {
        val collection = MediaStore.Images.Media.EXTERNAL_CONTENT_URI
        val cursor = context.contentResolver.query(
            collection,
            imageProjection,
            null,
            null,
            "${MediaStore.MediaColumns.DATE_ADDED} DESC",
        ) ?: return emptyList()
        return cursor.use { MediaCursorMapper.mapImages(it, collection) }
    }

    fun loadVideos(context: Context): List<MediaEntry> {
        val collection = MediaStore.Video.Media.EXTERNAL_CONTENT_URI
        val cursor = context.contentResolver.query(
            collection,
            videoProjection,
            null,
            null,
            "${MediaStore.MediaColumns.DATE_ADDED} DESC",
        ) ?: return emptyList()
        return cursor.use { MediaCursorMapper.mapVideos(it, collection) }
    }

    fun loadAll(context: Context): List<MediaEntry> {
        val result = mutableListOf<MediaEntry>()
        try {
            result += loadImages(context)
            result += loadVideos(context)
        } catch (_: SecurityException) {
            return emptyList()
        } catch (_: Exception) {
            return result.sortedByDescending { it.dateMs }
        }
        return result.sortedByDescending { it.dateMs }
    }
}
