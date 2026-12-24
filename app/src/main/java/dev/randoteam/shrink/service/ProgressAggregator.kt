package dev.randoteam.shrink.service

import java.util.concurrent.ConcurrentHashMap

/**
 * Агрегатор общего прогресса (шаг 39): доли элементов взвешены поровну,
 * сумма долей ≤100%; пока задание не завершено, общий процент ≤99.
 */
class ProgressAggregator {
    private val percent = ConcurrentHashMap<Long, Int>()
    private val states = ConcurrentHashMap<Long, String>()
    private var ids: List<Long> = emptyList()

    fun reset(entryIds: List<Long>) {
        percent.clear()
        states.clear()
        ids = entryIds.toList()
        ids.forEach {
            percent[it] = 0
            states[it] = "pending"
        }
    }

    fun update(entryId: Long, state: String?, percentOrFraction: Double?) {
        if (state != null) states[entryId] = state
        val effective = state ?: states[entryId] ?: "pending"
        if (percentOrFraction != null && !percentOrFraction.isNaN()) {
            val value = if (percentOrFraction <= 1.0 && percentOrFraction >= 0.0) (percentOrFraction * 100.0).toInt() else percentOrFraction.toInt()
            percent[entryId] = if (effective == "succeeded") 100 else value.coerceIn(0, 100)
        }
        if (effective == "succeeded") percent[entryId] = 100
    }

    fun activeWorkers(): Int = states.count { it.value == "running" }

    /** Общий процент: среднее долей, не больше 100; 99 — потолок до финализации. */
    fun overall(finalized: Boolean): Int {
        if (ids.isEmpty()) return if (finalized) 100 else 0
        val sum = ids.sumOf { id ->
            val state = states[id] ?: "pending"
            when (state) {
                "succeeded", "failed", "cancelled", "interrupted" -> 100
                else -> (percent[id] ?: 0).coerceIn(0, 99)
            }
        }
        val avg = (sum / ids.size).coerceIn(0, 100)
        return if (finalized) 100 else avg.coerceIn(0, 99)
    }

    fun allTerminal(): Boolean = ids.isNotEmpty() && ids.all { id ->
        states[id] in setOf("succeeded", "failed", "cancelled", "interrupted")
    }
}
