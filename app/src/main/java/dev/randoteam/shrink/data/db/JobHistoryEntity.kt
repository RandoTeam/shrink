package dev.randoteam.shrink.data.db

import androidx.room.Entity
import androidx.room.PrimaryKey

/** История задания (шаг 42): факт vs прогноз, статусы файлов, причины пауз/ошибок. */
@Entity(tableName = "job_history")
data class JobHistoryEntity(
    @PrimaryKey val jobId: String,
    val createdAtMs: Long,
    val finishedAtMs: Long?,
    val status: String, // running | completed | partially_completed | cancelled | failed | interrupted
    val totalItems: Int,
    val photos: Int,
    val videos: Int,
    val succeeded: Int,
    val failed: Int,
    val cancelled: Int,
    val beforeBytes: Long,
    val savedBytes: Long,
    val predictedLowBytes: Long?,
    val predictedExpectedBytes: Long?,
    val predictedHighBytes: Long?,
    val photoCodec: String,
    val videoContainer: String,
    val pauseReason: String?,
    val message: String?,
    val itemsJson: String,
)
