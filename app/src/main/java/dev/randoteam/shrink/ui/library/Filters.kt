package dev.randoteam.shrink.ui.library

import dev.randoteam.shrink.MediaEntry
import dev.randoteam.shrink.MediaKind
import org.json.JSONArray
import org.json.JSONObject
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

enum class LibrarySort(val key: String, val title: String) {
    NEWEST("newest", AppText.str(R.string.l10n_0254)),
    OLDEST("oldest", AppText.str(R.string.l10n_0255)),
    LARGEST("largest", AppText.str(R.string.l10n_0256)),
    SMALLEST("smallest", AppText.str(R.string.l10n_0257)),
    NAME("name", AppText.str(R.string.l10n_0258)),
}

enum class DatePreset(val key: String, val title: String) {
    ANY("any", AppText.str(R.string.l10n_0259)),
    DAYS_7("7d", AppText.str(R.string.l10n_0260)),
    DAYS_30("30d", AppText.str(R.string.l10n_0261)),
    DAYS_365("365d", AppText.str(R.string.l10n_0262)),
    CUSTOM("custom", AppText.str(R.string.l10n_0263)),
}

data class LibraryFilter(
    val kind: String = "all", // all | photo | video
    val textQuery: String = "", // подстрочный поиск по имени/папке (Rust text_query)
    val folderQuery: String = "", // точный путь/bucket через запятую (Rust folders)
    val formatQuery: String = "", // расширения через запятую (Rust formats)
    val minSizeMiB: String = "",
    val maxSizeMiB: String = "",
    val datePreset: DatePreset = DatePreset.ANY,
    val dateFromDaysAgo: String = "",
    val dateToDaysAgo: String = "",
    val sort: LibrarySort = LibrarySort.NEWEST,
) {
    val activeFilterCount: Int
        get() = listOf(
            kind != "all",
            textQuery.isNotBlank(),
            folderQuery.isNotBlank(),
            formatQuery.isNotBlank(),
            minSizeMiB.isNotBlank(),
            maxSizeMiB.isNotBlank(),
            datePreset != DatePreset.ANY || dateFromDaysAgo.isNotBlank() || dateToDaysAgo.isNotBlank(),
            sort != LibrarySort.NEWEST,
        ).count { it }
}

/** Строит JSON для Rust `query_selection` (фильтрация и агрегаты — только в Rust). */
object LibraryQueryBuilder {
    private const val DAY_MS = 86_400_000L

    fun toJson(filter: LibraryFilter, nowMs: Long): String {
        val root = JSONObject()
        when (filter.kind) {
            "photo" -> root.put("kinds", JSONArray().put("photo"))
            "video" -> root.put("kinds", JSONArray().put("video"))
        }
        val text = filter.textQuery.trim()
        if (text.isNotEmpty()) root.put("text_query", text)
        val folders = splitCsv(filter.folderQuery)
        if (folders.isNotEmpty()) root.put("folders", JSONArray(folders))
        val formats = splitCsv(filter.formatQuery).map { it.removePrefix(".").lowercase() }.filter { it.isNotEmpty() }
        if (formats.isNotEmpty()) root.put("formats", JSONArray(formats))
        miBToBytes(filter.minSizeMiB)?.let { root.put("min_size_bytes", it) }
        miBToBytes(filter.maxSizeMiB)?.let { root.put("max_size_bytes", it) }
        val (from, to) = dateBounds(filter, nowMs)
        from?.let { root.put("date_from_ms", it) }
        to?.let { root.put("date_to_ms", it) }
        return root.toString()
    }

    fun idsJson(ids: Set<Long>): String {
        val array = JSONArray()
        ids.sorted().forEach { array.put(it.toString()) }
        return JSONObject().put("ids", array).toString()
    }

    private fun splitCsv(raw: String): List<String> =
        raw.split(',').map { it.trim() }.filter { it.isNotEmpty() }

    private fun miBToBytes(raw: String): Long? =
        raw.trim().toLongOrNull()?.takeIf { it >= 0 }?.let { it * 1024L * 1024L }

    private fun daysAgoToMs(raw: String, nowMs: Long): Long? =
        raw.trim().toLongOrNull()?.takeIf { it >= 0 }?.let { nowMs - it * DAY_MS }

    fun dateBounds(filter: LibraryFilter, nowMs: Long): Pair<Long?, Long?> = when (filter.datePreset) {
        DatePreset.ANY -> daysAgoToMs(filter.dateFromDaysAgo, nowMs) to daysAgoToMs(filter.dateToDaysAgo, nowMs)
        DatePreset.DAYS_7 -> (nowMs - 7 * DAY_MS) to nowMs
        DatePreset.DAYS_30 -> (nowMs - 30 * DAY_MS) to nowMs
        DatePreset.DAYS_365 -> (nowMs - 365 * DAY_MS) to nowMs
        DatePreset.CUSTOM -> daysAgoToMs(filter.dateFromDaysAgo, nowMs) to daysAgoToMs(filter.dateToDaysAgo, nowMs)
    }

    /** Сортировка результата Rust-фильтра (порядок id сохраняется для NEWEST до сортировки). */
    fun sort(entries: List<MediaEntry>, sort: LibrarySort): List<MediaEntry> = when (sort) {
        LibrarySort.NEWEST -> entries.sortedByDescending { it.dateMs }
        LibrarySort.OLDEST -> entries.sortedBy { it.dateMs }
        LibrarySort.LARGEST -> entries.sortedByDescending { it.sizeBytes }
        LibrarySort.SMALLEST -> entries.sortedBy { it.sizeBytes }
        LibrarySort.NAME -> entries.sortedBy { it.name.lowercase() }
    }
}
