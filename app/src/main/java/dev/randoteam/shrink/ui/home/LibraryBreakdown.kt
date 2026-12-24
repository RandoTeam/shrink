package dev.randoteam.shrink.ui.home

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import dev.randoteam.shrink.data.storage.StorageStatsRepository
import dev.randoteam.shrink.formatBytes
import dev.randoteam.shrink.ui.components.StorageMetricRow
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

@Composable
fun LibraryBreakdown(breakdown: StorageStatsRepository.Breakdown, modifier: Modifier = Modifier) {
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(2.dp)) {
        StorageMetricRow(AppText.str(R.string.l10n_0232), AppText.str(R.string.l10n_0233, breakdown.count, breakdown.photos, breakdown.videos))
        StorageMetricRow(AppText.str(R.string.l10n_0234), formatBytes(breakdown.totalBytes))
        if (breakdown.topFolders.isNotEmpty()) {
            Text(AppText.str(R.string.l10n_0235), style = MaterialTheme.typography.titleMedium)
            breakdown.topFolders.forEach { folder ->
                StorageMetricRow(
                    folder.folder.ifEmpty { "—" },
                    AppText.str(R.string.l10n_0236, folder.count, formatBytes(folder.bytes)),
                )
            }
        }
        if (breakdown.byFormat.isNotEmpty()) {
            Text(AppText.str(R.string.l10n_0237), style = MaterialTheme.typography.titleSmall)
            breakdown.byFormat.forEach { (format, bytes) ->
                Text("$format — ${formatBytes(bytes)}", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
    }
}
