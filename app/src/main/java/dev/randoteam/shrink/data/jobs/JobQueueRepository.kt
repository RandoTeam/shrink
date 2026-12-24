package dev.randoteam.shrink.data.jobs

import dev.randoteam.shrink.ConversionPlan
import dev.randoteam.shrink.data.db.JobQueueDao
import dev.randoteam.shrink.data.db.JobQueueEntity

/** Персистентная FIFO-очередь планов конвертации поверх Room (G5.4). */
class JobQueueRepository(
    private val dao: JobQueueDao,
    private val nowMs: () -> Long = { System.currentTimeMillis() },
) {
    @Synchronized
    fun enqueue(plan: ConversionPlan): Long =
        dao.insert(JobQueueEntity(createdAtMs = nowMs(), planJson = ConversionPlanJson.toJson(plan)))

    @Synchronized
    fun peek(): ConversionPlan? {
        while (true) {
            val entity = dao.first() ?: return null
            val plan = ConversionPlanJson.fromJson(entity.planJson)
            if (plan != null) return plan
            // Повреждённая запись не должна блокировать очередь навсегда.
            dao.delete(entity.id)
        }
    }

    /** Извлекает первый валидный план и удаляет его строку (FIFO). */
    @Synchronized
    fun poll(): ConversionPlan? {
        while (true) {
            val entity = dao.first() ?: return null
            dao.delete(entity.id)
            val plan = ConversionPlanJson.fromJson(entity.planJson)
            if (plan != null) return plan
        }
    }

    @Synchronized
    fun size(): Int = dao.count()

    @Synchronized
    fun clear() = dao.clear()
}
