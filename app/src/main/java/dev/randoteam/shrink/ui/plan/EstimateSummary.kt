package dev.randoteam.shrink.ui.plan

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import dev.randoteam.shrink.CoreBridge
import dev.randoteam.shrink.formatBytes
import dev.randoteam.shrink.ui.components.ShrinkCard
import dev.randoteam.shrink.ui.components.StorageMetricRow
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

@Composable
fun EstimateSummary(
    selectedCount: Int,
    photosCount: Int,
    videosCount: Int,
    inputBytes: Long,
    estimates: CoreBridge.EstimateTotals,
    freeBytes: Long,
    roomOk: Boolean,
    powerLabel: String,
    modifier: Modifier = Modifier,
) {
    ShrinkCard(modifier = modifier) {
        Text(AppText.str(R.string.l10n_0384), style = MaterialTheme.typography.titleLarge)
        Text(AppText.str(R.string.l10n_0385, selectedCount, photosCount, videosCount, formatBytes(inputBytes)))
        Text(powerLabel, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        if (estimates.error != null) {
            Text(AppText.str(R.string.l10n_0386, estimates.error, formatBytes(freeBytes)), color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodyMedium)
        } else {
            StorageMetricRow(AppText.str(R.string.l10n_0387), "≈ ${formatBytes(estimates.expected)}")
            StorageMetricRow(AppText.str(R.string.l10n_0388), "${formatBytes(estimates.low)} – ${formatBytes(estimates.high)}")
            StorageMetricRow(AppText.str(R.string.l10n_0389), formatBytes(freeBytes))
            if (!roomOk) {
                Text(AppText.str(R.string.l10n_0390), color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodyMedium)
            }
        }
    }
}
