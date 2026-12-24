package dev.randoteam.shrink.ui.output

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

/** Дерево папок/файлов из Rust `plan_layout` (шаг 34). */
@Composable
fun FolderTreePreview(
    layout: CoreBridge.LayoutPlanView,
    rootLabel: String,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(2.dp)) {
        if (layout.error != null) {
            Text(AppText.str(R.string.l10n_0362, layout.error), color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodyMedium)
            return@Column
        }
        Text(AppText.str(R.string.l10n_0363, rootLabel), style = MaterialTheme.typography.titleSmall)
        if (layout.entries.isEmpty()) {
            Text(AppText.str(R.string.l10n_0364), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            return@Column
        }
        layout.folders.forEach { folder ->
            val indent = "  ".repeat((folder.depth - 1).coerceAtLeast(0))
            Text(
                AppText.str(R.string.l10n_0365, indent, folder.path, folder.fileCount, formatBytes(folder.sourceBytes)),
                style = MaterialTheme.typography.bodySmall,
            )
            layout.entries.filter { it.targetFolder == folder.path }.take(4).forEach { row ->
                Text("$indent  📄 ${row.fileName}", style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
        layout.entries.filter { it.targetFolder.isEmpty() }.take(6).forEach { row ->
            Text(AppText.str(R.string.l10n_0366, row.fileName), style = MaterialTheme.typography.bodySmall)
        }
    }
}
