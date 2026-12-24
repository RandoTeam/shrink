package dev.randoteam.shrink.ui.library

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.randoteam.shrink.CoreBridge
import dev.randoteam.shrink.MediaEntry
import dev.randoteam.shrink.SelectionStats
import dev.randoteam.shrink.data.media.SelectionStore

/**
 * Состояние библиотеки (шаги 28/30): фильтрация и агрегаты — через Rust `query_selection`,
 * пагинация — по видимой порции, выбор сохраняется в SharedPreferences.
 */
class LibraryViewModel(
    context: Context,
    private val selectionStore: SelectionStore = SelectionStore(context),
    private val clockMs: () -> Long = { System.currentTimeMillis() },
) {
    var entries by mutableStateOf<List<MediaEntry>>(emptyList())
        private set
    var filtered by mutableStateOf<List<MediaEntry>>(emptyList())
        private set
    var filteredStats by mutableStateOf(SelectionStats())
        private set
    var selectedIds by mutableStateOf<Set<Long>>(emptySet())
        private set
    var selectedStats by mutableStateOf(SelectionStats())
        private set
    var filter by mutableStateOf(LibraryFilter())
        private set
    var filterError by mutableStateOf<String?>(null)
        private set
    var selectionError by mutableStateOf<String?>(null)
        private set
    var visibleCount by mutableIntStateOf(PAGE_SIZE)
        private set
    var loaded by mutableStateOf(false)
        private set

    init {
        selectedIds = selectionStore.load()
    }

    fun setEntries(list: List<MediaEntry>, loaded: Boolean = true) {
        entries = list
        this.loaded = loaded
        if (loaded) {
            val valid = list.map { it.id }.toSet()
            val kept = selectedIds intersect valid
            if (kept != selectedIds) {
                selectedIds = kept
                selectionStore.save(kept)
            }
        }
        applyFilter()
        refreshSelectedStats()
    }

    fun updateFilter(transform: (LibraryFilter) -> LibraryFilter) {
        filter = transform(filter)
        visibleCount = PAGE_SIZE
        applyFilter()
    }

    fun resetFilter() {
        filter = LibraryFilter()
        visibleCount = PAGE_SIZE
        applyFilter()
    }

    fun applyFilter() {
        if (!loaded) {
            filtered = emptyList()
            filteredStats = SelectionStats()
            filterError = null
            return
        }
        val result = CoreBridge.querySelectionStats(LibraryQueryBuilder.toJson(filter, clockMs()))
        if (result.error != null) {
            filterError = result.error
            filtered = emptyList()
            filteredStats = SelectionStats()
            return
        }
        filterError = null
        val byId = entries.associateBy { it.id }
        val rusOrder = result.ids.mapNotNull { byId[it] }
        filtered = LibraryQueryBuilder.sort(rusOrder, filter.sort)
        filteredStats = result.stats
    }

    fun toggle(id: Long) {
        selectedIds = if (id in selectedIds) selectedIds - id else selectedIds + id
        persistSelection()
    }

    fun removeSelection(id: Long) {
        if (id in selectedIds) {
            selectedIds = selectedIds - id
            persistSelection()
        }
    }

    fun selectOnly(ids: Set<Long>): Int {
        val present = entries.map { it.id }.toSet()
        selectedIds = ids intersect present
        persistSelection()
        return selectedIds.size
    }

    fun excludeIds(ids: Set<Long>) {
        val kept = selectedIds - ids
        if (kept != selectedIds) {
            selectedIds = kept
            persistSelection()
        }
    }

    fun selectFiltered() {
        selectedIds = selectedIds + filtered.map { it.id }
        persistSelection()
    }

    fun clearSelection() {
        selectedIds = emptySet()
        persistSelection()
    }

    fun loadMore() {
        visibleCount += PAGE_SIZE
    }

    val visible: List<MediaEntry>
        get() = filtered.take(visibleCount)

    private fun persistSelection() {
        selectionStore.save(selectedIds)
        refreshSelectedStats()
    }

    fun refreshSelectedStats() {
        if (selectedIds.isEmpty()) {
            selectedStats = SelectionStats()
            selectionError = null
            return
        }
        val result = CoreBridge.querySelectionStats(LibraryQueryBuilder.idsJson(selectedIds))
        selectionError = result.error
        selectedStats = if (result.error == null) result.stats else SelectionStats()
    }

    companion object {
        const val PAGE_SIZE = 100
    }
}
