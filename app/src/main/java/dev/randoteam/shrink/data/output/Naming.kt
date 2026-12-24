package dev.randoteam.shrink.data.output

/** Безопасные имена публикации в MediaStore/SAF (бизнес-раскладка и уникализация — в Rust). */
object Naming {
    private val forbidden = setOf('/', '\\', ':', '*', '?', '"', '<', '>', '|', '\u0000')

    fun sanitizeSegment(raw: String): String {
        val cleaned = raw.trim().map { if (it in forbidden || it.code < 0x20) '_' else it }.joinToString("")
            .trim('.', ' ')
        return cleaned.ifEmpty { "file" }.take(120)
    }

    fun withCounter(desired: String, counter: Int): String {
        val stem = desired.substringBeforeLast('.', desired)
        val ext = desired.substringAfterLast('.', "")
        return if (ext.isEmpty()) "$stem ($counter)" else "$stem ($counter).$ext"
    }
}
