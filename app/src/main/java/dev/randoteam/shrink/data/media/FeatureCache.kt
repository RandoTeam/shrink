package dev.randoteam.shrink.data.media

import dev.randoteam.shrink.MediaEntry
import dev.randoteam.shrink.data.db.MediaFeatureDao
import dev.randoteam.shrink.data.db.MediaFeatureEntity

data class CachedFeatures(val features: List<String>, val error: String?)

/** Room-кэш probe_features с инвалидацией по size+dateModified (шаг 29). */
class FeatureCache(private val dao: MediaFeatureDao) {
    fun get(entry: MediaEntry): CachedFeatures? {
        val row = dao.find(entry.id) ?: return null
        if (row.sizeBytes != entry.sizeBytes || row.dateModified != entry.dateMs) return null
        val list = if (row.features.isEmpty()) emptyList() else row.features.split(',')
        return CachedFeatures(list, if (row.ok) null else row.error ?: "probe error")
    }

    fun put(entry: MediaEntry, features: List<String>, error: String?) {
        dao.upsert(
            MediaFeatureEntity(
                mediaId = entry.id,
                sizeBytes = entry.sizeBytes,
                dateModified = entry.dateMs,
                features = features.joinToString(","),
                ok = error == null,
                error = error,
            ),
        )
    }

    fun delete(mediaId: Long) = dao.delete(mediaId)

    fun clear() = dao.clear()

    fun size(): Int = dao.count()
}
