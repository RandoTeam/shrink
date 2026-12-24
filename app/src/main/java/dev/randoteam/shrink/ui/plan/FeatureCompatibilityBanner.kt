package dev.randoteam.shrink.ui.plan

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

/** Баннер несовместимости дополнений (шаг 36): блокирует запуск, предлагает «Убрать» или исключить файлы. */
@Composable
fun FeatureCompatibilityBanner(
    summary: FeatureSummaryViewModel.Summary,
    onRemoveBlocked: (Collection<String>) -> Unit,
    onExcludeBlockedFiles: (Set<Long>) -> Unit,
    modifier: Modifier = Modifier,
) {
    val banner = summary.incompatibleFilesBanner
    val showReasonBanner = !summary.allowed && summary.blockedRows.isEmpty()
    if (banner == null && summary.reasons.isEmpty() && summary.errors.isEmpty() && !showReasonBanner) return
    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs)) {
        if (banner != null) {
            Surface(
                color = MaterialTheme.colorScheme.errorContainer,
                shape = MaterialTheme.shapes.medium,
                modifier = Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite },
            ) {
                Column(Modifier.padding(ShrinkSpacing.sm), verticalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs)) {
                    Text(AppText.str(R.string.l10n_0391), style = MaterialTheme.typography.titleMedium, color = MaterialTheme.colorScheme.onErrorContainer)
                    Text(banner, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onErrorContainer)
                    Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs)) {
                        Button(onClick = { onRemoveBlocked(summary.blockedRows.map { it.entry.feature }.distinct()) }) {
                            Text(AppText.str(R.string.l10n_0392, summary.blockedFileCount))
                        }
                        if (summary.blockedFileIds.isNotEmpty()) {
                            OutlinedButton(onClick = { onExcludeBlockedFiles(summary.blockedFileIds) }) {
                                Text(AppText.str(R.string.l10n_0393, summary.blockedFileCount))
                            }
                        }
                    }
                }
            }
        }
        if (!summary.allowed && summary.blockedRows.isEmpty()) {
            Text(
                AppText.str(R.string.l10n_0394),
                color = MaterialTheme.colorScheme.error,
                style = MaterialTheme.typography.bodyMedium,
            )
        }
        summary.reasons.forEach { reason ->
            if (summary.blockedRows.isEmpty()) Text(AppText.str(R.string.l10n_0395, reason), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
        }
        summary.errors.forEach { error ->
            Text(error, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
        }
    }
}
