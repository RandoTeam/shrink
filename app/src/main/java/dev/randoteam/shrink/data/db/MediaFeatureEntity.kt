package dev.randoteam.shrink.data.db

import androidx.room.Entity
import androidx.room.PrimaryKey

/** Кэш результата Rust `probe_features`, ключ — mediaId + sizeBytes + dateModified (шаг 29). */
@Entity(tableName = "media_features")
data class MediaFeatureEntity(
    @PrimaryKey val mediaId: Long,
    val sizeBytes: Long,
    val dateModified: Long,
    val features: String,
    val ok: Boolean,
    val error: String?,
)
