package dev.randoteam.shrink.data.media

import android.content.Context

/** Сохраняемый выбор библиотеки (шаг 30): переживает поворот/смерть процесса. */
class SelectionStore(private val context: Context) {
    private val prefs = context.getSharedPreferences("shrink_library_selection", Context.MODE_PRIVATE)

    fun load(): Set<Long> = prefs.getString(KEY, "")
        ?.split(',')
        ?.mapNotNull { it.trim().toLongOrNull() }
        ?.toSet()
        ?: emptySet()

    fun save(ids: Set<Long>) {
        prefs.edit().putString(KEY, ids.sorted().joinToString(",")).apply()
    }

    fun clear() = prefs.edit().remove(KEY).apply()

    private companion object {
        const val KEY = "selected_ids"
    }
}
