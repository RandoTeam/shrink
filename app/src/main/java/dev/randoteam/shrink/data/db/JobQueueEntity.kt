package dev.randoteam.shrink.data.db

import androidx.room.Entity
import androidx.room.PrimaryKey

/** Ожидающий задание план конвертации (шаг G5.4): переживает смерть процесса. */
@Entity(tableName = "job_queue")
data class JobQueueEntity(
    @PrimaryKey(autoGenerate = true) val id: Long = 0,
    val createdAtMs: Long,
    val planJson: String,
)
