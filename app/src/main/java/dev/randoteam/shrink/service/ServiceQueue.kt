package dev.randoteam.shrink.service

/** Потокобезопасная FIFO-очередь заданий сервиса (шаг 39). */
class ServiceQueue<T> {
    private val items = ArrayDeque<T>()

    @Synchronized
    fun add(item: T): Int {
        items.addLast(item)
        return items.size
    }

    @Synchronized
    fun poll(): T? = items.removeFirstOrNull()

    @Synchronized
    fun size(): Int = items.size

    @Synchronized
    fun clear() = items.clear()
}
