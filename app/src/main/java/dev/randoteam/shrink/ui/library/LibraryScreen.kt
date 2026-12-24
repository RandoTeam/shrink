package dev.randoteam.shrink.ui.library

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Checkbox
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.compose.AsyncImage
import dev.randoteam.shrink.MediaEntry
import dev.randoteam.shrink.MediaKind
import dev.randoteam.shrink.SelectionStats
import dev.randoteam.shrink.formatBytes
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

@Composable
fun LibraryScreen(
    viewModel: LibraryViewModel,
    onRefresh: () -> Unit,
    onOpenPlan: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var showFilters by remember { mutableStateOf(false) }
    var showBasket by remember { mutableStateOf(false) }
    val selectedEntries = viewModel.entries.filter { it.id in viewModel.selectedIds }

    LibraryContent(
        entries = viewModel.entries,
        visible = viewModel.visible,
        filteredCount = viewModel.filtered.size,
        filteredStats = viewModel.filteredStats,
        selectedIds = viewModel.selectedIds,
        selectedBytes = viewModel.selectedStats.totalBytes,
        selectionError = viewModel.selectionError,
        filter = viewModel.filter,
        filterError = viewModel.filterError,
        loaded = viewModel.loaded,
        onKindChange = { kind -> viewModel.updateFilter { it.copy(kind = kind) } },
        onShowFilters = { showFilters = true },
        onRefresh = onRefresh,
        onToggle = viewModel::toggle,
        onSelectFiltered = viewModel::selectFiltered,
        onClearSelection = viewModel::clearSelection,
        onLoadMore = viewModel::loadMore,
        onRetryFilter = viewModel::applyFilter,
        onShowBasket = { showBasket = true },
        onOpenPlan = onOpenPlan,
        modifier = modifier,
    )
    if (showFilters) {
        FilterSheet(
            initial = viewModel.filter,
            onApply = { viewModel.updateFilter { _ -> it } },
            onReset = viewModel::resetFilter,
            onDismiss = { showFilters = false },
        )
    }
    if (showBasket) {
        SelectionBasketSheet(
            selected = selectedEntries,
            selectedBytes = viewModel.selectedStats.totalBytes,
            onRemove = viewModel::removeSelection,
            onClear = viewModel::clearSelection,
            onOpenPlan = onOpenPlan,
            onDismiss = { showBasket = false },
        )
    }
}

/** Презентационный слой библиотеки (отделён от FFI/VM для Roborazzi и тестов состояния). */
@Composable
fun LibraryContent(
    entries: List<MediaEntry>,
    visible: List<MediaEntry>,
    filteredCount: Int,
    filteredStats: SelectionStats,
    selectedIds: Set<Long>,
    selectedBytes: Long,
    selectionError: String?,
    filter: LibraryFilter,
    filterError: String?,
    loaded: Boolean,
    onKindChange: (String) -> Unit,
    onShowFilters: () -> Unit,
    onRefresh: () -> Unit,
    onToggle: (Long) -> Unit,
    onSelectFiltered: () -> Unit,
    onClearSelection: () -> Unit,
    onLoadMore: () -> Unit,
    onRetryFilter: () -> Unit,
    onShowBasket: () -> Unit,
    onOpenPlan: () -> Unit,
    loadThumbnails: Boolean = true,
    modifier: Modifier = Modifier,
) {
    BoxWithConstraints(modifier = modifier.fillMaxSize()) {
        if (maxWidth >= 840.dp) {
            Row(modifier = Modifier.fillMaxSize()) {

                LibraryMainContent(
                    entries = entries,
                    visible = visible,
                    filteredCount = filteredCount,
                    filteredStats = filteredStats,
                    selectedIds = selectedIds,
                    selectedBytes = selectedBytes,
                    selectionError = selectionError,
                    filter = filter,
                    filterError = filterError,
                    loaded = loaded,
                    onKindChange = onKindChange,
                    onShowFilters = onShowFilters,
                    onRefresh = onRefresh,
                    onToggle = onToggle,
                    onSelectFiltered = onSelectFiltered,
                    onClearSelection = onClearSelection,
                    onLoadMore = onLoadMore,
                    onRetryFilter = onRetryFilter,
                    onShowBasket = onShowBasket,
                    onOpenPlan = onOpenPlan,
                    loadThumbnails = loadThumbnails,
                    modifier = Modifier.weight(1f).fillMaxHeight(),
                )
                Surface(
                    modifier = Modifier.width(320.dp).fillMaxHeight(),
                    color = MaterialTheme.colorScheme.surfaceContainer,
                    tonalElevation = 2.dp,
                ) {
                    SelectionBasketContent(
                        selected = entries.filter { it.id in selectedIds },
                        selectedBytes = selectedBytes,
                        onRemove = { id -> onToggle(id) },
                        onClear = onClearSelection,
                        onOpenPlan = onOpenPlan,
                        modifier = Modifier.fillMaxSize().padding(ShrinkSpacing.md),
                    )
                }
            }
        } else {

                LibraryMainContent(
                    entries = entries,
                    visible = visible,
                    filteredCount = filteredCount,
                    filteredStats = filteredStats,
                    selectedIds = selectedIds,
                    selectedBytes = selectedBytes,
                    selectionError = selectionError,
                    filter = filter,
                    filterError = filterError,
                    loaded = loaded,
                    onKindChange = onKindChange,
                    onShowFilters = onShowFilters,
                    onRefresh = onRefresh,
                    onToggle = onToggle,
                    onSelectFiltered = onSelectFiltered,
                    onClearSelection = onClearSelection,
                    onLoadMore = onLoadMore,
                    onRetryFilter = onRetryFilter,
                    onShowBasket = onShowBasket,
                    onOpenPlan = onOpenPlan,
                    loadThumbnails = loadThumbnails,
                    modifier = Modifier.fillMaxSize(),
                )
        }
    }
}

@Composable
private fun LibraryMainContent(

    entries: List<MediaEntry>,
    visible: List<MediaEntry>,
    filteredCount: Int,
    filteredStats: SelectionStats,
    selectedIds: Set<Long>,
    selectedBytes: Long,
    selectionError: String?,
    filter: LibraryFilter,
    filterError: String?,
    loaded: Boolean,
    onKindChange: (String) -> Unit,
    onShowFilters: () -> Unit,
    onRefresh: () -> Unit,
    onToggle: (Long) -> Unit,
    onSelectFiltered: () -> Unit,
    onClearSelection: () -> Unit,
    onLoadMore: () -> Unit,
    onRetryFilter: () -> Unit,
    onShowBasket: () -> Unit,
    onOpenPlan: () -> Unit,
    loadThumbnails: Boolean = true,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier.fillMaxSize()) {
        Column(modifier = Modifier.padding(horizontal = ShrinkSpacing.md, vertical = ShrinkSpacing.sm)) {
            Text(AppText.str(R.string.l10n_0264, filteredStats.count, entries.size), style = MaterialTheme.typography.titleLarge)
            Text(
                AppText.str(R.string.l10n_0265, filteredStats.photos, filteredStats.videos, formatBytes(filteredStats.totalBytes)),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Spacer(Modifier.height(ShrinkSpacing.xs))
            Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs), verticalAlignment = Alignment.CenterVertically) {
                listOf("all" to AppText.str(R.string.l10n_0242), "photo" to AppText.str(R.string.l10n_0243), "video" to AppText.str(R.string.l10n_0244)).forEach { (key, title) ->
                    FilterChip(
                        selected = filter.kind == key,
                        onClick = { onKindChange(key) },
                        label = { Text(title) },
                    )
                }
            }
            Spacer(Modifier.height(ShrinkSpacing.xxs))
            Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs), verticalAlignment = Alignment.CenterVertically) {
                OutlinedButton(onClick = onShowFilters) {
                    Text(AppText.str(R.string.l10n_0266) + if (filter.activeFilterCount > 0) " (${filter.activeFilterCount})" else "")
                }
                OutlinedButton(onClick = onRefresh) { Text(AppText.str(R.string.l10n_0168)) }
                OutlinedButton(onClick = onSelectFiltered, enabled = filteredCount > 0) { Text(AppText.str(R.string.l10n_0267)) }
                TextButton(onClick = onClearSelection, enabled = selectedIds.isNotEmpty()) { Text(AppText.str(R.string.l10n_0139)) }
            }
            if (filter.sort != LibrarySort.NEWEST) {
                Text(AppText.str(R.string.l10n_0268, filter.sort.title), style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            if (selectionError != null) {
                Text(AppText.str(R.string.l10n_0269, selectionError), color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
            }
            filterError?.let { error ->
                Text(AppText.str(R.string.l10n_0270, error), color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
                TextButton(onClick = onRetryFilter) { Text(AppText.str(R.string.l10n_0271)) }
            }
        }

        if (!loaded) {
            Box(modifier = Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
                Text(AppText.str(R.string.l10n_0272), style = MaterialTheme.typography.bodyLarge)
            }
        } else if (visible.isEmpty()) {
            Column(modifier = Modifier.weight(1f).fillMaxWidth().padding(ShrinkSpacing.md)) {
                Text(
                    if (entries.isEmpty()) AppText.str(R.string.l10n_0273)
                    else if (filterError != null) AppText.str(R.string.l10n_0274)
                    else AppText.str(R.string.l10n_0275),
                    style = MaterialTheme.typography.bodyLarge,
                )
                if (entries.isNotEmpty() && filterError == null && filter.activeFilterCount > 0) {
                    TextButton(onClick = onShowFilters) { Text(AppText.str(R.string.l10n_0276)) }
                }
            }
        } else {
            LazyColumn(
                modifier = Modifier.weight(1f).fillMaxWidth(),
                contentPadding = PaddingValues(horizontal = ShrinkSpacing.md, vertical = ShrinkSpacing.xxs),
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                items(visible, key = { it.id }) { entry ->
                    MediaRow(
                        entry = entry,
                        checked = entry.id in selectedIds,
                        onToggle = { onToggle(entry.id) },
                        loadThumbnail = loadThumbnails,
                    )
                }
                if (filteredCount > visible.size) {
                    item {
                        TextButton(onClick = onLoadMore, modifier = Modifier.fillMaxWidth()) {
                            Text(AppText.str(R.string.l10n_0277, filteredCount - visible.size))
                        }
                    }
                }
            }
        }

        SelectionBar(
            selectedCount = selectedIds.size,
            selectedBytes = selectedBytes,
            onOpenBasket = onShowBasket,
            onOpenPlan = onOpenPlan,
        )
    }
}

@Composable
private fun MediaRow(
    entry: MediaEntry,
    checked: Boolean,
    onToggle: () -> Unit,
    loadThumbnail: Boolean,
) {
    Row(
        modifier = Modifier.fillMaxWidth().clickable(onClick = onToggle).padding(vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs),
    ) {
        Checkbox(
            checked = checked,
            onCheckedChange = { onToggle() },
            modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0278, entry.name) },
        )
        LibraryThumbnail(entry, loadThumbnail)
        Column(modifier = Modifier.weight(1f)) {
            Text(entry.name, maxLines = 1, style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.Medium)
            Text(
                "${formatBytes(entry.sizeBytes)} · ${entry.bucket.ifEmpty { "—" }} · ${entry.format.ifEmpty { entry.mime }}" +
                    if (entry.kind == MediaKind.VIDEO) AppText.str(R.string.l10n_0279, entry.durationMs / 1000) else " · ${entry.width}×${entry.height}",
                fontSize = 12.sp,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
            )
        }
    }
}

@Composable
private fun LibraryThumbnail(entry: MediaEntry, loadThumbnail: Boolean) {
    val shape = RoundedCornerShape(8.dp)
    if (loadThumbnail && entry.kind == MediaKind.PHOTO) {
        AsyncImage(
            model = entry.uri,
            contentDescription = AppText.str(R.string.l10n_0280, entry.name),
            contentScale = ContentScale.Crop,
            modifier = Modifier.size(52.dp).clip(shape).background(MaterialTheme.colorScheme.surfaceContainer),
        )
    } else {
        Box(
            modifier = Modifier.size(52.dp).clip(shape).background(MaterialTheme.colorScheme.surfaceContainer),
            contentAlignment = Alignment.Center,
        ) {
            Text(if (entry.kind == MediaKind.PHOTO) "🖼" else "🎬", fontSize = 20.sp)
        }
    }
}
