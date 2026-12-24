package dev.randoteam.shrink.data.output

import android.content.ContentResolver
import android.content.ContentValues
import android.content.Context
import android.net.Uri
import android.provider.MediaStore
import dev.randoteam.shrink.CoreBridge
import dev.randoteam.shrink.MediaEntry
import dev.randoteam.shrink.MediaKind
import dev.randoteam.shrink.PhotoConfig
import dev.randoteam.shrink.VideoConfig
import java.io.File
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

/**
 * Публикация в MediaStore (шаг 33): `IS_PENDING=1` → запись → `IS_PENDING=0`.
 * При ошибке строка-черновик удаляется; относительные пути и уникализация приходят из Rust.
 */
object MediaStoreSink {
    private const val PHOTO_ROOT = "Pictures/Shrink"
    private const val VIDEO_ROOT = "Movies/Shrink"

    fun existingPaths(context: Context): List<String> {
        val out = LinkedHashSet<String>()
        collectExisting(context, MediaStore.Images.Media.EXTERNAL_CONTENT_URI, PHOTO_ROOT, out)
        collectExisting(context, MediaStore.Video.Media.EXTERNAL_CONTENT_URI, VIDEO_ROOT, out)
        return out.take(5000).toList()
    }

    private fun collectExisting(context: Context, collection: Uri, root: String, out: MutableSet<String>) {
        try {
            val prefix = "$root/"
            context.contentResolver.query(
                collection,
                arrayOf(MediaStore.MediaColumns.RELATIVE_PATH, MediaStore.MediaColumns.DISPLAY_NAME),
                "${MediaStore.MediaColumns.RELATIVE_PATH} LIKE ?",
                arrayOf("$root%"),
                null,
            )?.use { cursor ->
                val relIdx = cursor.getColumnIndex(MediaStore.MediaColumns.RELATIVE_PATH)
                val nameIdx = cursor.getColumnIndex(MediaStore.MediaColumns.DISPLAY_NAME)
                while (cursor.moveToNext() && out.size < 5000) {
                    val rel = if (relIdx >= 0) cursor.getString(relIdx) ?: "" else ""
                    val name = if (nameIdx >= 0) cursor.getString(nameIdx) ?: "" else ""
                    if (name.isEmpty()) continue
                    val normalizedRel = rel.trimEnd('/')
                    val sub = when {
                        normalizedRel == root -> ""
                        normalizedRel.startsWith(prefix) -> normalizedRel.removePrefix(prefix)
                        else -> continue
                    }
                    out += if (sub.isEmpty()) name else "$sub/$name"
                }
            }
        } catch (_: Exception) {
            // Медиатека может быть недоступна без доступа — существующие пути просто не учитываются.
        }
    }

    private fun uniqueDisplayName(
        resolver: ContentResolver,
        collection: Uri,
        relPath: String,
        desired: String,
    ): String {
        var candidate = desired
        var n = 1
        while (n < 1000) {
            val exists = try {
                resolver.query(
                    collection,
                    arrayOf(MediaStore.MediaColumns._ID),
                    "${MediaStore.MediaColumns.DISPLAY_NAME}=? AND ${MediaStore.MediaColumns.RELATIVE_PATH}=?",
                    arrayOf(candidate, relPath),
                    null,
                )?.use { it.count > 0 } ?: false
            } catch (_: Exception) {
                false
            }
            if (!exists) return candidate
            candidate = Naming.withCounter(desired, n)
            n++
        }
        return candidate
    }

    fun publish(
        context: Context,
        output: File,
        entry: MediaEntry,
        row: CoreBridge.LayoutRow,
        photo: PhotoConfig,
        video: VideoConfig,
    ): Uri? {
        val resolver = context.contentResolver
        val isPhoto = entry.kind == MediaKind.PHOTO
        val collection = if (isPhoto) MediaStore.Images.Media.EXTERNAL_CONTENT_URI else MediaStore.Video.Media.EXTERNAL_CONTENT_URI
        val root = if (isPhoto) PHOTO_ROOT else VIDEO_ROOT
        val folder = row.targetFolder.trim('/')
        val rel = if (folder.isEmpty()) "$root/" else "$root/$folder/"
        val mime = if (isPhoto) photo.codec.mime else video.container.mime
        val name = uniqueDisplayName(resolver, collection, rel, Naming.sanitizeSegment(row.fileName))
        var inserted: Uri? = null
        return try {
            val values = ContentValues().apply {
                put(MediaStore.MediaColumns.DISPLAY_NAME, name)
                put(MediaStore.MediaColumns.MIME_TYPE, mime)
                put(MediaStore.MediaColumns.RELATIVE_PATH, rel)
                put(MediaStore.MediaColumns.IS_PENDING, 1)
            }
            val uri = resolver.insert(collection, values) ?: return null
            inserted = uri
            resolver.openOutputStream(uri)?.use { out -> output.inputStream().use { it.copyTo(out) } }
                ?: throw IllegalStateException(AppText.str(R.string.l10n_0080))
            val publish = ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }
            resolver.update(uri, publish, null, null)
            inserted = null
            uri
        } catch (_: Exception) {
            inserted?.let { runCatching { resolver.delete(it, null, null) } }
            null
        }
    }
}
