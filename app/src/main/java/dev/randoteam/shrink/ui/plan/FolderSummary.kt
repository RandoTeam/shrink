package dev.randoteam.shrink.ui.plan

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import dev.randoteam.shrink.CoreBridge
import dev.randoteam.shrink.formatBytes
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

@Composable
fun FolderSummary(layout: CoreBridge.LayoutPlanView, modifier: Modifier = Modifier) {
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(2.dp)) {
        if (layout.error != null) {
            Text(AppText.str(R.string.l10n_0021, layout.error), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.error)
            return@Column
        }
        if (layout.entries.isEmpty()) {
            Text(AppText.str(R.string.l10n_0415), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            return@Column
        }
        Text(
            AppText.str(R.string.l10n_0416, layout.entries.size, layout.folders.size),
            style = MaterialTheme.typography.labelMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        layout.entries.take(8).forEach { row ->
            Text(
                "…/${row.targetFolder.ifEmpty { "" }}${if (row.targetFolder.isEmpty()) "" else "/"}${row.fileName}",
                style = MaterialTheme.typography.bodySmall,
            )
        }
        if (layout.entries.size > 8) {
            Text(AppText.str(R.string.l10n_0417, layout.entries.size - 8), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        layout.folders.forEach { folder ->
            Text(
                AppText.str(R.string.l10n_0418, folder.path, folder.fileCount, formatBytes(folder.sourceBytes), folder.depth),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}
