package dev.randoteam.shrink.data.media

import dev.randoteam.shrink.CoreBridge
import dev.randoteam.shrink.MediaEntry
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

/** Батчевая синхронизация MediaStore в Rust-индекс и запросы через query_selection (шаг 28). */
object MediaIndex {
    data class BatchResult(val indexed: Int, val total: Int, val error: String?)

    fun rebuild(
        entries: List<MediaEntry>,
        features: Map<Long, List<String>> = emptyMap(),
        batchSize: Int = 500,
    ): BatchResult {
        if (!CoreBridge.clearMediaIndex()) {
            return BatchResult(0, 0, AppText.str(R.string.l10n_0079))
        }
        var total = 0
        for (chunk in entries.chunked(batchSize.coerceAtLeast(1))) {
            val result = CoreBridge.ingestMedia(chunk, features)
            if (result.error != null) return BatchResult(0, total, result.error)
            total = result.total
        }
        return BatchResult(entries.size, total, null)
    }

    fun ingestBatch(
        entries: List<MediaEntry>,
        features: Map<Long, List<String>> = emptyMap(),
    ): CoreBridge.IndexStats = CoreBridge.ingestMedia(entries, features)

    fun query(queryJson: String): CoreBridge.JobControlResult = CoreBridge.querySelection(queryJson)

    fun stats() = CoreBridge.indexStats()
}
