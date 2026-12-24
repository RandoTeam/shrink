package dev.randoteam.shrink.data.media

import android.content.Context
import dev.randoteam.shrink.CoreBridge
import dev.randoteam.shrink.MediaEntry

/**
 * Обёртка probe_features с Room-кэшем и фоновым батчем (шаг 29).
 * Ошибка сохраняется как typed строка и возвращается вызывающему, не превращаясь в 0 дополнений.
 */
class FeatureProbeRepository(
    private val context: Context,
    private val cache: FeatureCache,
) {
    fun probe(entry: MediaEntry, force: Boolean = false): CoreBridge.ProbeResult {
        if (!force) {
            cache.get(entry)?.let { cached ->
                return CoreBridge.ProbeResult(entry.id, cached.features, null, cached.error)
            }
        }
        val result = CoreBridge.probeFeaturesForEntry(context, entry)
        cache.put(entry, result.features, result.error)
        return result
    }

    fun probeBatch(
        entries: List<MediaEntry>,
        onProgress: (done: Int, total: Int) -> Unit = { _, _ -> },
        isCancelled: () -> Boolean = { false },
    ): Map<Long, CoreBridge.ProbeResult> {
        val out = LinkedHashMap<Long, CoreBridge.ProbeResult>()
        val total = entries.size
        entries.forEachIndexed { index, entry ->
            if (isCancelled()) return@forEachIndexed
            out[entry.id] = probe(entry)
            onProgress(index + 1, total)
        }
        return out
    }
}
