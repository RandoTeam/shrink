package dev.randoteam.shrink.ui.output

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import dev.randoteam.shrink.AppSettings
import dev.randoteam.shrink.CoreBridge
import dev.randoteam.shrink.MediaEntry
import dev.randoteam.shrink.OutputLayoutMode
import dev.randoteam.shrink.data.output.OutputDestination
import dev.randoteam.shrink.ui.components.ShrinkCard
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

@Composable
fun LayoutPanel(
    settings: AppSettings,
    layout: CoreBridge.LayoutPlanView,
    selected: List<MediaEntry>,
    onSettingsChange: (AppSettings) -> Unit,
    modifier: Modifier = Modifier,
) {
    ShrinkCard(modifier = modifier.fillMaxWidth()) {
        Text(AppText.str(R.string.l10n_0367), style = MaterialTheme.typography.titleMedium)
        Text(AppText.str(R.string.l10n_0368, OutputDestination.label(settings)), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xxs)) {
            OutputLayoutMode.entries.forEach { mode ->
                FilterChip(
                    selected = settings.layoutMode == mode,
                    onClick = { onSettingsChange(settings.copy(layoutMode = mode)) },
                    label = { Text(mode.title) },
                )
            }
        }
        when (settings.layoutMode) {
            OutputLayoutMode.BY_TYPE -> Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs)) {
                OutlinedTextField(
                    value = settings.layoutPhotoSubfolder,
                    onValueChange = { onSettingsChange(settings.copy(layoutPhotoSubfolder = it)) },
                    label = { Text(AppText.str(R.string.l10n_0369)) },
                    singleLine = true,
                    modifier = Modifier.weight(1f),
                )
                OutlinedTextField(
                    value = settings.layoutVideoSubfolder,
                    onValueChange = { onSettingsChange(settings.copy(layoutVideoSubfolder = it)) },
                    label = { Text(AppText.str(R.string.l10n_0370)) },
                    singleLine = true,
                    modifier = Modifier.weight(1f),
                )
            }
            OutputLayoutMode.CUSTOM -> LayoutRulesEditor(
                rules = settings.layoutRules,
                selected = selected,
                onChange = { onSettingsChange(settings.copy(layoutRules = it)) },
            )
            else -> Unit
        }
        FolderTreePreview(
            layout = layout,
            rootLabel = if (OutputDestination.mode(settings) == OutputDestination.Mode.SAF) AppText.str(R.string.l10n_0371) else "Pictures/Shrink · Movies/Shrink",
            modifier = Modifier.fillMaxWidth(),
        )
    }
}
