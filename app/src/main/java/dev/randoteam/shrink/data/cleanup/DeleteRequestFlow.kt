package dev.randoteam.shrink.data.cleanup

import android.content.Context
import android.net.Uri
import java.io.File
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

/**
 * Разделение целей удаления (шаг 43): MediaStore-URI идут через системный
 * createTrashRequest/createDeleteRequest (IntentSender), остальные (SAF/файлы) —
 * напрямую с проверкой результата; отклонение/частичный отказ не выдаются за успех.
 */
object DeleteRequestFlow {
    data class SplitTargets(
        val mediaStore: List<CleanupTarget>,
        val direct: List<CleanupTarget>,
    )

    data class DirectResult(
        val deletedSourceIds: Set<Long>,
        val deletedCompanionCount: Int,
        val failedLabels: List<String>,
    )

    fun split(targets: List<CleanupTarget>): SplitTargets =
        SplitTargets(targets.filter { MediaStoreTrash.isMediaStore(Uri.parse(it.uri)) }, targets.filterNot { MediaStoreTrash.isMediaStore(Uri.parse(it.uri)) })

    fun deleteDirect(context: Context, targets: List<CleanupTarget>): DirectResult {
        val deletedSources = mutableSetOf<Long>()
        var deletedCompanions = 0
        val failed = mutableListOf<String>()
        for (target in targets) {
            val uri = Uri.parse(target.uri)
            when {
                uri.scheme == "file" -> {
                    val file = uri.path?.let { File(it) }
                    val success = try {
                        file != null && (!file.exists() || file.delete())
                    } catch (_: SecurityException) {
                        false
                    } catch (_: Exception) {
                        false
                    }
                    if (success) {
                        if (target.isCompanion) deletedCompanions++ else target.sourceEntryId?.let { deletedSources += it }
                    } else {
                        failed += AppText.str(R.string.l10n_0056, target.label)
                    }
                }
                SafCleanup.isDocumentUri(uri) || uri.scheme == "content" -> {
                    val success = SafCleanup.delete(context, uri) && SafCleanup.isRemoved(context, uri)
                    if (success) {
                        if (target.isCompanion) deletedCompanions++ else target.sourceEntryId?.let { deletedSources += it }
                    } else {
                        failed += AppText.str(R.string.l10n_0057, target.label)
                    }
                }
                else -> failed += AppText.str(R.string.l10n_0058, target.label, uri.scheme)
            }
        }
        return DirectResult(deletedSources, deletedCompanions, failed)
    }

    /** Проверка MediaStore-целей после подтверждения системного запроса. */
    fun verifyMediaStore(context: Context, targets: List<CleanupTarget>): DirectResult {
        val deletedSources = mutableSetOf<Long>()
        var deletedCompanions = 0
        val failed = mutableListOf<String>()
        for (target in targets) {
            if (MediaStoreTrash.isRemoved(context, Uri.parse(target.uri))) {
                if (target.isCompanion) deletedCompanions++ else target.sourceEntryId?.let { deletedSources += it }
            } else {
                failed += AppText.str(R.string.l10n_0059, target.label)
            }
        }
        return DirectResult(deletedSources, deletedCompanions, failed)
    }

    fun sourceExists(context: Context, entry: dev.randoteam.shrink.MediaEntry): Boolean {
        val uri = entry.uri
        if (uri.scheme == "file") return uri.path?.let { File(it).exists() } == true
        if (MediaStoreTrash.isMediaStore(uri)) return !MediaStoreTrash.isRemoved(context, uri)
        return try {
            context.contentResolver.query(uri, arrayOf("_id"), null, null, null)?.use { it.moveToFirst() } ?: true
        } catch (_: Exception) {
            true
        }
    }

    fun outputReadable(context: Context, outputUri: String): Boolean = try {
        val uri = Uri.parse(outputUri)
        context.contentResolver.openFileDescriptor(uri, "r")?.use { it.statSize >= 0 } ?: false
    } catch (_: Exception) {
        false
    }
}
