package dev.randoteam.shrink.ui.library

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import dev.randoteam.shrink.formatBytes
import dev.randoteam.shrink.MediaEntry
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SelectionBasketSheet(
    selected: List<MediaEntry>,
    selectedBytes: Long,
    onRemove: (Long) -> Unit,
    onClear: () -> Unit,
    onOpenPlan: () -> Unit,
    onDismiss: () -> Unit,
) {
    ModalBottomSheet(onDismissRequest = onDismiss) {
        SelectionBasketContent(
            selected = selected,
            selectedBytes = selectedBytes,
            onRemove = onRemove,
            onClear = onClear,
            onOpenPlan = {
                onDismiss()
                onOpenPlan()
            },
            modifier = Modifier.fillMaxWidth().padding(ShrinkSpacing.md),
        )
    }
}

/** Содержимое корзины выбора: используется в bottom sheet и в two-pane панели планшета (G5.2). */
@Composable
fun SelectionBasketContent(
    selected: List<MediaEntry>,
    selectedBytes: Long,
    onRemove: (Long) -> Unit,
    onClear: () -> Unit,
    onOpenPlan: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier,
        verticalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs),
    ) {
        Text(AppText.str(R.string.l10n_0285, selected.size), style = MaterialTheme.typography.titleLarge)
        Text(AppText.str(R.string.l10n_0286, formatBytes(selectedBytes)), style = MaterialTheme.typography.bodyMedium)
        Column(
            modifier = Modifier.fillMaxWidth().weight(1f, fill = false).heightIn(max = 380.dp).verticalScroll(rememberScrollState()),
        ) {
            selected.forEach { entry ->
                Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(entry.name, style = MaterialTheme.typography.bodyMedium, maxLines = 1)
                        Text(
                            "${formatBytes(entry.sizeBytes)} · ${entry.folder.ifEmpty { "—" }}",
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    TextButton(onClick = { onRemove(entry.id) }) { Text(AppText.str(R.string.l10n_0287)) }
                }
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs), modifier = Modifier.fillMaxWidth()) {
            OutlinedButton(onClick = onClear, enabled = selected.isNotEmpty(), modifier = Modifier.weight(1f)) { Text(AppText.str(R.string.l10n_0288)) }
            Button(onClick = onOpenPlan, enabled = selected.isNotEmpty(), modifier = Modifier.weight(1f)) { Text(AppText.str(R.string.l10n_0289)) }
        }
    }
}
