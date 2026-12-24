package dev.randoteam.shrink.ui.library

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

/** Нижний лист фильтров/сортировок библиотеки (шаг 30). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun FilterSheet(
    initial: LibraryFilter,
    onApply: (LibraryFilter) -> Unit,
    onReset: () -> Unit,
    onDismiss: () -> Unit,
) {
    var draft by remember(initial) { mutableStateOf(initial) }
    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(
            modifier = Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(ShrinkSpacing.md),
            verticalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs),
        ) {
            Text(AppText.str(R.string.l10n_0240), style = MaterialTheme.typography.titleLarge)
            Text(AppText.str(R.string.l10n_0241), style = MaterialTheme.typography.titleMedium)
            Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs)) {
                listOf("all" to AppText.str(R.string.l10n_0242), "photo" to AppText.str(R.string.l10n_0243), "video" to AppText.str(R.string.l10n_0244)).forEach { (key, title) ->
                    FilterChip(
                        selected = draft.kind == key,
                        onClick = { draft = draft.copy(kind = key) },
                        label = { Text(title) },
                    )
                }
            }
            OutlinedTextField(
                value = draft.textQuery,
                onValueChange = { draft = draft.copy(textQuery = it) },
                label = { Text(AppText.str(R.string.l10n_0245)) },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs)) {
                OutlinedTextField(
                    value = draft.folderQuery,
                    onValueChange = { draft = draft.copy(folderQuery = it) },
                    label = { Text(AppText.str(R.string.l10n_0246)) },
                    singleLine = true,
                    modifier = Modifier.weight(1f),
                )
                OutlinedTextField(
                    value = draft.formatQuery,
                    onValueChange = { draft = draft.copy(formatQuery = it) },
                    label = { Text(AppText.str(R.string.l10n_0237)) },
                    singleLine = true,
                    modifier = Modifier.weight(0.7f),
                )
            }
            Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs)) {
                OutlinedTextField(
                    value = draft.minSizeMiB,
                    onValueChange = { draft = draft.copy(minSizeMiB = it.filter(Char::isDigit)) },
                    label = { Text(AppText.str(R.string.l10n_0247)) },
                    singleLine = true,
                    modifier = Modifier.weight(1f),
                )
                OutlinedTextField(
                    value = draft.maxSizeMiB,
                    onValueChange = { draft = draft.copy(maxSizeMiB = it.filter(Char::isDigit)) },
                    label = { Text(AppText.str(R.string.l10n_0248)) },
                    singleLine = true,
                    modifier = Modifier.weight(1f),
                )
            }
            Text(AppText.str(R.string.l10n_0249), style = MaterialTheme.typography.titleMedium)
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                DatePreset.entries.take(4).forEach { preset ->
                    FilterChip(
                        selected = draft.datePreset == preset,
                        onClick = { draft = draft.copy(datePreset = preset) },
                        label = { Text(preset.title, style = MaterialTheme.typography.labelMedium) },
                    )
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs)) {
                FilterChip(
                    selected = draft.datePreset == DatePreset.CUSTOM,
                    onClick = { draft = draft.copy(datePreset = DatePreset.CUSTOM) },
                    label = { Text(DatePreset.CUSTOM.title) },
                )
                if (draft.datePreset == DatePreset.CUSTOM || draft.dateFromDaysAgo.isNotBlank() || draft.dateToDaysAgo.isNotBlank()) {
                    OutlinedTextField(
                        value = draft.dateFromDaysAgo,
                        onValueChange = { draft = draft.copy(dateFromDaysAgo = it.filter(Char::isDigit)) },
                        label = { Text(AppText.str(R.string.l10n_0250)) },
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                    )
                    OutlinedTextField(
                        value = draft.dateToDaysAgo,
                        onValueChange = { draft = draft.copy(dateToDaysAgo = it.filter(Char::isDigit)) },
                        label = { Text(AppText.str(R.string.l10n_0251)) },
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                    )
                }
            }
            Text(AppText.str(R.string.l10n_0252), style = MaterialTheme.typography.titleMedium)
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                LibrarySort.entries.chunked(2).forEach { row ->
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        row.forEach { sort ->
                            FilterChip(
                                selected = draft.sort == sort,
                                onClick = { draft = draft.copy(sort = sort) },
                                label = { Text(sort.title, style = MaterialTheme.typography.labelMedium) },
                            )
                        }
                    }
                }
            }
            Spacer(Modifier.height(ShrinkSpacing.xs))
            Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs), modifier = Modifier.fillMaxWidth()) {
                Button(onClick = {
                    onApply(draft)
                    onDismiss()
                }, modifier = Modifier.weight(1f)) { Text(AppText.str(R.string.l10n_0253)) }
                OutlinedButton(onClick = {
                    draft = LibraryFilter()
                    onReset()
                    onDismiss()
                }, modifier = Modifier.weight(1f)) { Text(AppText.str(R.string.l10n_0139)) }
            }
        }
    }
}

