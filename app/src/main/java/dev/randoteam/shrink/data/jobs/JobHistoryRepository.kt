package dev.randoteam.shrink.data.jobs

import dev.randoteam.shrink.data.db.JobHistoryDao
import dev.randoteam.shrink.data.db.JobHistoryEntity
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

/** Room-история заданий (шаг 42): запись старта/финиша, фильтры, восстановление прерванных. */
class JobHistoryRepository(private val dao: JobHistoryDao) {
    fun recordStart(
        jobId: String,
        items: List<HistoryItem>,
        photoCodec: String,
        videoContainer: String,
        predictedLowBytes: Long?,
        predictedExpectedBytes: Long?,
        predictedHighBytes: Long?,
    ): JobHistoryEntity {
        val entity = JobHistoryEntity(
            jobId = jobId,
            createdAtMs = System.currentTimeMillis(),
            finishedAtMs = null,
            status = "running",
            totalItems = items.size,
            photos = items.count { it.kind == "photo" },
            videos = items.count { it.kind == "video" },
            succeeded = 0,
            failed = 0,
            cancelled = 0,
            beforeBytes = items.sumOf { it.sizeBytes },
            savedBytes = 0L,
            predictedLowBytes = predictedLowBytes,
            predictedExpectedBytes = predictedExpectedBytes,
            predictedHighBytes = predictedHighBytes,
            photoCodec = photoCodec,
            videoContainer = videoContainer,
            pauseReason = null,
            message = AppText.str(R.string.l10n_0076),
            itemsJson = HistoryJson.itemsToJson(items),
        )
        dao.upsert(entity)
        return entity
    }

    fun updatePrediction(entity: JobHistoryEntity, low: Long?, expected: Long?, high: Long?): JobHistoryEntity {
        val updated = entity.copy(predictedLowBytes = low, predictedExpectedBytes = expected, predictedHighBytes = high)
        dao.upsert(updated)
        return updated
    }

    fun recordFinish(
        started: JobHistoryEntity,
        status: String,
        items: List<HistoryItem>,
        savedBytes: Long,
        pauseReason: String?,
        message: String?,
    ) {
        dao.upsert(
            started.copy(
                finishedAtMs = System.currentTimeMillis(),
                status = status,
                totalItems = items.size,
                photos = items.count { it.kind == "photo" },
                videos = items.count { it.kind == "video" },
                succeeded = items.count { it.state == "succeeded" },
                failed = items.count { it.state == "failed" },
                cancelled = items.count { it.state == "cancelled" },
                beforeBytes = items.sumOf { it.sizeBytes },
                savedBytes = savedBytes,
                pauseReason = pauseReason,
                message = message,
                itemsJson = HistoryJson.itemsToJson(items),
            ),
        )
    }

    fun find(jobId: String): HistoryRecord? = dao.find(jobId)?.toRecord()

    fun list(filter: HistoryFilter = HistoryFilter.ALL, query: String = ""): List<HistoryRecord> {
        val needle = query.trim().lowercase()
        val records = (filter.status?.let { dao.byStatus(it) } ?: dao.all()).map { it.toRecord() }
        if (needle.isEmpty()) return records
        return records.filter { record ->
            record.items.any { it.name.lowercase().contains(needle) || it.folder.lowercase().contains(needle) } ||
                record.jobId.lowercase().contains(needle)
        }
    }

    fun delete(jobId: String) = dao.delete(jobId)
    fun clear() = dao.clear()
    fun count(): Int = dao.count()

    /** Вызывается при открытии истории/старте UI: не трогает активное задание в этом процессе. */
    fun recoverInterruptedIfStale(runningNow: Boolean): Int = if (runningNow) 0 else recoverInterrupted()

    /** Помечает незавершённые из прошлого процесса как interrupted (вызывается при старте UI). */
    fun recoverInterrupted(nowMs: Long = System.currentTimeMillis()): Int {
        var recovered = 0
        for (entity in dao.all()) {
            if (entity.status == "running") {
                val items = HistoryJson.itemsFromJson(entity.itemsJson).map { item ->
                    if (item.state !in TERMINAL) item.copy(state = "interrupted", error = AppText.str(R.string.l10n_0077)) else item
                }
                dao.upsert(
                    entity.copy(
                        status = "interrupted",
                        finishedAtMs = nowMs,
                        failed = items.count { it.state == "failed" },
                        cancelled = items.count { it.state == "cancelled" },
                        pauseReason = "process_killed",
                        message = AppText.str(R.string.l10n_0078),
                        itemsJson = HistoryJson.itemsToJson(items),
                    ),
                )
                recovered++
            }
        }
        return recovered
    }

    private fun JobHistoryEntity.toRecord() = HistoryRecord(
        jobId = jobId,
        createdAtMs = createdAtMs,
        finishedAtMs = finishedAtMs,
        status = status,
        totalItems = totalItems,
        photos = photos,
        videos = videos,
        succeeded = succeeded,
        failed = failed,
        cancelled = cancelled,
        beforeBytes = beforeBytes,
        savedBytes = savedBytes,
        predictedLowBytes = predictedLowBytes,
        predictedExpectedBytes = predictedExpectedBytes,
        predictedHighBytes = predictedHighBytes,
        photoCodec = photoCodec,
        videoContainer = videoContainer,
        pauseReason = pauseReason,
        message = message,
        items = HistoryJson.itemsFromJson(itemsJson),
    )

    companion object {
        val TERMINAL = setOf("succeeded", "failed", "cancelled", "interrupted")
    }
}
