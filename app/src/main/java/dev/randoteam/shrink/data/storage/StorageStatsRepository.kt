package dev.randoteam.shrink.data.storage

import android.content.Context
import android.os.Environment
import android.os.StatFs
import dev.randoteam.shrink.CoreBridge
import dev.randoteam.shrink.FeaturePolicy
import dev.randoteam.shrink.MediaEntry
import dev.randoteam.shrink.MediaKind
import dev.randoteam.shrink.PhotoConfig
import dev.randoteam.shrink.VideoConfig

/** Разбивка медиатеки + свободное место и Rust-прогноз потенциальной экономии (шаг 31). */
object StorageStatsRepository {
    data class FolderBreakdown(
        val folder: String,
        val count: Int,
        val bytes: Long,
        val photos: Int,
        val videos: Int,
    )

    data class Breakdown(
        val count: Int,
        val photos: Int,
        val videos: Int,
        val totalBytes: Long,
        val photosBytes: Long,
        val videosBytes: Long,
        val topFolders: List<FolderBreakdown>,
        val byFormat: List<Pair<String, Long>>,
    )

    data class StorageStats(
        val dataFree: Long?,
        val dataTotal: Long?,
        val externalFree: Long?,
        val externalTotal: Long?,
        val breakdown: Breakdown,
        val estimateLow: Long?,
        val estimateExpected: Long?,
        val estimateHigh: Long?,
        val estimateError: String?,
    ) {
        val availableFree: Long? get() = externalFree ?: dataFree
    }

    fun breakdown(entries: List<MediaEntry>): Breakdown {
        val photos = entries.count { it.kind == MediaKind.PHOTO }
        val videos = entries.count { it.kind == MediaKind.VIDEO }
        val total = entries.sumOf { it.sizeBytes }
        val folders = entries.groupBy { it.folder.ifEmpty { it.bucket.ifEmpty { "—" } } }
            .map { (folder, list) ->
                FolderBreakdown(
                    folder = folder,
                    count = list.size,
                    bytes = list.sumOf { it.sizeBytes },
                    photos = list.count { it.kind == MediaKind.PHOTO },
                    videos = list.count { it.kind == MediaKind.VIDEO },
                )
            }
            .sortedWith(compareByDescending<FolderBreakdown> { it.bytes }.thenBy { it.folder })
            .take(5)
        val formats = entries.groupBy { it.format.ifEmpty { it.mime.ifEmpty { "?" } } }
            .map { (format, list) -> format to list.sumOf { it.sizeBytes } }
            .sortedByDescending { it.second }
            .take(5)
        val photoBytes = entries.filter { it.kind == MediaKind.PHOTO }.sumOf { it.sizeBytes }
        val videoBytes = entries.filter { it.kind == MediaKind.VIDEO }.sumOf { it.sizeBytes }
        return Breakdown(entries.size, photos, videos, total, photoBytes, videoBytes, folders, formats)
    }

    private fun stat(path: String): Pair<Long, Long>? = try {
        val stat = StatFs(path)
        stat.availableBytes to stat.totalBytes
    } catch (_: Throwable) {
        null
    }

    fun load(
        context: Context,
        entries: List<MediaEntry>,
        photoCfg: PhotoConfig = PhotoConfig(),
        videoCfg: VideoConfig = VideoConfig(),
        policies: Map<String, FeaturePolicy> = emptyMap(),
    ): StorageStats {
        val data = stat(context.filesDir.path)
        val external = stat(Environment.getExternalStorageDirectory()?.path ?: "")
        val b = breakdown(entries)
        val photos = entries.filter { it.kind == MediaKind.PHOTO }
        val videos = entries.filter { it.kind == MediaKind.VIDEO }
        val estimate = if (entries.isEmpty()) {
            CoreBridge.EstimateTotals(0L, 0L, 0L, null)
        } else {
            CoreBridge.estimateSelection(photos, videos, photoCfg, videoCfg, policies)
        }
        return StorageStats(
            dataFree = data?.first,
            dataTotal = data?.second,
            externalFree = external?.first,
            externalTotal = external?.second,
            breakdown = b,
            estimateLow = estimate.low.takeIf { estimate.error == null },
            estimateExpected = estimate.expected.takeIf { estimate.error == null },
            estimateHigh = estimate.high.takeIf { estimate.error == null },
            estimateError = estimate.error,
        )
    }
}
